using System.Diagnostics;
using System.IO.Pipes;
using System.Runtime.InteropServices;
using System.Security.Principal;
using Fluester.Core;
using Fluester.Engine;
using Microsoft.Win32;

namespace Fluester.Windows;

/// <summary>Startet die Oberfläche <c>fluester-ui.exe</c> (Einstellungen, Einrichtung) neben Fluester.exe.
/// Höchstens eine: läuft sie schon, kommt ihr Fenster nach vorn. Fehlt die Datei, nimmt der Aufrufer das alte Fenster.</summary>
static class UiLauncher
{
    [DllImport("user32.dll")] static extern bool IsIconic(IntPtr hWnd);
    [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
    const int SW_RESTORE = 9;

    static Process? child;
    static bool childOnboarding;

    /// <summary>Pfad zu fluester-ui.exe (FLUESTER_UI überschreibt, für Tests) oder null.</summary>
    public static string? Exe
    {
        get
        {
            if (Environment.GetEnvironmentVariable("FLUESTER_UI") is { Length: > 0 } env && File.Exists(env)) return env;
            var p = Path.Combine(AppContext.BaseDirectory, "fluester-ui.exe");
            return File.Exists(p) ? p : null;
        }
    }

    public static bool Running => child is { HasExited: false };

    /// <summary>Oberfläche öffnen. false = nicht vorhanden oder startet nicht (dann altes Fenster zeigen).</summary>
    /// <param name="closed">Wird (auf einem Hintergrund-Thread) gerufen, wenn das Fenster zugeht.</param>
    public static bool Open(string? page, bool onboarding, Action? closed = null)
    {
        if (Running)
        {
            // Einrichtung angefordert, aber die Einstellungen sind offen (oder umgekehrt): neu öffnen
            if (childOnboarding == onboarding) { Focus(child!); return true; }
            Close();
        }
        var exe = Exe;
        if (exe == null) return false;
        var psi = new ProcessStartInfo(exe) { UseShellExecute = false, WorkingDirectory = Path.GetDirectoryName(exe)! };
        if (onboarding) psi.ArgumentList.Add("--onboarding");
        else if (page != null) { psi.ArgumentList.Add("--page"); psi.ArgumentList.Add(page); }
        try
        {
            var p = Process.Start(psi);
            if (p == null) return false;
            p.EnableRaisingEvents = true;
            if (closed != null) p.Exited += (_, _) => closed();
            child = p;
            childOnboarding = onboarding;
            Log.Write($"Oberfläche gestartet ({(onboarding ? "Einrichtung" : page ?? "Einstellungen")})");
            return true;
        }
        catch (Exception e)
        {
            Log.Write("Oberfläche startet nicht: " + e.Message);
            return false;
        }
    }

    static void Focus(Process p)
    {
        try
        {
            p.Refresh();
            var h = p.MainWindowHandle;
            if (h == IntPtr.Zero) return;
            if (IsIconic(h)) ShowWindow(h, SW_RESTORE);
            Native.SetForegroundWindow(h);
        }
        catch (Exception e) { Log.Write("Oberfläche nach vorn: " + e.Message); }
    }

    /// <summary>Oberfläche schließen (beim Beenden und vor einem Update – Windows sperrt laufende Programmdateien).</summary>
    public static void Close()
    {
        var p = child;
        child = null;
        if (p == null) return;
        try
        {
            if (p.HasExited) return;
            p.CloseMainWindow();
            if (!p.WaitForExit(1500)) p.Kill();
        }
        catch { }
        finally { p.Dispose(); }
    }
}

/// <summary>Named Pipe <c>\\.\pipe\fluester-ui-&lt;Nutzer&gt;</c> für die Oberfläche (rust/IPC.md). Nur der aktuelle Nutzer
/// kommt ran; jede Verbindung läuft für sich, damit z. B. „Taste aufnehmen“ die anderen Anfragen nicht blockiert.</summary>
sealed class UiPipeServer(IUiHost host) : IDisposable
{
    readonly CancellationTokenSource cts = new();

    public void Start() => _ = Task.Run(LoopAsync);

    async Task LoopAsync()
    {
        var name = UiProtocol.PipeName(Environment.UserName);
        while (!cts.IsCancellationRequested)
        {
            NamedPipeServerStream server;
            try
            {
                server = new NamedPipeServerStream(name, PipeDirection.InOut, NamedPipeServerStream.MaxAllowedServerInstances,
                    PipeTransmissionMode.Byte, PipeOptions.Asynchronous | PipeOptions.CurrentUserOnly);
            }
            catch (Exception e)
            {
                Log.Write("UI-Kanal: " + e.Message);
                try { await Task.Delay(5000, cts.Token); } catch (OperationCanceledException) { return; }
                continue;
            }
            try
            {
                await server.WaitForConnectionAsync(cts.Token);
            }
            catch (OperationCanceledException)
            {
                await server.DisposeAsync();
                return;
            }
            catch (Exception e)
            {
                await server.DisposeAsync();
                Log.Write("UI-Kanal: " + e.Message);
                continue;
            }
            _ = Task.Run(async () =>
            {
                await using (server)
                {
                    try { await UiProtocol.ServeAsync(server, host, cts.Token); }
                    catch (Exception e) when (e is IOException or OperationCanceledException or ObjectDisposedException) { }
                    catch (Exception e) { Log.Write("UI-Kanal: " + e); }
                }
            });
        }
    }

