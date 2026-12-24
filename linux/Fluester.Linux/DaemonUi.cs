using System.Diagnostics;
using System.Net.Sockets;
using Fluester.Core;
using Fluester.Engine;

namespace Fluester.Linux;

/// <summary>Kanal zur Oberfläche (fluester-ui) über den bestehenden Socket: Zeilen, die mit „{“ beginnen, sind JSON nach
/// rust/IPC.md und laufen je Verbindung auf eigenem Task – lange Anfragen (Taste aufnehmen, Probeaufnahme, KI) halten
/// weder die Warteschlange des Dienstes noch andere Anfragen auf. Alte Textbefehle bleiben wie gehabt.</summary>
sealed partial class Daemon
{
    TaskCompletionSource<ushort>? keyCapture;
    SettingsFileWatcher? settingsFileWatcher;
    bool lastLaunchAtLogin;
    UiHost? uiHost;

    /// <summary>Tasten vom Gerät: während „Taste aufnehmen“ nicht an die Diktat-Taste weitergeben.</summary>
    void OnKey(ushort code, int value)
    {
        var capture = Volatile.Read(ref keyCapture);
        if (capture != null)
        {
            if (value == 1) capture.TrySetResult(code);
            return;
        }
        tracker.Feed(code, value);
    }

    /// <summary>Einstellungen beobachten (Oberfläche, Editor, CLI) und „Beim Anmelden starten“ mit dem Autostart abgleichen.</summary>
    void WatchSettingsFile()
    {
        settingsFileWatcher = new SettingsFileWatcher(store, Post, Prewarm);
        lastLaunchAtLogin = store.Current.LaunchAtLogin;
        store.Changed += s =>
        {
            if (s.LaunchAtLogin == lastLaunchAtLogin) return;
            lastLaunchAtLogin = s.LaunchAtLogin;
            if (!s.OnboardingDone) return;
            try { if (Setup.AutostartEnabled != s.LaunchAtLogin) Setup.Autostart(s.LaunchAtLogin); }
            catch (Exception e) { Log.Write("Autostart: " + e.Message); }
        };
    }

    /// <summary>Eine angenommene Verbindung: JSON → eigener Task (true), sonst false (alter Textbefehl).</summary>
    bool TryServeJson(Socket client)
    {
        var first = new byte[1];
        client.ReceiveTimeout = 2000;
        int n;
        try { n = client.Receive(first, SocketFlags.Peek); }
        catch (SocketException) { return false; }
        if (n != 1 || first[0] != (byte)'{') return false;
        client.ReceiveTimeout = 0;
        uiHost ??= new UiHost(this);
        var host = uiHost;
        _ = Task.Run(async () =>
        {
            using var stream = new NetworkStream(client, ownsSocket: true);
            try { await UiProtocol.ServeAsync(stream, host); }
            catch (Exception e) when (e is IOException or SocketException or ObjectDisposedException) { }
            catch (Exception e) { Log.Write("UI-Kanal: " + e); }
        });
        return true;
    }

    /// <summary>Auf der Warteschlange des Dienstes ausführen und auf das Ergebnis warten.</summary>
    Task<T> OnQueue<T>(Func<T> f)
    {
        var tcs = new TaskCompletionSource<T>(TaskCreationOptions.RunContinuationsAsynchronously);
        Post(() =>
        {
            try { tcs.SetResult(f()); }
            catch (Exception e) { tcs.SetException(e); }
        });
        if (queue.IsAddingCompleted) tcs.TrySetException(new FluesterException("Flüster beendet sich gerade"));
        return tcs.Task;
    }

    /// <summary>Flüster losgelöst neu starten (z. B. nach dem Einrichten der Rechte – erst ein neuer Prozess hat die Gruppe
    /// „input“, über „sg input“). Der Helfer läuft außerhalb der eigenen systemd-Einheit, sonst stürbe er mit ihr.</summary>
    void RestartDetached(string why)
    {
        var self = Environment.ProcessPath!;
        var script = "sleep 1.5; exec \"$0\" start";
        ProcessStartInfo psi;
        if (Environment.GetEnvironmentVariable("INVOCATION_ID") != null && Desktop.Which("systemd-run") is { } sr)
        {
            psi = new ProcessStartInfo(sr) { UseShellExecute = false, RedirectStandardOutput = true, RedirectStandardError = true };
            foreach (var a in new[] { "--user", "--collect", "--quiet", "--", "/bin/sh", "-c", script, self }) psi.ArgumentList.Add(a);
        }
        else
        {
            psi = new ProcessStartInfo(Desktop.Which("setsid") ?? "/bin/sh") { UseShellExecute = false, RedirectStandardOutput = true, RedirectStandardError = true };
            if (psi.FileName != "/bin/sh") psi.ArgumentList.Add("/bin/sh");
            foreach (var a in new[] { "-c", script, self }) psi.ArgumentList.Add(a);
        }
        Log.Write("Neustart: " + why);
        Process.Start(psi);
        // Erst antworten, dann beenden
        _ = Task.Run(async () => { await Task.Delay(400); Post(() => Shutdown(why)); });
    }

