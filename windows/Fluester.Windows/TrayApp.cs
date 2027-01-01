using System.Drawing;
using System.Windows.Forms;
using Fluester.Core;
using Fluester.Engine;
using Fluester.Windows.Ui;
using Microsoft.Win32;

namespace Fluester.Windows;

/// <summary>Flüster im Infobereich der Taskleiste: Symbol, Menü, Fenster.</summary>
sealed class TrayApp : ApplicationContext
{
    public static TrayApp? Instance { get; private set; }

    static Icon? appIcon;
    public static Icon AppIcon => appIcon ??= LoadIcon();

    readonly SettingsStore store = new();
    readonly HistoryStore history = new();
    readonly ISecretStore secrets = new WinSecretStore();
    readonly DictationController controller;
    readonly NotifyIcon tray;
    readonly ContextMenuStrip menu = new();
    readonly Icon idleIcon, recordingIcon, busyIcon;
    SettingsForm? settingsForm;
    OnboardingForm? onboardingForm;
    readonly SynchronizationContext ui;
    readonly SettingsFileWatcher settingsWatcher;
    readonly UiPipeServer uiChannel;
    bool lastLaunchAtLogin;
    readonly Action? exiting;

    /// <param name="updateFailed">Das Update-Skript hat diese (alte) Version wieder gestartet.</param>
    /// <param name="exiting">Aufnahme und Tastatur sind beendet – ab jetzt darf Flüster neu starten.</param>
    public TrayApp(bool background, bool updateFailed = false, Action? exiting = null)
    {
        Instance = this;
        this.exiting = exiting;
        controller = new DictationController(store, history, secrets);
        idleIcon = new Icon(AppIcon, SystemInformation.SmallIconSize);
        recordingIcon = Badge(idleIcon, Color.FromArgb(255, 59, 48));
        busyIcon = Badge(idleIcon, Color.FromArgb(255, 159, 10));
        // Cancel ist vorbelegt, solange das Menü leer ist – sonst bliebe der erste Rechtsklick ohne Wirkung
        menu.Opening += (_, e) => { BuildMenu(); e.Cancel = false; };
        tray = new NotifyIcon { Icon = idleIcon, Text = "Flüster", Visible = true, ContextMenuStrip = menu };
        tray.MouseClick += (_, e) => { if (e.Button == MouseButtons.Left) ShowSettings(SettingsPage.General); };
        controller.StateChanged += RefreshIcon;
        controller.Start();
        RefreshIcon();
        // Schon füllen, damit das erste Öffnen die Größe kennt und das Menü über der Taskleiste landet
        try { BuildMenu(); }
        catch (Exception e) { Log.Write("Menü: " + e.Message); }

        // Änderungen der Oberfläche (fluester-ui schreibt settings.json) sofort übernehmen – auf dem UI-Thread
        ui = SynchronizationContext.Current ?? new WindowsFormsSynchronizationContext();
        settingsWatcher = new SettingsFileWatcher(store, a => ui.Post(_ => a(), null), () => controller.Prewarm());
        lastLaunchAtLogin = store.Current.LaunchAtLogin;
        store.Changed += SyncAutostart;
        try { Autostart.Repair(wanted: store.Current is { OnboardingDone: true, LaunchAtLogin: true }); }
        catch (Exception e) { Log.Write("Autostart: " + e.Message); }
        uiChannel = new UiPipeServer(new WinUiHost(store, secrets, controller, ui));
        uiChannel.Start();
        SystemEvents.SessionSwitch += SessionSwitched;
        SystemEvents.PowerModeChanged += PowerChanged;
        SystemEvents.SessionEnding += SessionEnding;

        var s = store.Current;
        if (!s.OnboardingDone) ShowOnboarding();
        // Von Hand gestartet (Startmenü, Doppelklick) → Fenster wie eine App; Autostart bleibt still im Infobereich
        else if (!background) ShowSettings(SettingsPage.General);
        if (updateFailed)
            tray.ShowBalloonTip(8000, "Update nicht geklappt", "Flüster läuft in der bisherigen Version weiter. Bitte später noch einmal versuchen.", ToolTipIcon.Warning);
    }

    /// <summary>Gesperrt (Win+L) oder anderes Konto: Aufnahme beenden – das Loslassen der Taste kommt dort nie an.</summary>
    void SessionSwitched(object? sender, SessionSwitchEventArgs e) => ui.Post(_ =>
    {
        switch (e.Reason)
        {
            case SessionSwitchReason.SessionLock or SessionSwitchReason.ConsoleDisconnect or SessionSwitchReason.RemoteDisconnect:
                TextInserter.SessionLocked = true;
                controller.Interrupt();
                break;
            case SessionSwitchReason.SessionUnlock or SessionSwitchReason.ConsoleConnect or SessionSwitchReason.RemoteConnect:
                TextInserter.SessionLocked = false;
                break;
        }
    }, null);

    void PowerChanged(object? sender, PowerModeChangedEventArgs e)
    {
        if (e.Mode == PowerModes.Suspend) ui.Post(_ => controller.Interrupt(), null);
    }

