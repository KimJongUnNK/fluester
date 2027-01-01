using System.Diagnostics;
using Fluester.Core;
using Fluester.Engine;

namespace Fluester.Windows;

/// <summary>Aktualisieren aus der App: neue Version laden und prüfen, Flüster beenden, den Programmordner an Ort und
/// Stelle ersetzen (keine zweite Kopie) und neu starten. Das Ersetzen macht ein kleines PowerShell-Skript, weil
/// Windows laufende Programmdateien sperrt.</summary>
static class Updater
{
    public const string Asset = "Fluester-Windows-x64.zip";

    public static string CurrentVersion => typeof(Updater).Assembly.GetName().Version?.ToString(3) ?? "0.0.0";

    /// <summary>Ordner mit Fluester.exe – genau der wird ersetzt.</summary>
    public static string AppDir => Path.TrimEndingDirectorySeparator(AppContext.BaseDirectory);

    /// <summary>Neuere Version oder null, wenn Flüster aktuell ist.</summary>
    public static async Task<string?> CheckAsync(CancellationToken ct = default)
    {
        var latest = await Updates.LatestAsync(ct);
        return Updates.IsNewer(latest, CurrentVersion) ? latest : null;
    }

    /// <summary>Laden, prüfen und das Ersetzen starten. Danach muss Flüster sich beenden (macht der Aufrufer).</summary>
    public static async Task DownloadAndStartAsync(string version, IProgress<double>? progress, CancellationToken ct = default)
    {
        var work = Path.Combine(Path.GetTempPath(), "fluester-update-" + Guid.NewGuid().ToString("N"));
        try
        {
            var zip = await Updates.DownloadAsync(version, Asset, work, progress, ct);
            Start(zip, restart: true);
        }
        catch
        {
            // Halbes Paket nicht liegen lassen – jeder Versuch nimmt einen neuen Ordner
            try { if (Directory.Exists(work)) Directory.Delete(work, recursive: true); } catch (Exception e) { Log.Write("Update aufräumen: " + e.Message); }
            throw;
        }
    }

    /// <summary>Skript starten, das auf das Ende dieses Prozesses wartet und dann <see cref="AppDir"/> durch das Paket ersetzt.</summary>
    public static void Start(string zip, bool restart)
    {
        var work = Path.GetDirectoryName(Path.GetFullPath(zip))!;
        var script = Path.Combine(work, "apply-update.ps1");
        File.WriteAllText(script, ApplyScript, new System.Text.UTF8Encoding(false));
        var psi = new ProcessStartInfo("powershell.exe")
        {
            UseShellExecute = false,
            CreateNoWindow = true,
            // Nicht im Arbeitsordner starten – Windows löscht keinen Ordner, der Arbeitsverzeichnis eines Prozesses ist
            WorkingDirectory = Path.GetTempPath(),
        };
        foreach (var a in new[] { "-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-File", script,
                     "-ProcessId", Environment.ProcessId.ToString(), "-Zip", Path.GetFullPath(zip), "-Dir", AppDir,
                     "-LogFile", Paths.LogFile, "-Restart", restart ? "1" : "0" })
            psi.ArgumentList.Add(a);
        Log.Write($"Update: ersetze {AppDir} mit {Path.GetFileName(zip)} (Neustart: {restart})");
        Process.Start(psi);
    }

