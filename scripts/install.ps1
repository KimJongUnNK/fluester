# Fluester fuer Windows installieren oder aktualisieren - aus dem neuesten GitHub-Release.
#
#   irm https://raw.githubusercontent.com/KimJongUnNK/fluester/main/scripts/install.ps1 | iex
#
# Entfernen:
#   & ([scriptblock]::Create((irm https://raw.githubusercontent.com/KimJongUnNK/fluester/main/scripts/install.ps1))) -Uninstall
#
# Keine Administratorrechte noetig: Installation nach %LOCALAPPDATA%\Programs\Fluester.
# (Datei bewusst ohne Umlaute - Windows PowerShell 5.1 liest Skripte sonst falsch.)
param([switch]$Uninstall)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'   # Invoke-WebRequest ist sonst sehr langsam
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

$Repo = if ($env:FLUESTER_REPO) { $env:FLUESTER_REPO } else { 'KimJongUnNK/fluester' }
$Name = "Fl$([char]0x00FC)ster"           # Flüster
$Dest = Join-Path $env:LOCALAPPDATA 'Programs\Fluester'
$Exe = Join-Path $Dest 'Fluester.exe'
$Shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) "$Name.lnk"
$UninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Fluester'
$RunKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'

function Step($t) { Write-Host "> $t" -ForegroundColor White }
function Ok($t) { Write-Host "OK  $t" -ForegroundColor Green }
function Fail($t) { Write-Host "X   $t" -ForegroundColor Red; throw $t }

function Quoted($t) { "'" + ($t -replace "'", "''") + "'" }   # Pfad als Text in einem Skript (C:\Users\O'Neil)

function Stop-Fluester {
    Get-Process -Name 'Fluester', 'fluester-ui' -ErrorAction SilentlyContinue | ForEach-Object {
        try { $_.CloseMainWindow() | Out-Null; if (-not $_.WaitForExit(1500)) { $_.Kill() } } catch { }
    }
    Start-Sleep -Milliseconds 400
}

if ($Uninstall) {
    Step "Entferne $Name ..."
    Stop-Fluester
    Remove-ItemProperty -Path $RunKey -Name 'Fluester' -ErrorAction SilentlyContinue
    Remove-Item $Shortcut -ErrorAction SilentlyContinue
    Remove-Item $UninstallKey -Recurse -ErrorAction SilentlyContinue
    if (Test-Path $Dest) { Remove-Item $Dest -Recurse -Force }
    Ok "$Name entfernt."
    Write-Host "Einstellungen: $env:APPDATA\Fluester  -  Verlauf und Modelle: $env:LOCALAPPDATA\Fluester" -ForegroundColor DarkGray
    Write-Host "Ganz weg damit: Remove-Item -Recurse `"$env:APPDATA\Fluester`", `"$env:LOCALAPPDATA\Fluester`"" -ForegroundColor DarkGray
    return
}

if (-not [Environment]::Is64BitOperatingSystem) { Fail "$Name braucht ein 64-Bit-Windows." }
$build = [Environment]::OSVersion.Version.Build
if ($build -lt 17763) { Fail "$Name braucht Windows 10 (Version 1809) oder neuer." }