    public void Dispose() => cts.Cancel();
}

/// <summary>Was die Oberfläche unter Windows von der laufenden App bekommt. Alles, was Hook, Controller oder Einstellungen
/// anfasst, läuft auf dem UI-Thread.</summary>
sealed class WinUiHost(SettingsStore store, ISecretStore secrets, DictationController controller, SynchronizationContext ui)
    : UiHostBase(store, secrets)
{
    public override string AppVersion => Updater.CurrentVersion;
    public override string Os => "windows";

    Task<T> OnUi<T>(Func<T> f)
    {
        var tcs = new TaskCompletionSource<T>(TaskCreationOptions.RunContinuationsAsynchronously);
        ui.Post(_ =>
        {
            try { tcs.SetResult(f()); }
            catch (Exception e) { tcs.SetException(e); }
        }, null);
        return tcs.Task;
    }

    Task OnUi(Action a) => OnUi(() => { a(); return true; });

    public override async Task<UiStatus> StatusAsync(CancellationToken ct)
    {
        var status = await OnUi<UiStatus>(CurrentStatus);
        var s = Store.Current;
        if (s.MicrophoneId.Length == 0) return status;
        // Geräte abfragen kann dauern – nicht auf dem UI-Thread und nicht länger, als die Oberfläche auf den Status wartet
        bool connected = true;
        try { connected = await Task.Run(() => AudioRecorder.IsConnected(s.MicrophoneId, s.MicrophoneName), ct).WaitAsync(TimeSpan.FromMilliseconds(700), ct); }
        catch (TimeoutException) { }
        return connected ? status : status with { Microphone = status.Microphone + " (nicht angeschlossen – nehme Systemstandard)" };
    }

    UiStatus CurrentStatus()
    {
        var s = Store.Current;
        var problems = new List<string>();
        if (!controller.HotkeyActive) problems.Add("Taste nicht aktiv – Flüster neu starten");
        if (controller.LastError is { } e) problems.Add(e);
        var state = controller.State switch
        {
            DictationState.Recording => "recording",
            DictationState.Processing => "processing",
            _ => "idle",
        };
        var mic = s.MicrophoneId.Length == 0 ? "" : s.MicrophoneName.Length > 0 ? s.MicrophoneName : s.MicrophoneId;
        return new UiStatus(state, s.HotkeyLabel(), mic, problems, s.Engine.Label());
    }

    // Wie der Dateibeobachter danach vorladen – der sieht nach diesem Einlesen keine Änderung mehr
    public override Task ReloadSettingsAsync(CancellationToken ct) => OnUi(() => { if (Store.ReloadIfChanged()) controller.Prewarm(); });

    public override Task<IReadOnlyList<UiMic>> MicrophonesAsync(CancellationToken ct) => Task.Run<IReadOnlyList<UiMic>>(() =>
        AudioRecorder.Devices().Select(m => new UiMic(m.Id, m.Name, m.IsDefault, UiProtocol.LooksBluetooth(m.Id, m.Name))).ToList(), ct);

    public override Task<UiMicTest> MicTestAsync(string id, double seconds, CancellationToken ct) => Task.Run(async () =>
    {
        using var r = new AudioRecorder();
        // Name mitgeben: das gewählte Mikrofon an einem anderen USB-Port findet das Diktat auch wieder
        var s = Store.Current;
        r.Start(id, id == s.MicrophoneId ? s.MicrophoneName : "");
        if (id.Length > 0 && r.Missing) { r.Stop(); throw new FluesterException("Dieses Mikrofon ist nicht angeschlossen"); }
        float[] samples;
        try { await Task.Delay(TimeSpan.FromSeconds(seconds), ct); }
        finally { samples = r.Stop(); }
        if (samples.Length == 0) throw new FluesterException("Vom Mikrofon kommen keine Daten");
        // Gesperrt liefert Windows Nullen – Pegel 0 hieße in der Oberfläche „stummgeschaltet oder falsches Mikrofon?“
        if (AudioUtil.IsDead(samples) && !MicrophoneAllowed())
            throw new FluesterException("Mikrofon gesperrt – Windows-Einstellungen › Datenschutz › Mikrofon");
        return UiProtocol.Measure(samples);
    }, ct);

    public override async Task<UiKey> CaptureKeyAsync(int timeoutMs, CancellationToken ct)
    {
        var got = new TaskCompletionSource<(uint Vk, string Name)>(TaskCreationOptions.RunContinuationsAsynchronously);
        await OnUi(() => controller.CaptureHotkey((vk, name) => got.TrySetResult((vk, name))));
        var done = await Task.WhenAny(got.Task, Task.Delay(timeoutMs, ct));
        if (done != got.Task)
        {
            await OnUi(controller.CancelHotkeyCapture);
            // Genau beim Aufgeben doch noch gedrückt? Dann zählt sie.
            if (!got.Task.IsCompletedSuccessfully) throw new FluesterException("Keine Taste gedrückt");
        }
        var (vkCode, keyName) = got.Task.Result;
        var v = HotkeyCapture.Windows(vkCode);
        if (!v.Ok) throw new FluesterException(v.Error!);
        return new UiKey((int)vkCode, string.IsNullOrWhiteSpace(keyName) ? $"Taste {vkCode}" : keyName, HotkeyCapture.JsonName(v.Choice));
    }

    const string MicConsent = @"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";

    /// <summary>Windows-Datenschutz: Mikrofon für das Gerät, für den Nutzer und für Desktop-Apps erlaubt?</summary>
    internal static bool MicrophoneAllowed()
    {
        foreach (var (root, sub) in new[] { (Registry.LocalMachine, MicConsent), (Registry.CurrentUser, MicConsent), (Registry.CurrentUser, MicConsent + @"\NonPackaged") })
        {
            try
            {
                using var k = root.OpenSubKey(sub);
                if (k?.GetValue("Value") is string v && v.Equals("Deny", StringComparison.OrdinalIgnoreCase)) return false;
            }
            catch { /* nicht lesbar = keine Sperre bekannt */ }
        }
        return true;
    }

    static bool Elevated
    {
        get
        {
            try { using var id = WindowsIdentity.GetCurrent(); return new WindowsPrincipal(id).IsInRole(WindowsBuiltInRole.Administrator); }
            catch { return false; }
        }
    }

    public override async Task<IReadOnlyList<UiPermission>> PermissionsAsync(CancellationToken ct)
    {
        bool hook = await OnUi(() => controller.HotkeyActive);
        bool mic = MicrophoneAllowed();
        return new List<UiPermission>
        {
            new("microphone", "Mikrofon", mic, mic
                ? "Windows erlaubt Desktop-Apps das Mikrofon."
                : "Gesperrt: Einstellungen › Datenschutz › Mikrofon – „Mikrofonzugriff“ und „Desktop-Apps den Zugriff erlauben“ einschalten.", true),
            new("keyboard", "Diktat-Taste", hook, hook
                ? "Die Taste wird über einen Tastatur-Hook erkannt."
                : "Der Tastatur-Hook läuft nicht – „Öffnen“ versucht es erneut, sonst Flüster neu starten.", !hook),
            new("typing", "Einfügen in Admin-Fenster", true, Elevated
                ? "Flüster läuft als Administrator – Einfügen klappt überall."
                : "Fenster von Programmen, die als Administrator laufen, nehmen keinen Text an (Windows-Schutz). Dort landet der Text in der Zwischenablage.", false),
        };
    }

    public override Task OpenPermissionAsync(string id, CancellationToken ct)
    {
        switch (id)
        {
            case "microphone":
                Process.Start(new ProcessStartInfo("ms-settings:privacy-microphone") { UseShellExecute = true });
                return Task.CompletedTask;
            case "keyboard":
                return OnUi(controller.RestartHook);
            default:
                throw new FluesterException("Dafür gibt es unter Windows nichts einzustellen");
        }
    }

    public override async Task InstallUpdateAsync(CancellationToken ct)
    {
        var latest = await Updates.LatestAsync(ct);
        if (!Updates.IsNewer(latest, AppVersion)) throw new FluesterException($"Flüster ist aktuell ({AppVersion})");
        await Updater.DownloadAndStartAsync(latest, null, ct);
        // Erst antworten, dann Oberfläche und App beenden – das Update-Skript ersetzt danach den Programmordner
        ui.Post(async _ =>
        {
            await Task.Delay(700);
            UiLauncher.Close();
            TrayApp.Instance?.ExitThread();
        }, null);
    }

    public override Task OnboardingDoneAsync(CancellationToken ct) => OnUi(() =>
    {
        Store.Update(x => x.OnboardingDone = true);
        if (Store.Current.LaunchAtLogin && !Autostart.IsEnabled) Autostart.Set(true);
        controller.Prewarm();
    });
}
