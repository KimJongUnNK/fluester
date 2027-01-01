using Fluester.Core;
using Fluester.Engine;

namespace Fluester.Windows;

enum DictationState { Idle, Recording, Processing }

/// <summary>Ablauf eines Diktats: Taste → Aufnahme → Erkennung → Bereinigung → Einfügen. Läuft auf dem UI-Thread.</summary>
sealed class DictationController : IDisposable
{
    readonly SettingsStore store;
    readonly HistoryStore history;
    readonly DictationService service;
    readonly KeyboardHook hook = new();
    readonly AudioRecorder recorder = new();
    readonly HotkeyGestures gestures = new();
    readonly System.Windows.Forms.Timer tick = new() { Interval = 50 };
    public readonly FlowBar Bar = new();

    public DictationState State { get; private set; } = DictationState.Idle;
    public string? LastError { get; private set; }
    const string HookError = "Tastatur-Hook konnte nicht installiert werden";
    public bool HotkeyActive => hook.IsInstalled;
    public event Action? StateChanged;

    bool isCommand;
    string? selection;
    ForegroundInfo target = new(IntPtr.Zero, IntPtr.Zero, "", "");
    CancellationTokenSource? work;
    IntPtr lastExternal;
    int tickCount;

    public DictationController(SettingsStore store, HistoryStore history, ISecretStore secrets)
    {
        this.store = store;
        this.history = history;
        service = new DictationService(secrets);
    }

    static double Now => KeyboardHook.Clock.Elapsed.TotalSeconds;

    public void Start()
    {
        // Zeitpunkte aus dem Hook: Halten/Doppeltipp stimmen auch, wenn der UI-Thread kurz beschäftigt war
        hook.Pressed += (cmd, at) => Handle(gestures.Press(at, cmd && store.Current.CommandModeEnabled));
        hook.Released += Released;
        hook.CommandModifier += UpgradeToCommand;
        hook.OtherKey += () => gestures.OtherKeyPressed();
        hook.EscapePressed += () => Cancel(explicitly: true);
        hook.ShouldSwallowEscape = () => State != DictationState.Idle;
        recorder.Level += lv => Bar.PushLevel(lv);
        // Knöpfe auf der Leiste – falls die Taste mal nicht reagiert
        Bar.StopClicked += () => { if (State == DictationState.Recording) { gestures.Reset(); FinishRecording(); } };
        Bar.CancelClicked += () => Cancel(explicitly: true);
        tick.Tick += (_, _) =>
        {
            if (hook.ReleaseIfLost())
            {
                Log.Write("Loslassen der Taste nicht angekommen – hole es nach");
                if (gestures.IsShortcut) Cancel(explicitly: false); else Released(Now);
            }
            StartQueued();
            var a = gestures.Tick(Now);
            if (a.Kind != HotkeyGestures.Kind.None) Handle(a);
            // Sicherheitsnetz: Aufnahmen über 15 Minuten beenden
            if (State == DictationState.Recording && recorder.Elapsed > 900) { gestures.Reset(); FinishRecording(); }
            // Letztes echtes App-Fenster merken (für Aktionen aus dem Tray-Menü)
            if (++tickCount % 8 == 0) RememberForeground();
        };
        tick.Start();
        ApplySettings(store.Current);
        store.Changed += s => ApplySettings(s);
        if (!hook.Install()) LastError = HookError;
        Bar.Idle();
        Prewarm();
    }

    void ApplySettings(Settings s)
    {
        // Nur bei einer anderen Taste zurücksetzen: Jedes Speichern (z. B. der Mikrofon-Name beim Aufnahmestart)
        // ließ sonst das Loslassen der gerade gehaltenen Taste verloren gehen – die Aufnahme lief weiter.
        uint customVk = (uint)Math.Max(0, s.CustomHotkeyCode);
        if (hook.Choice != s.Hotkey || hook.CustomVk != customVk)
        {
            hook.Choice = s.Hotkey;
            hook.CustomVk = customVk;
            hook.Reset();
        }
        gestures.DoubleTapEnabled = s.HandsFreeDoubleTap;
        Sounds.Enabled = s.Sounds;
        Bar.ShowWhenIdle = s.ShowIdleBar;
        if (State == DictationState.Idle) Bar.Idle();
        StateChanged?.Invoke();
    }