$tmp = Join-Path ([IO.Path]::GetTempPath()) ("fluester-" + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmp | Out-Null
try {
    $zip = Join-Path $tmp 'Fluester.zip'
    if ($env:FLUESTER_ZIP) {
        Copy-Item $env:FLUESTER_ZIP $zip
    } else {
        Step 'Lade die neueste Version (ca. 70 MB) ...'
        $url = "https://github.com/$Repo/releases/latest/download/Fluester-Windows-x64.zip"
        try { Invoke-WebRequest -Uri $url -OutFile $zip -UseBasicParsing }
        catch { Fail "Download fehlgeschlagen. Internet pruefen oder manuell laden: https://github.com/$Repo/releases/latest" }
    }

    Step 'Entpacke ...'
    $out = Join-Path $tmp 'out'
    # .NET-ZipFile direkt (Expand-Archive scheitert je nach Modulversion), sonst tar.exe von Windows
    try {
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        if (Test-Path $out) { Remove-Item $out -Recurse -Force }
        [System.IO.Compression.ZipFile]::ExtractToDirectory($zip, $out)
    } catch {
        if (Test-Path $out) { Remove-Item $out -Recurse -Force }
        New-Item -ItemType Directory -Path $out -Force | Out-Null
        & "$env:SystemRoot\System32\tar.exe" -xf $zip -C $out
        if ($LASTEXITCODE -ne 0) { Fail 'Entpacken fehlgeschlagen. Bitte spaeter erneut versuchen.' }
    }
    if (-not (Test-Path (Join-Path $out 'Fluester.exe'))) { Fail 'Im Archiv fehlt Fluester.exe. Bitte spaeter erneut versuchen.' }

    $update = Test-Path $Exe
    Stop-Fluester

    Step "Installiere nach $Dest ..."
    # Alte Version erst umbenennen und nur bei Erfolg loeschen - sonst ist sie bei gesperrtem Ordner oder voller Platte weg
    $old = "$Dest.alt"
    if (Test-Path $Dest) {
        if (Test-Path $old) { Remove-Item $old -Recurse -Force }
        for ($i = 0; $i -lt 10; $i++) {
            try { Rename-Item -LiteralPath $Dest -NewName (Split-Path $old -Leaf); break }
            catch {
                if ($i -lt 9) { Start-Sleep -Milliseconds 500; continue }
                if ($update -and $env:FLUESTER_NO_START -ne '1') { Start-Process -FilePath $Exe }
                Fail "$Dest ist gesperrt. Bitte Fenster und Konsolen schliessen, die diesen Ordner offen haben, und erneut versuchen."
            }
        }
    }
    try {
        New-Item -ItemType Directory -Path $Dest -Force | Out-Null
        Copy-Item -Path (Join-Path $out '*') -Destination $Dest -Recurse -Force
    } catch {
        $err = $_
        if (Test-Path $old) {
            if (Test-Path $Dest) { Remove-Item $Dest -Recurse -Force }
            Rename-Item -LiteralPath $old -NewName (Split-Path $Dest -Leaf)
            if ($update -and $env:FLUESTER_NO_START -ne '1') { Start-Process -FilePath $Exe }
        }
        Fail "Kopieren fehlgeschlagen: $err"
    }
    if (Test-Path $old) { Remove-Item $old -Recurse -Force -ErrorAction SilentlyContinue }
    # Herkunft "Internet" entfernen, damit SmartScreen nicht bei jedem Start fragt
    Get-ChildItem $Dest -Recurse -File | Unblock-File

    # Autostart zeigt noch auf eine andere Kopie (frueher von Hand entpackt): auf diese umstellen, sonst startet weiter die alte
    $run = (Get-ItemProperty -Path $RunKey -Name 'Fluester' -ErrorAction SilentlyContinue).Fluester
    if ($run -and $run -notlike "*$Exe*") { Set-ItemProperty -Path $RunKey -Name 'Fluester' -Value "`"$Exe`" --background" }

    # Startmenue
    $wsh = New-Object -ComObject WScript.Shell
    $lnk = $wsh.CreateShortcut($Shortcut)
    $lnk.TargetPath = $Exe
    $lnk.WorkingDirectory = $Dest
    $lnk.Description = 'Diktieren in jeder App'
    $lnk.Save()

    # Deinstallation unter Einstellungen > Apps
    $uninstallScript = Join-Path $Dest 'uninstall.ps1'
    $text = @"
`$ErrorActionPreference = 'SilentlyContinue'
Get-Process -Name 'Fluester', 'fluester-ui' | Stop-Process -Force
Remove-ItemProperty -Path '$RunKey' -Name 'Fluester'
Remove-Item $(Quoted $Shortcut)
Remove-Item '$UninstallKey' -Recurse
Start-Sleep -Milliseconds 500
Remove-Item $(Quoted $Dest) -Recurse -Force
"@
    # Immer mit BOM (PowerShell 7 schreibt bei UTF8 keins) - Windows PowerShell 5.1 liest sonst Umlaute in den Pfaden falsch
    [IO.File]::WriteAllText($uninstallScript, $text, (New-Object Text.UTF8Encoding $true))
    $version = (Get-Item $Exe).VersionInfo.ProductVersion
    New-Item -Path $UninstallKey -Force | Out-Null
    Set-ItemProperty -Path $UninstallKey -Name 'DisplayName' -Value $Name
    Set-ItemProperty -Path $UninstallKey -Name 'DisplayVersion' -Value $version
    Set-ItemProperty -Path $UninstallKey -Name 'Publisher' -Value $Name
    Set-ItemProperty -Path $UninstallKey -Name 'DisplayIcon' -Value $Exe
    Set-ItemProperty -Path $UninstallKey -Name 'InstallLocation' -Value $Dest
    Set-ItemProperty -Path $UninstallKey -Name 'UninstallString' -Value "powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$uninstallScript`""
    Set-ItemProperty -Path $UninstallKey -Name 'NoModify' -Value 1 -Type DWord
    Set-ItemProperty -Path $UninstallKey -Name 'NoRepair' -Value 1 -Type DWord
    Set-ItemProperty -Path $UninstallKey -Name 'URLInfoAbout' -Value "https://github.com/$Repo"

    if ($env:FLUESTER_NO_START -ne '1') { Start-Process -FilePath $Exe }

    Write-Host ''
    if ($update) { Ok "$Name $version ist aktualisiert." } else { Ok "$Name $version ist installiert." }
    Write-Host ''
    Write-Host "  $Name sitzt unten rechts im Infobereich der Taskleiste (ggf. unter dem Pfeil ^)."
    Write-Host '  Beim ersten Start fuehrt die Einrichtung durch Mikrofon, Taste und Modell.'
    Write-Host '  Danach: in ein Textfeld klicken, STRG RECHTS halten, sprechen, loslassen.'
    Write-Host ''
    Write-Host "Anleitung und Hilfe: https://github.com/$Repo/blob/main/docs/windows.md" -ForegroundColor DarkGray
}
finally {
    Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
}