    /// <summary>Bewusst nur ASCII – Windows PowerShell 5.1 liest Skripte ohne BOM sonst falsch.
    /// Sicher: Nur was im Paket steht, wird ersetzt – wer die ZIP direkt nach „Dokumente“ entpackt hat, behält dort alles andere.
    /// Die alten Programmdateien liegen so lange nebenan, bis die neuen da sind, und kommen sonst zurück.</summary>
    const string ApplyScript = """
        param([int]$ProcessId, [string]$Zip, [string]$Dir, [string]$LogFile, [string]$Restart = '1')
        $ErrorActionPreference = 'Stop'
        Set-Location ([IO.Path]::GetTempPath())
        function Log($m) { try { Add-Content -Path $LogFile -Encoding UTF8 -Value ((Get-Date -Format 'yyyy-MM-dd HH:mm:ss') + ' Update: ' + $m) } catch { } }
        $work = Split-Path $Zip -Parent
        $old = "$Dir.fluester-alt"
        $exe = Join-Path $Dir 'Fluester.exe'
        $failed = $false
        # Umbenennen: ganz oder gar nicht. Move-Item dagegen verschiebt einen Ordner mit einer gesperrten Datei nur halb
        function Move-Entry($from, $to) {
            if (Test-Path -LiteralPath $from -PathType Container) { [IO.Directory]::Move($from, $to) } else { [IO.File]::Move($from, $to) }
        }
        # Verschieben und Loeschen scheitern kurz, wenn der Virenscanner oder Explorer eine Datei festhaelt - ein paar Mal versuchen
        function Retry($action) {
            for ($i = 0; ; $i++) {
                try { & $action; return } catch { if ($i -ge 19) { throw }; Start-Sleep -Milliseconds 500 }
            }
        }
        try {
            # Warten, bis Fluester beendet ist (Programmdateien sind sonst gesperrt)
            try { Wait-Process -Id $ProcessId -Timeout 30 -ErrorAction SilentlyContinue } catch { }
            if (Get-Process -Id $ProcessId -ErrorAction SilentlyContinue) { Stop-Process -Id $ProcessId -Force; Start-Sleep -Milliseconds 500 }
            # Oberflaeche aus diesem Ordner, die Fluester nicht (mehr) kennt, z. B. nach einem Absturz - sie sperrt den Ordner
            Get-Process -Name 'fluester-ui' -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq (Join-Path $Dir 'fluester-ui.exe') } | Stop-Process -Force -ErrorAction SilentlyContinue
            $out = Join-Path $work 'neu'
            if (Test-Path $out) { Remove-Item $out -Recurse -Force }
            # Entpacken: .NET-ZipFile direkt (Expand-Archive scheitert je nach Modulversion), sonst tar.exe von Windows
            try {
                Add-Type -AssemblyName System.IO.Compression.FileSystem
                [System.IO.Compression.ZipFile]::ExtractToDirectory($Zip, $out)
            } catch {
                Log ('ZipFile fehlgeschlagen, nehme tar: ' + $_)
                if (Test-Path $out) { Remove-Item $out -Recurse -Force }
                New-Item -ItemType Directory -Path $out -Force | Out-Null
                & "$env:SystemRoot\System32\tar.exe" -xf $Zip -C $out
                if ($LASTEXITCODE -ne 0) { throw ('tar fehlgeschlagen: ' + $LASTEXITCODE) }
            }
            if (-not (Test-Path (Join-Path $out 'Fluester.exe'))) { throw 'Fluester.exe fehlt im Paket' }
            $names = @(Get-ChildItem -LiteralPath $out -Force | ForEach-Object { $_.Name })
            if (Test-Path -LiteralPath $old) { Remove-Item -LiteralPath $old -Recurse -Force }
            New-Item -ItemType Directory -Path $old -Force | Out-Null
            $copying = $false
            try {
                foreach ($n in $names) {
                    $from = Join-Path $Dir $n
                    if (Test-Path -LiteralPath $from) { Retry { Move-Entry $from (Join-Path $old $n) } }
                }
                $copying = $true
                foreach ($n in $names) { Copy-Item -LiteralPath (Join-Path $out $n) -Destination $Dir -Recurse -Force }
                if (-not (Test-Path -LiteralPath $exe)) { throw 'Kopieren unvollstaendig' }
            } catch {
                $err = $_
                Log ('Ersetzen fehlgeschlagen, stelle alte Version wieder her: ' + $err)
                foreach ($n in $names) {
                    $to = Join-Path $Dir $n
                    $back = Join-Path $old $n
                    # Noch nicht beiseitegelegt: unveraendert lassen. Nur neu im Paket: wieder weg
                    $moved = Test-Path -LiteralPath $back
                    if (($moved -or $copying) -and (Test-Path -LiteralPath $to)) { Retry { Remove-Item -LiteralPath $to -Recurse -Force } }
                    if ($moved) { Retry { Move-Entry $back $to } }
                }
                Remove-Item -LiteralPath $old -Recurse -Force -ErrorAction SilentlyContinue
                throw $err
            }
            foreach ($n in $names) {
                $item = Get-Item -LiteralPath (Join-Path $Dir $n) -Force
                if ($item.PSIsContainer) { Get-ChildItem -LiteralPath $item.FullName -Recurse -File | Unblock-File -ErrorAction SilentlyContinue } else { Unblock-File -LiteralPath $item.FullName -ErrorAction SilentlyContinue }
            }
            Remove-Item -LiteralPath $old -Recurse -Force -ErrorAction SilentlyContinue
            $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Fluester'
            $entry = Get-ItemProperty -Path $key -ErrorAction SilentlyContinue
            if ($entry -and $entry.InstallLocation -eq $Dir) {
                Set-ItemProperty -Path $key -Name 'DisplayVersion' -Value (Get-Item -LiteralPath $exe).VersionInfo.ProductVersion
            }
            Log ('fertig: ' + (Get-Item -LiteralPath $exe).VersionInfo.ProductVersion)
        } catch {
            $failed = $true
            Log ('fehlgeschlagen: ' + $_)
        } finally {
            if ($Restart -eq '1' -and (Test-Path -LiteralPath $exe)) {
                if ($failed) { Start-Process -FilePath $exe -ArgumentList '--update-failed' } else { Start-Process -FilePath $exe }
            }
            # Paket und Skript aufraeumen (das Skript ist schon geladen)
            Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue
        }
        """;
}