    /// <summary>Nächste gedrückte Taste als Diktat-Taste aufnehmen (Einstellungen › „Eigene Taste …“). Code 0 = abgebrochen.</summary>
    public void CaptureHotkey(Action<uint, string> done)
    {
        if (State != DictationState.Idle) Cancel(explicitly: true);
        hook.CaptureNext(done);
    }

    public void CancelHotkeyCapture() => hook.CancelCapture();

    /// <summary>Modell vorab laden, damit das erste Diktat schnell ist.</summary>
    public void Prewarm()
    {
        var s = store.Current;
        var model = WhisperModel.ById(s.WhisperModelId);
        if (s.Engine == EngineChoice.WhisperLocal && ModelStore.IsInstalled(model))
        {
            var engine = new WhisperLocalEngine(model, s.UseGpu);
            Task.Run(async () =>
            {
                try { await engine.PrewarmAsync(); }
                catch (Exception e) { Log.Write("Vorladen: " + e.Message); }
            });
        }
    }

    void RememberForeground()
    {
        var hwnd = Native.GetForegroundWindow();
        if (hwnd == IntPtr.Zero || hwnd == lastExternal || ForegroundInfo.IsShell(hwnd)) return;
        Native.GetWindowThreadProcessId(hwnd, out var pid);
        if (pid == Environment.ProcessId) return;
        lastExternal = hwnd;
    }

    /// <summary>Ziel für Aktionen aus dem Menü: das zuletzt aktive App-Fenster statt der Taskleiste.</summary>
    ForegroundInfo MenuTarget()
    {
        var now = ForegroundInfo.Current();
        if (now.Window != IntPtr.Zero && !now.IsSelf && !ForegroundInfo.IsShell(now.Window)) return now;
        return ForegroundInfo.Of(lastExternal);
    }

    void Handle(HotkeyGestures.Action a)
    {
        switch (a.Kind)
        {
            case HotkeyGestures.Kind.StartHold: BeginRecording(a.Command); break;
            case HotkeyGestures.Kind.StopAndProcess: FinishRecording(); break;
            case HotkeyGestures.Kind.Cancel: Cancel(explicitly: false); break;
            case HotkeyGestures.Kind.SwitchToHandsFree:
                if (State == DictationState.Recording) Bar.Listening(handsFree: true, isCommand);
                break;
        }
    }

    /// <summary>Mikrofon-Aufgaben nacheinander im Hintergrund – Öffnen dauert je nach Gerät (Bluetooth, USB-Hub)
    /// spürbar, und solange sollen Leiste und Ton schon da sein und die Taste ansprechbar bleiben.</summary>
    Task audio = Task.CompletedTask;
    /// <summary>Das Öffnen des Mikrofons für die laufende bzw. letzte Aufnahme.</summary>
    Task<Microphone?>? opening;
    int recordingId;

    Task<T> Audio<T>(Func<T> work)
    {
        var t = audio.ContinueWith(_ => work(), CancellationToken.None, TaskContinuationOptions.None, TaskScheduler.Default);
        audio = t;
        return t;
    }

    /// <summary>Die Taste wurde gedrückt, während das vorige Diktat noch geschrieben wird: null = nein, sonst Command Mode?</summary>
    bool? queued;

    void Released(double at)
    {
        // Losgelassen, bevor das vorige Diktat fertig war: nichts aufgenommen, also auch nichts zu beenden
        if (queued != null)
        {
            queued = null;
            gestures.Reset();
            return;
        }
        Handle(gestures.Release(at));
    }

    /// <summary>Vorgemerktes Diktat starten, sobald das vorige fertig ist und die Taste immer noch gehalten wird.</summary>
    void StartQueued()
    {
        if (queued is not { } command || State == DictationState.Processing) return;
        queued = null;
        if (State == DictationState.Idle && gestures.State == HotkeyGestures.GestureState.Holding && !gestures.IsShortcut)
            BeginRecording(command);
        else if (State == DictationState.Idle) gestures.Reset();
    }

    void BeginRecording(bool command, ForegroundInfo? fixedTarget = null)
    {
        // Noch beim Schreiben: nicht verwerfen, sondern gleich danach loslegen, wenn die Taste dann noch unten ist
        if (State == DictationState.Processing) { queued = command; return; }
        if (State == DictationState.Recording) return;
        // Auf dem Sperrbildschirm kommt keine Taste an – also ist spätestens jetzt entsperrt
        TextInserter.SessionLocked = false;
        target = fixedTarget ?? ForegroundInfo.Current();
        isCommand = command;
        selection = null;
        opening = null;
        int id = ++recordingId;
        State = DictationState.Recording;
        var s = store.Current;
        // Sofort Rückmeldung – das Mikrofon öffnet parallel
        Sounds.Start();
        Bar.Listening(handsFree: false, command);
        StateChanged?.Invoke();
        var ui = SynchronizationContext.Current;
        opening = Audio(() => { recorder.Start(s.MicrophoneId, s.MicrophoneName); return recorder.Selected; });
        opening.ContinueWith(t => ui?.Post(_ => MicrophoneStarted(id, t, s), null), TaskScheduler.Default);
    }