    void SessionEnding(object? sender, SessionEndingEventArgs e) => Log.Write("Windows meldet ab oder fährt herunter");

    bool closedHintShown;

    /// <summary>„Mit Windows starten“ umgestellt (auch aus der Oberfläche) → Autostart-Eintrag anpassen. Nur bei echter
    /// Änderung, damit ein im Task-Manager abgeschalteter Autostart nicht bei jedem Speichern zurückkommt.</summary>
    void SyncAutostart(Settings s)
    {
        if (s.LaunchAtLogin == lastLaunchAtLogin) return;
        lastLaunchAtLogin = s.LaunchAtLogin;
        if (!s.OnboardingDone) return;
        try { if (Autostart.IsEnabled != s.LaunchAtLogin) Autostart.Set(s.LaunchAtLogin); }
        catch (Exception e) { Log.Write("Autostart: " + e.Message); }
    }

    /// <summary>Einmal pro Start erklären, dass Schließen des Fensters Flüster nicht beendet.</summary>
    void ClosedHint()
    {
        if (closedHintShown) return;
        closedHintShown = true;
        tray.ShowBalloonTip(4000, "Flüster läuft weiter", $"{store.Current.HotkeyLabel()} halten, sprechen, loslassen. Fenster und Menü: Symbol hier unten rechts.", ToolTipIcon.None);
    }

    static Icon LoadIcon()
    {
        using var s = typeof(TrayApp).Assembly.GetManifestResourceStream("fluester.ico");
        return s != null ? new Icon(s) : SystemIcons.Application;
    }

    /// <summary>Kleiner farbiger Punkt unten rechts auf dem Symbol (Aufnahme = rot, Verarbeitung = orange).</summary>
    static Icon Badge(Icon baseIcon, Color color)
    {
        using var bmp = baseIcon.ToBitmap();
        using (var g = Graphics.FromImage(bmp))
        {
            g.SmoothingMode = System.Drawing.Drawing2D.SmoothingMode.AntiAlias;
            int d = bmp.Width / 2;
            using var b = new SolidBrush(color);
            using var p = new Pen(Color.White, Math.Max(1, bmp.Width / 16f));
            g.FillEllipse(b, bmp.Width - d - 1, bmp.Height - d - 1, d, d);
            g.DrawEllipse(p, bmp.Width - d - 1, bmp.Height - d - 1, d, d);
        }
        var h = bmp.GetHicon();
        var icon = (Icon)Icon.FromHandle(h).Clone();
        Native.DestroyIcon(h);
        return icon;
    }

    void RefreshIcon()
    {
        tray.Icon = controller.State switch
        {
            DictationState.Recording => recordingIcon,
            DictationState.Processing => busyIcon,
            _ => idleIcon,
        };
        tray.Text = controller.State switch
        {
            DictationState.Recording => "Flüster – hört zu",
            DictationState.Processing => "Flüster – schreibt",
            _ => "Flüster – " + store.Current.HotkeyLabel() + " halten",
        };
    }

    string StatusLine()
    {
        if (!controller.HotkeyActive) return "Taste nicht aktiv – Flüster neu starten";
        return controller.State switch
        {
            DictationState.Recording => "Hört zu …",
            DictationState.Processing => "Schreibt …",
            _ => $"Bereit – {store.Current.HotkeyLabel()} halten zum Diktieren",
        };
    }