    /// <summary>Was die Oberfläche unter Linux vom laufenden Dienst bekommt.</summary>
    sealed class UiHost(Daemon d) : UiHostBase(d.store, d.secrets)
    {
        public override string AppVersion => typeof(Daemon).Assembly.GetName().Version?.ToString(3) ?? "0.0.0";
        public override string Os => "linux";

        public override Task<UiStatus> StatusAsync(CancellationToken ct) => d.OnQueue(() =>
        {
            var s = d.store.Current;
            var state = d.state switch { State.Recording => "recording", State.Processing => "processing", _ => "idle" };
            var mic = s.MicrophoneId.Length == 0 ? "" : s.MicrophoneName.Length > 0 ? s.MicrophoneName : d.MicDescription(s.MicrophoneId);
            return new UiStatus(state, s.HotkeyLabel(linux: true), mic, d.problems.ToList(), s.Engine.Label());
        });

        public override Task ReloadSettingsAsync(CancellationToken ct) => d.OnQueue(() => d.store.ReloadIfChanged());

        public override Task<IReadOnlyList<UiMic>> MicrophonesAsync(CancellationToken ct) => Task.Run<IReadOnlyList<UiMic>>(() =>
            Recorder.Devices().Select(m => new UiMic(m.Id, m.Name + (m.Muted ? " (stummgeschaltet)" : ""), m.IsDefault,
                UiProtocol.LooksBluetooth(m.Id, m.Name))).ToList(), ct);

        public override Task<UiMicTest> MicTestAsync(string id, double seconds, CancellationToken ct) => Task.Run(async () =>
        {
            var dev = Recorder.Resolve(id, out bool missing);
            if (missing) throw new FluesterException("Dieses Mikrofon ist nicht angeschlossen");
            using var rec = new Recorder();
            rec.Start(dev);
            float[] samples;
            try { await Task.Delay(TimeSpan.FromSeconds(seconds), ct); }
            finally { samples = rec.Stop(); }
            if (rec.LastError != null) throw new FluesterException("Aufnahme fehlgeschlagen: " + rec.LastError);
            if (samples.Length == 0) throw new FluesterException("Vom Mikrofon kommen keine Daten");
            return UiProtocol.Measure(samples);
        }, ct);

        public override async Task<UiKey> CaptureKeyAsync(int timeoutMs, CancellationToken ct)
        {
            var got = new TaskCompletionSource<ushort>(TaskCreationOptions.RunContinuationsAsynchronously);
            if (Interlocked.CompareExchange(ref d.keyCapture, got, null) != null) throw new FluesterException("Es wird schon eine Taste aufgenommen");
            try
            {
                var done = await Task.WhenAny(got.Task, Task.Delay(timeoutMs, ct));
                if (done != got.Task || !got.Task.IsCompletedSuccessfully)
                    throw new FluesterException(InputAccess.Active ? "Keine Taste gedrückt" : "Keine Taste gedrückt – Flüster kann die Tastatur noch nicht lesen (Berechtigungen)");
            }
            finally
            {
                Volatile.Write(ref d.keyCapture, null);
                // Was während der Aufnahme gedrückt war, zählt nicht als Diktat-Taste
                d.Post(() => { d.tracker.Reset(); d.gestures.Reset(); });
            }
            int code = got.Task.Result;
            var v = HotkeyCapture.Linux(code);
            if (!v.Ok) throw new FluesterException(v.Error!);
            return new UiKey(code, HotkeyCapture.LinuxEvdevName(code), HotkeyCapture.JsonName(v.Choice));
        }

        public override Task<IReadOnlyList<UiPermission>> PermissionsAsync(CancellationToken ct) => Task.Run<IReadOnlyList<UiPermission>>(() =>
        {
            bool admin = Gui.Service.PkexecAvailable;
            bool keys = InputAccess.Active;
            string? typing = d.keyboardProblem;
            var tools = Setup.Tools();
            var rec = tools.First(t => t.Title == "Aufnahme");
            var clip = tools.First(t => t.Title == "Zwischenablage");
            return new List<UiPermission>
            {
                new("keyboard", "Diktat-Taste (Gruppe „input“)", keys, keys
                    ? "Flüster liest die Taste direkt von der Tastatur – unter X11 und Wayland."
                    : InputAccess.Registered
                        ? "Eingetragen, wirkt aber erst nach Neustart von Flüster („Öffnen“) oder Ab- und Anmelden."
                        : "Flüster ist nicht in der Gruppe „input“ und hört die Taste nicht. „Öffnen“ richtet das mit Passwort ein.", !keys && (admin || InputAccess.Registered)),
                new("typing", "Einfügen (/dev/uinput)", typing == null, typing == null
                    ? "Flüster fügt über eine virtuelle Tastatur ein."
                    : typing + " – Text landet solange in der Zwischenablage.", typing != null && admin),
                new("microphone", "Aufnahme", rec.Found != null, rec.Found != null
                    ? "Aufnahme über " + rec.Found + "."
                    : $"Kein Aufnahme-Werkzeug – Paket „{rec.Package}“.", rec.Found == null && admin && Setup.PackageManager != null),
                new("clipboard", "Zwischenablage", clip.Found != null, clip.Found != null
                    ? "Zwischenablage über " + clip.Found + "."
                    : $"Fehlt – Paket „{clip.Package}“.", clip.Found == null && admin && Setup.PackageManager != null),
            };
        }, ct);