    static string MicrophoneError(AggregateException ex)
    {
        var e = ex.InnerException ?? ex;
        return e is FluesterException ? e.Message : "Mikrofon: " + e.Message;
    }

    /// <summary>Rückmeldung vom Mikrofon. Gehört sie zu einer schon beendeten Aufnahme, nichts tun.</summary>
    void MicrophoneStarted(int id, Task<Microphone?> start, Settings s)
    {
        if (id != recordingId || State != DictationState.Recording) return;
        if (start.Exception is { } ex)
        {
            gestures.Reset();
            Audio(() => recorder.Stop());
            Fail(MicrophoneError(ex));
            return;
        }
        // Unter neuer Id wiedergefunden (anderer USB-Port/Hub) oder Name noch nicht gemerkt → für nächstes Mal speichern
        if (start.Result is { } mic && (mic.Id != s.MicrophoneId || mic.Name != s.MicrophoneName))
            store.Update(x => { x.MicrophoneId = mic.Id; x.MicrophoneName = mic.Name; });
    }

    /// <summary>Umschalt kurz nach dem Start → Command Mode. Die Markierung holt erst <see cref="FinishRecording"/>: Dafür müssten hier die
    /// gehaltenen Tasten gelöst werden, und aus Win+Umschalt+S oder Strg+Umschalt+T würde ein getipptes „s“ bzw. „t“.</summary>
    void UpgradeToCommand()
    {
        if (State != DictationState.Recording || isCommand || !store.Current.CommandModeEnabled || recorder.Elapsed > 1.5) return;
        isCommand = true;
        Bar.Listening(gestures.State == HotkeyGestures.GestureState.HandsFree, true);
    }

    async void FinishRecording()
    {
        if (State != DictationState.Recording) return;
        // Gleich auf „Verarbeitung“, damit ein zweites Beenden (Taste + ■) nichts doppelt tut
        State = DictationState.Processing;
        int id = ++recordingId;
        Sounds.Stop();
        float[] samples;
        try { samples = await Audio(() => recorder.Stop()); }
        catch (Exception e) { if (id == recordingId) Fail("Mikrofon: " + e.Message); return; }
        // Beim Warten aufs Mikrofon abgebrochen (Esc) – inzwischen kann das nächste Diktat laufen
        if (id != recordingId) return;
        // Losgelassen, bevor das Öffnen scheiterte: sonst verschwände die Leiste ohne ein Wort
        if (opening?.Exception is { } failed) { Fail(MicrophoneError(failed)); return; }
        double seconds = samples.Length / (double)AudioUtil.SampleRate;
        if (seconds < 0.3)
        {
            ToIdle();
            return;
        }
        if (AudioUtil.IsDead(samples))
        {
            // Gesperrt oder stumm – oder nichts gesagt: Treiber mit Geräuschfilter liefern dann ebenfalls glatte Nullen
            bool allowed = WinUiHost.MicrophoneAllowed();
            Log.Write($"Mikrofon liefert nur Stille ({seconds:0.0} s, Windows-Freigabe: {(allowed ? "ja" : "nein")})");
            Fail(allowed
                ? "Nichts gehört – lauter sprechen oder Mikrofon prüfen"
                : "Mikrofon gesperrt – Windows-Einstellungen › Datenschutz › Mikrofon");
            return;
        }
        Bar.Processing(isCommand);
        StateChanged?.Invoke();
        if (isCommand)
        {
            var copied = TextInserter.CopySelection(target);
            // Dabei laufen Nachrichten weiter: Esc kann gekommen sein
            if (id != recordingId) return;
            selection = copied;
        }
        var s = store.Current;
        var app = new TargetApp(target.DisplayName, target.ProcessName, target.Title);
        bool cmd = isCommand;
        var sel = selection;
        work?.Cancel();
        work = new CancellationTokenSource();
        var ct = work.Token;
        try
        {
            var result = await Task.Run(() => service.ProcessAsync(samples, s, app, cmd, sel, ct), ct);
            if (ct.IsCancellationRequested) return;
            if (result == null || string.IsNullOrWhiteSpace(result.Text))
            {
                State = DictationState.Idle;
                Bar.Error("Nichts verstanden", 1.6);
                StateChanged?.Invoke();
                return;
            }
            bool inField = TextInserter.Insert(result.Text, s.InsertMethod, s.SmartSpacing && !cmd, target);
            if (s.KeepHistory)
                history.Add(new HistoryItem
                {
                    Raw = result.Raw, Text = result.Text, AppName = app.Name, AppId = app.Id,
                    Seconds = seconds, IsCommand = cmd, Engine = result.Engine,
                });
            LastError = result.Warning;
            State = DictationState.Idle;
            if (inField) Bar.Done(cmd ? "Fertig" : $"{Stats.WordCount(result.Text)} Wörter", 0.9);
            else Bar.Done("In der Zwischenablage – Strg+V", 2.2);
            StateChanged?.Invoke();
        }
        catch (OperationCanceledException) when (ct.IsCancellationRequested)
        {
            // Abgebrochen (Esc)
        }
        catch (Exception e)
        {
            // Nach Esc nichts mehr anzeigen und den Zustand nicht anfassen – inzwischen kann das nächste Diktat laufen
            if (ct.IsCancellationRequested) return;
            Log.Write("Diktat: " + e);
            Fail(e is FluesterException ? e.Message : "Fehler: " + e.Message);
        }
    }

