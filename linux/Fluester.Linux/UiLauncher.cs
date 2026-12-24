using System.Diagnostics;
using Fluester.Core;
using Fluester.Engine;

namespace Fluester.Linux;

/// <summary><c>fluester app</c>: öffnet die neue Oberfläche <c>fluester-ui</c> (liegt neben <c>fluester</c>) und sorgt dafür,
/// dass der Dienst läuft – die Oberfläche spricht über den Socket mit ihm (Mikrofone, Taste aufnehmen, Rechte …).
/// Fehlt fluester-ui oder wird <c>--gtk</c>, <c>--check</c> bzw. <c>--screenshots</c> verlangt, kommt das GTK-Fenster.</summary>
static class UiLauncher
{
    /// <summary>Pfad zu fluester-ui (FLUESTER_UI überschreibt, für Tests) oder null.</summary>
    public static string? Exe
    {
        get
        {
            if (Environment.GetEnvironmentVariable("FLUESTER_UI") is { Length: > 0 } env && File.Exists(env)) return env;
            var dir = Path.GetDirectoryName(Environment.ProcessPath);
            if (dir == null) return null;
            var p = Path.Combine(dir, "fluester-ui");
            return File.Exists(p) ? p : null;
        }
    }

    static string PidFile => Path.Combine(Environment.GetEnvironmentVariable("XDG_RUNTIME_DIR") is { Length: > 0 } r ? r : Path.GetTempPath(),
        "fluester-ui.pid");

    public static int Run(string[] args)
    {
        if (args.Contains("--gtk") || args.Contains("--check") || args.Contains("--screenshots") || Exe is not { } exe)
            return Gui.DesktopApp.Run(args.Where(a => a != "--gtk").ToArray());

        Desktop.RepairEnvironment();
        // App-Menü-Eintrag auf Stand halten (wie das GTK-Fenster es tat)
        if (Gui.Integration.RunningInstalled || !File.Exists(Gui.Integration.DesktopFile))
            try { Gui.Integration.Install(); } catch (Exception e) { Log.Write("App-Menü-Eintrag: " + e.Message); }

        // Der Dienst muss laufen – auch während der Einrichtung, die fragt ihn nach Mikrofonen und Rechten
        if (!Daemon.IsRunning())
        {
            Cli.StartDetached();
            for (int i = 0; i < 20 && !Daemon.IsRunning(); i++) Thread.Sleep(100);
        }

        if (Running() is { } pid && Activate(pid)) return 0;

        var onboarding = args.Contains("--onboarding") || !new SettingsStore().Current.OnboardingDone;
        var uiArgs = new List<string>();
        if (onboarding) uiArgs.Add("--onboarding");
        else
        {
            int i = Array.IndexOf(args, "--page");
            if (i >= 0 && i + 1 < args.Length) { uiArgs.Add("--page"); uiArgs.Add(args[i + 1]); }
        }
        // Losgelöst vom Terminal (setsid): Schließen des Terminals schließt das Fenster nicht
        var setsid = Desktop.Which("setsid");
        var psi = new ProcessStartInfo(setsid ?? exe) { UseShellExecute = false, RedirectStandardInput = true, RedirectStandardOutput = true, RedirectStandardError = true };
        if (setsid != null) psi.ArgumentList.Add(exe);
        foreach (var a in uiArgs) psi.ArgumentList.Add(a);
        try
        {
            using var p = Process.Start(psi) ?? throw new FluesterException("Oberfläche startet nicht");
            // Mit setsid gehört die PID setsid, das sofort durch fluester-ui ersetzt wird (exec) – gleiche PID
            File.WriteAllText(PidFile, p.Id.ToString());
            Log.Write($"Oberfläche gestartet ({(onboarding ? "Einrichtung" : "Einstellungen")})");
        }
        catch (Exception e) when (e is not FluesterException)
        {
            Log.Write("Oberfläche startet nicht: " + e.Message + " – nehme das GTK-Fenster");
            return Gui.DesktopApp.Run(args);
        }
        return 0;
    }

    /// <summary>PID einer laufenden Oberfläche, sonst null.</summary>
    static int? Running()
    {
        try
        {
            if (!File.Exists(PidFile) || !int.TryParse(File.ReadAllText(PidFile).Trim(), out var pid)) return null;
            var comm = File.ReadAllText($"/proc/{pid}/comm").Trim();
            return comm.StartsWith("fluester-ui") ? pid : null;
        }
        catch { return null; }
    }

    /// <summary>Fenster der laufenden Oberfläche nach vorn holen (X11 mit xdotool). false = ging nicht, dann neu öffnen.</summary>
    static bool Activate(int pid)
    {
        if (Desktop.Wayland || Desktop.Which("xdotool") is not { } xdo) return false;
        var r = Desktop.Run(xdo, new[] { "search", "--onlyvisible", "--pid", pid.ToString(), "windowactivate" }, timeoutMs: 2000);
        return r.Code == 0;
    }
}