    void BuildMenu()
    {
        // Entsorgen statt nur entfernen – sonst bleiben bei jedem Öffnen die alten Untermenüs samt Fenstern liegen
        foreach (var old in menu.Items.Cast<ToolStripItem>().ToArray()) old.Dispose();
        var s = store.Current;
        var st = history.Summary;
        // Kopfzeile: kleine graue Überschrift statt ausgegrautem Eintrag
        menu.Items.Add(Header(StatusLine(), Theme.Secondary));
        if (controller.LastError is { } err) menu.Items.Add(Header("⚠ " + Shorten(err, 70), Theme.Warn, err));
        menu.Items.Add(new ToolStripSeparator());

        menu.Items.Add(controller.State == DictationState.Recording ? "Diktat beenden" : "Freihändig diktieren", null, (_, _) => controller.ToggleFromMenu());
        menu.Items.Add(new ToolStripMenuItem("Letztes Diktat erneut einfügen", null, (_, _) => controller.PasteLast()) { Enabled = history.Last != null });

        var hist = new ToolStripMenuItem("Verlauf");
        if (history.Items.Count == 0) hist.DropDownItems.Add(new ToolStripMenuItem("Noch keine Diktate") { Enabled = false });
        foreach (var h in history.Items.Take(12))
        {
            var text = h.Text;
            hist.DropDownItems.Add(new ToolStripMenuItem(Plain(Shorten(text.Replace("\n", " "), 60)), null, (_, _) => TextInserter.SetClipboardText(text))
            {
                ToolTipText = "Klicken zum Kopieren · " + (h.AppName.Length > 0 ? h.AppName + " · " : "") + h.Date.ToString("g"),
            });
        }
        hist.DropDownItems.Add(new ToolStripSeparator());
        hist.DropDownItems.Add("Ganzen Verlauf zeigen …", null, (_, _) => ShowSettings(SettingsPage.History));
        menu.Items.Add(hist);
        menu.Items.Add(Header($"{st.WeekWords:N0} Wörter diese Woche · {st.Wpm} WPM · {st.MinutesSaved} min gespart", Theme.Secondary));
        menu.Items.Add(new ToolStripSeparator());

        var engine = new ToolStripMenuItem("Erkennung: " + s.Engine.Label());
        foreach (var e in Enum.GetValues<EngineChoice>())
            engine.DropDownItems.Add(new ToolStripMenuItem(e.Label(), null, (_, _) => { store.Update(x => x.Engine = e); controller.Prewarm(); }) { Checked = e == s.Engine });
        menu.Items.Add(engine);
        var cleanup = new ToolStripMenuItem("KI: " + s.Cleanup.Label());
        foreach (var c in Enum.GetValues<CleanupChoice>())
            cleanup.DropDownItems.Add(new ToolStripMenuItem(c.Label(), null, (_, _) => store.Update(x => x.Cleanup = c)) { Checked = c == s.Cleanup });
        menu.Items.Add(cleanup);
        menu.Items.Add(new ToolStripSeparator());
        menu.Items.Add("Einstellungen …", null, (_, _) => ShowSettings(SettingsPage.General));
        menu.Items.Add("Einrichtung …", null, (_, _) => ShowOnboarding());
        menu.Items.Add(new ToolStripSeparator());
        menu.Items.Add("Flüster beenden", null, (_, _) => Quit("Menü"));
        Theme.StyleMenu(menu);
    }

    /// <summary>„&amp;“ ist in Menüs das Zeichen für Tastenkürzel und verschwände („Müller &amp; Söhne“).</summary>
    static string Plain(string s) => s.Replace("&", "&&");

    static ToolStripLabel Header(string text, Color color, string? tooltip = null) => new(Plain(text))
    {
        ForeColor = color,
        Font = Theme.Small,
        ToolTipText = tooltip,
        TextAlign = ContentAlignment.MiddleLeft,
    };

    static string Shorten(string s, int max) => s.Length > max ? s[..max] + "…" : s;

    public void ShowSettings(SettingsPage page)
    {
        // Mitten in der Einrichtung: dort weitermachen, statt sie samt laufendem Modell-Download zu schließen
        if (!store.Current.OnboardingDone && UiLauncher.OnboardingOpen) { ShowOnboarding(); return; }
        // Neue Oberfläche (fluester-ui.exe); fehlt sie oder startet sie nicht, das eingebaute Fenster
        if (UiLauncher.Open(page.ToString().ToLowerInvariant(), onboarding: false, () => ui.Post(_ => ClosedHint(), null), () => ui.Post(_ => ShowSettings(page), null))) return;
        if (settingsForm == null || settingsForm.IsDisposed)
        {
            settingsForm = new SettingsForm(store, history, secrets, controller);
            settingsForm.FormClosed += (_, _) =>
            {
                settingsForm = null;
                ClosedHint();
            };
        }
        settingsForm.Show(page);
        settingsForm.Show();
        if (settingsForm.WindowState == FormWindowState.Minimized) settingsForm.WindowState = FormWindowState.Normal;
        settingsForm.Activate();
    }

    public void ShowOnboarding()
    {
        if (UiLauncher.Open(null, onboarding: true, failed: () => ui.Post(_ => ShowOnboarding(), null))) return;
        if (onboardingForm == null || onboardingForm.IsDisposed)
        {
            onboardingForm = new OnboardingForm(store, secrets, () => controller.Prewarm());
            onboardingForm.FormClosed += (_, _) => onboardingForm = null;
        }
        onboardingForm.Show();
        onboardingForm.Activate();
    }

    bool quitting;

    /// <summary>Flüster beenden; der Grund steht im Protokoll – fehlt er dort, wurde das Programm abgeschossen.</summary>
    public void Quit(string reason)
    {
        if (quitting) return;
        quitting = true;
        Log.Write($"Beendet ({reason})");
        ExitThread();
    }

    protected override void ExitThreadCore()
    {
        SystemEvents.SessionSwitch -= SessionSwitched;
        SystemEvents.PowerModeChanged -= PowerChanged;
        SystemEvents.SessionEnding -= SessionEnding;
        uiChannel.Dispose();
        settingsWatcher.Dispose();
        UiLauncher.Close();
        tray.Visible = false;
        tray.Dispose();
        controller.Dispose();
        exiting?.Invoke();
        // Lädt das Modell gerade, dauert das einige Sekunden – ein Neustart muss darauf nicht warten
        WhisperLocalEngine.Unload(TimeSpan.FromSeconds(25));
        base.ExitThreadCore();
    }
}