    void Fail(string message)
    {
        LastError = message;
        State = DictationState.Idle;
        Sounds.Error();
        Bar.Error(message, 4);
        StateChanged?.Invoke();
    }

    public void Cancel(bool explicitly)
    {
        recordingId++;
        queued = null;
        if (State == DictationState.Recording) Audio(() => recorder.Stop());
        work?.Cancel();
        gestures.Reset();
        bool wasActive = State != DictationState.Idle;
        State = DictationState.Idle;
        if (explicitly && wasActive) Bar.Error("Abgebrochen", 0.9); else Bar.Idle();
        StateChanged?.Invoke();
    }

    void ToIdle()
    {
        State = DictationState.Idle;
        Bar.Idle();
        StateChanged?.Invoke();
    }

    /// <summary>Menü: freihändig starten bzw. beenden.</summary>
    public void ToggleFromMenu()
    {
        if (State == DictationState.Recording)
        {
            gestures.Reset();
            FinishRecording();
            return;
        }
        if (State != DictationState.Idle) return;
        // Wie ein Doppeltipp: danach beendet ein Tipp auf die Taste die Aufnahme
        double t = Now;
        gestures.Reset();
        gestures.DoubleTapEnabled = true;   // auch wenn der Doppeltipp abgeschaltet ist – sonst verwirft der Tipp die Aufnahme
        gestures.Press(t, false);
        gestures.Release(t + 0.1);
        gestures.Press(t + 0.2, false);
        gestures.Release(t + 0.25);
        gestures.DoubleTapEnabled = store.Current.HandsFreeDoubleTap;
        BeginRecording(false, MenuTarget());
        if (State == DictationState.Recording) Bar.Listening(handsFree: true, false);
    }

    public void PasteLast()
    {
        var last = history.Last;
        if (last == null) return;
        var s = store.Current;
        if (!TextInserter.Insert(last.Text, s.InsertMethod, false, MenuTarget()) && State == DictationState.Idle)
            Bar.Done("In der Zwischenablage – Strg+V", 2.2);
    }

    /// <summary>Bildschirm gesperrt oder PC geht schlafen: nicht unbemerkt weiter aufnehmen. Ein Kürzel wie Win+L verwirft die
    /// gerade begonnene Aufnahme, ein echtes Diktat wird fertig geschrieben (Zwischenablage und Verlauf).</summary>
    public void Interrupt()
    {
        hook.Reset();
        queued = null;
        if (State != DictationState.Recording) { gestures.Reset(); return; }
        bool shortcut = gestures.IsShortcut;
        gestures.Reset();
        if (shortcut) Cancel(explicitly: false); else FinishRecording();
    }

    public void RestartHook()
    {
        hook.Dispose();
        if (hook.Install() && LastError == HookError) LastError = null;
        StateChanged?.Invoke();
    }

    public void Dispose()
    {
        tick.Dispose();
        hook.Dispose();
        recorder.Dispose();
        Bar.Dispose();
        work?.Cancel();
    }
}