        public override async Task OpenPermissionAsync(string id, CancellationToken ct)
        {
            switch (id)
            {
                case "keyboard" or "typing":
                    var (addGroup, fixUinput) = Setup.MissingRights();
                    if (addGroup || fixUinput)
                    {
                        var err = await Gui.Service.RunAsAdminAsync(Setup.RightsScript(addGroup, fixUinput, Environment.UserName));
                        if (err != null) throw new FluesterException(err);
                    }
                    else if (InputAccess.Active && d.keyboardProblem == null)
                        throw new FluesterException("Ist schon eingerichtet");
                    // Neuer Prozess (über „sg input“) hat die Rechte sofort
                    d.RestartDetached("Rechte eingerichtet");
                    return;
                case "microphone" or "clipboard":
                    var title = id == "microphone" ? "Aufnahme" : "Zwischenablage";
                    var tool = Setup.Tools().First(t => t.Title == title);
                    if (tool.Found != null) throw new FluesterException("Ist schon da");
                    var e2 = await Gui.Service.InstallPackagesAsync(new[] { tool.Package });
                    if (e2 != null) throw new FluesterException(e2);
                    return;
                default:
                    throw new FluesterException("Dafür gibt es unter Linux nichts einzustellen");
            }
        }

        public override async Task<UiUpdate> CheckUpdateAsync(CancellationToken ct)
        {
            var u = await base.CheckUpdateAsync(ct);
            return u.Available && !Gui.Integration.RunningInstalled
                ? u with { Notes = "Diese Installation aktualisiert sich nicht selbst – neu installieren mit scripts/install.sh oder dem Paket von GitHub." }
                : u;
        }

        public override async Task InstallUpdateAsync(CancellationToken ct)
        {
            if (!Gui.Integration.RunningInstalled)
                throw new FluesterException("Diese Installation aktualisiert sich nicht selbst – neueste Version: https://github.com/KimJongUnNK/fluester/releases/latest");
            var latest = await Updates.LatestAsync(ct);
            if (!Updates.IsNewer(latest, AppVersion)) throw new FluesterException($"Flüster ist aktuell ({AppVersion})");
            if (Desktop.Which("curl") == null) throw new FluesterException("curl fehlt – bitte installieren");
            // install.sh stoppt Flüster und die Oberfläche, ersetzt die Dateien und startet Flüster wieder. Es muss außerhalb
            // dieses Prozesses (und seiner systemd-Einheit) laufen, sonst endet es mit ihm.
            var script = "curl -fsSL https://raw.githubusercontent.com/KimJongUnNK/fluester/main/scripts/install.sh | FLUESTER_NO_SETUP=1 bash >> \"$0\" 2>&1";
            ProcessStartInfo psi;
            if (Desktop.Which("systemd-run") is { } sr && Environment.GetEnvironmentVariable("INVOCATION_ID") != null)
            {
                psi = new ProcessStartInfo(sr) { UseShellExecute = false, RedirectStandardOutput = true, RedirectStandardError = true };
                foreach (var a in new[] { "--user", "--collect", "--quiet", "--", "/bin/bash", "-c", script, Paths.LogFile }) psi.ArgumentList.Add(a);
            }
            else
            {
                psi = new ProcessStartInfo(Desktop.Which("setsid") ?? "/bin/bash") { UseShellExecute = false, RedirectStandardOutput = true, RedirectStandardError = true };
                if (psi.FileName != "/bin/bash") psi.ArgumentList.Add("/bin/bash");
                foreach (var a in new[] { "-c", script, Paths.LogFile }) psi.ArgumentList.Add(a);
            }
            Log.Write($"Update auf {latest} gestartet (install.sh)");
            Process.Start(psi);
        }

        public override Task OnboardingDoneAsync(CancellationToken ct) => d.OnQueue(() =>
        {
            d.store.Update(x => x.OnboardingDone = true);
            try { Setup.Autostart(d.store.Current.LaunchAtLogin); }
            catch (Exception e) { Log.Write("Autostart: " + e.Message); }
            d.lastLaunchAtLogin = d.store.Current.LaunchAtLogin;
            d.Prewarm();
            return true;
        });

        public override Task UnloadModelAsync(CancellationToken ct) => d.OnQueue(() => { WhisperLocalEngine.Unload(); return true; });
    }
}
