# Prompt für eine lokale Claude-Code-Session (Fehlersuche direkt am Rechner)

Claude Code lokal starten (Windows: PowerShell, Mac: Terminal), am besten im geklonten Repo
(`git clone https://github.com/KimJongUnNK/fluester` → `cd fluester`), dann den Block unten einfügen.

---

Du läufst lokal auf meinem Rechner, auf dem Flüster (Diktier-App, Repo KimJongUnNK/fluester) installiert ist.
Ziel: Fehler direkt am echten System sehen, Ursache finden, beheben. Keine Vermutungen – erst messen, dann fixen.
Antworte auf Deutsch, kurz und direkt.

**1. Lage erfassen (nur lesen, nichts ändern):**
- System: `[Environment]::OSVersion`, `$PSVersionTable`, Bildschirm-Skalierung, hell/dunkel
  (`HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize` → AppsUseLightTheme).
- Installation: `%LOCALAPPDATA%\Programs\Fluester\` – Version von `Fluester.exe`, liegt `fluester-ui.exe` daneben?
- Prozesse: `Get-Process Fluester, fluester-ui -ErrorAction SilentlyContinue | Select Name,Id,StartTime,Path`.
- Log: `%LOCALAPPDATA%\Fluester\fluester.log` – die letzten 200 Zeilen lesen, Fehler/Warnungen zusammenfassen.
- Einstellungen: `%APPDATA%\Fluester\settings.json` (lesen ok). **`keys.dat` niemals lesen oder ausgeben** (API-Schlüssel).
- Verlauf: `%LOCALAPPDATA%\Fluester\history.json` – nur Anzahl/letzte Zeitstempel, keine Inhalte ausgeben.

**2. Live mit der laufenden App reden** (Kanal aus `rust/IPC.md`, Named Pipe, eine JSON-Zeile pro Anfrage):
```powershell
function Ask($json) {
  $p = New-Object System.IO.Pipes.NamedPipeClientStream('.', "fluester-ui-$env:USERNAME", 'InOut')
  $p.Connect(3000); $w = New-Object IO.StreamWriter($p); $w.AutoFlush = $true
  $w.WriteLine($json); $r = (New-Object IO.StreamReader($p)).ReadLine(); $p.Dispose(); $r
}
Ask '{"cmd":"hello","client":"debug","version":"0"}'
Ask '{"cmd":"status"}'
Ask '{"cmd":"permissions"}'
Ask '{"cmd":"mics"}'
```
Antwortet nichts → App läuft nicht oder Pipe-Server kaputt (Log prüfen).

**3. Selbsttest und Bilder:**
- `& "$env:LOCALAPPDATA\Programs\Fluester\Fluester.exe" --selftest` (Ausgabe vollständig lesen).
- Wenn es um Aussehen geht: Bildschirmfoto machen und selbst ansehen:
```powershell
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$b = [Windows.Forms.SystemInformation]::VirtualScreen
$bmp = New-Object Drawing.Bitmap $b.Width, $b.Height
[Drawing.Graphics]::FromImage($bmp).CopyFromScreen($b.Left, $b.Top, 0, 0, $bmp.Size)
$bmp.Save("$env:TEMP\fluester-shot.png"); "$env:TEMP\fluester-shot.png"
```
  Einstellungen gezielt öffnen: `fluester-ui.exe --page general|recognition|cleanup|styles|dictionary|snippets|history|permissions|about`,
  Einrichtung: `fluester-ui.exe --onboarding`.

**4. Fehler nachstellen:** Ich beschreibe dir, was nicht geht. Stell es nach (App starten/neu starten, Fenster öffnen,
Diktat auslösen lassen – dafür sag mir, wann ich die Taste drücken soll), lies danach Log und Status erneut,
vergleiche vorher/nachher.

**5. Beheben:**
- Code im Repo: Windows `windows/Fluester.Windows`, gemeinsam `dotnet/Fluester.Core` + `dotnet/Fluester.Engine`,
  Oberfläche `rust/fluester-ui` (egui), Protokoll `rust/IPC.md`, Mac `macos/`.
- Bauen/testen: `dotnet test dotnet/Fluester.Core.Tests`, `dotnet build windows/Fluester.Windows -c Release`,
  `cd rust/fluester-ui; cargo test; cargo build --release` (fehlende Werkzeuge: per `winget` installieren, vorher fragen).
- Fix lokal ausprobieren: Flüster beenden, gebaute Dateien in einen Testordner kopieren und von dort starten
  (Installation unter `%LOCALAPPDATA%\Programs\Fluester` nur nach Rückfrage überschreiben).
- Danach auf einem neuen Branch `fix/<kurz>` committen, pushen und einen Draft-PR öffnen. Nicht mergen, kein Release.

**Regeln:** Keine Schlüssel/Tokens ausgeben. Nichts löschen ohne Rückfrage. Am Ende: Ursache in einem Satz,
was geändert wurde, wie geprüft, was noch offen ist.

---

## Mac-Variante (dieselbe Anleitung, andere Orte)

- App: `/Applications/Flüster.app` (Oberfläche: `Contents/MacOS/fluester-ui`)
- Daten: `~/Library/Application Support/Fluester/` – `settings.json`, `history.json`, Logs (`*.log`), Socket `ui.sock`
- Live-Abfrage: `printf '{"cmd":"status"}\n' | nc -U ~/Library/Application\ Support/Fluester/ui.sock`
- Bildschirmfoto: `screencapture -x /tmp/fluester-shot.png`
- Schlüssel liegen im Schlüsselbund (Dienst `app.fluester.api-keys`) – nicht auslesen.
