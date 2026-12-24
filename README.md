<p align="center">
  <img src="docs/icon.svg" width="112" height="112" alt="">
</p>

<h1 align="center">Flüster</h1>

<p align="center">
  <b>Diktieren in jeder App.</b> Taste halten, sprechen, loslassen.<br>
  Kostenlos, offline möglich, für macOS, Windows und Linux.
</p>

<p align="center">
  <a href="https://github.com/KimJongUnNK/fluester/releases/latest/download/Fluester-macOS.zip"><b>macOS</b></a>
  &nbsp;&nbsp;·&nbsp;&nbsp;
  <a href="https://github.com/KimJongUnNK/fluester/releases/latest/download/Fluester-Windows-x64.zip"><b>Windows</b></a>
  &nbsp;&nbsp;·&nbsp;&nbsp;
  <a href="https://github.com/KimJongUnNK/fluester/releases/latest/download/Fluester-Linux-x64.tar.gz"><b>Linux x64</b></a>
  &nbsp;&nbsp;·&nbsp;&nbsp;
  <a href="https://github.com/KimJongUnNK/fluester/releases/latest/download/Fluester-Linux-arm64.tar.gz"><b>Linux arm64</b></a>
  <br>
  <sub><a href="https://github.com/KimJongUnNK/fluester/releases/latest">Alle Versionen</a> · <a href="CHANGELOG.md">Was ist neu</a> · <a href="README.en.md">English</a></sub>
</p>

<br>

<p align="center">
  <img src="docs/img/settings-dark.png" width="820" alt="Die Einstellungen von Flüster: Seitenleiste mit Allgemein, Erkennung, KI-Bereinigung, Stile, Wörterbuch, Textbausteine, Verlauf, Berechtigungen und Über; rechts die Seite Allgemein mit Status, Diktat-Taste und Schaltern.">
</p>

<p align="center">
  <img src="docs/img/bar.png" width="420" alt="Die Flow-Leiste während der Aufnahme: roter Punkt, Wellenform, Zeit, Stopp- und Verwerfen-Knopf.">
</p>

Flüster schreibt, was du sagst, dorthin, wo dein Cursor steht: WhatsApp, Mail, Slack, Notion, Word, Browser, Terminal. Füllwörter fliegen raus, Satzzeichen sitzen, und „um 3, ich meine um 4“ wird zu „um 4“.

## So geht’s

1. **Taste halten.** Am Mac Fn, unter Windows und Linux Strg rechts – oder jede andere Taste, die du festlegst.
2. **Sprechen.** Die Leiste zeigt, dass Flüster zuhört. Zweimal kurz tippen heißt freihändig.
3. **Loslassen.** Der Text steht da, sauber formuliert. Esc bricht ab.

## Funktionen

| | |
| --- | --- |
| **Überall** | Funktioniert in jeder App, die Text annimmt. Stopp und Verwerfen direkt auf der Leiste. |
| **Saubere Texte** | Füllwörter und Stotterer raus, Selbstkorrekturen übernehmen, „neue Zeile“ als Befehl, Aufzählungen als Liste. |
| **Command Mode** | Text markieren, Taste + Zusatztaste halten und „mach das förmlicher“ oder „übersetz das ins Englische“ sagen. |
| **Stil je App** | Locker im Chat, förmlich in der Mail, wörtlich im Code-Editor. |
| **Wörterbuch & Textbausteine** | Namen und Fachbegriffe immer richtig. „Meine Adresse“ wird zur ganzen Adresse. |
| **Verlauf** | Alle Diktate durchsuchbar, mit Wörtern pro Minute und gesparter Zeit. |
| **Sprachen** | Deutsch, Englisch, gemischt und über 100 weitere. |

**Erkennung:** offline mit whisper.cpp auf allen Systemen (Windows und Linux auch über die Grafikkarte), am Mac zusätzlich Apple SpeechAnalyzer – oder in der Cloud über Groq, OpenAI oder einen eigenen Server.
**Bereinigung:** Regeln (sofort, offline) oder ein Sprachmodell nach Wahl: Claude, GPT, Gemini, Mistral, DeepSeek, Grok, Groq, OpenRouter, lokal mit Ollama oder LM Studio, am Mac auch Apple Intelligence.

<p align="center">
  <img src="docs/img/onboarding.png" width="560" alt="Die Einrichtung von Flüster: Willkommen, Taste halten, sauberer Text, deine Daten.">
</p>

## Datenschutz

Mit lokaler Erkennung und lokaler oder regelbasierter Bereinigung verlassen weder Ton noch Text deinen Rechner. Kein Konto, kein Tracking, keine Telemetrie. API-Schlüssel liegen am Mac im Schlüsselbund, unter Windows mit DPAPI verschlüsselt und unter Linux in einer Datei, die nur du lesen kannst.

## Installieren

**macOS** (Apple-Chip, macOS 14+) und **Linux** (x64/arm64, X11 und Wayland) – im Terminal:

```bash
curl -fsSL https://raw.githubusercontent.com/KimJongUnNK/fluester/main/scripts/install.sh | bash
```

**Windows** (10/11, 64 Bit) – in PowerShell:

```powershell
irm https://raw.githubusercontent.com/KimJongUnNK/fluester/main/scripts/install.ps1 | iex
```

Schritt für Schritt, mit Rechten und Hilfe bei Problemen: **[macOS](docs/macos.md)** · **[Windows](docs/windows.md)** · **[Linux](docs/linux.md)**

Aktualisieren geht in Flüster unter **Über Flüster › Nach Updates suchen**. Die neue Version ersetzt die alte an Ort und Stelle; Einstellungen, Verlauf und Modelle bleiben.

## Häufige Fragen

**Kostet Flüster etwas?**
Nein. Mit lokaler Erkennung fallen auch keine laufenden Kosten an. Cloud-Anbieter rechnen direkt mit dir ab (Groq hat ein Gratis-Kontingent).

**Mac: „Flüster ist beschädigt“ oder „kann nicht geöffnet werden“.**
Das ist die Gatekeeper-Sperre für nicht bezahlt signierte Apps. Mit dem Installationsbefehl oben tritt sie nicht auf; sonst hilft der `xattr`-Befehl aus der [macOS-Anleitung](docs/macos.md).

**Windows: „Der Computer wurde durch Windows geschützt“.**
Auf „Weitere Informationen“ und „Trotzdem ausführen“ klicken. Mit dem Installationsbefehl erscheint die Meldung nicht.

**Welche Taste kann ich nehmen?**
Jede Taste, die kein Zeichen tippt: F13, Pause, eine Makrotaste – festlegen unter **Allgemein › Eigene Taste**.

## Entwickeln

```text
macos/              Mac-App (Swift) – Logik in macos/Sources/FluesterCore
dotnet/             gemeinsame Logik für Windows und Linux (C#): Textbereinigung, Engine, Tests
windows/            Windows-App (Tastatur-Hook, WASAPI, Infobereich, Leiste)
linux/              Linux-Dienst (evdev, uinput, PipeWire/PulseAudio/ALSA) und Leiste
rust/fluester-ui/   Einstellungen und Einrichtung für alle drei Systeme (Rust, egui)
scripts/            Installer und Paket-Skripte
docs/               Anleitungen je System
```

Die Diktier-App und die Oberfläche sprechen über einen lokalen Kanal miteinander, beschrieben in [rust/IPC.md](rust/IPC.md).

```bash
dotnet test dotnet/Fluester.Core.Tests          # Windows/Linux-Logik
(cd rust/fluester-ui && cargo test)             # Oberfläche
(cd macos && swift test)                         # Mac-Logik (auf einem Mac)
(cd macos && ./scripts/build-app.sh)             # Flüster.app bauen
```

Jede Änderung wird auf echten macOS-, Windows- und Linux-Rechnern auf GitHub gebaut und geprüft, inklusive echter Spracherkennung und Installer. Eine neue Version entsteht über **Actions › Release › Run workflow**, nachdem `CHANGELOG.md` ergänzt ist.

## Lizenz

[MIT](LICENSE). Flüster ist ein eigenständiges Projekt und nicht mit Wispr verbunden. Die Spracherkennung nutzt [whisper.cpp](https://github.com/ggml-org/whisper.cpp) und [Whisper.net](https://github.com/sandrohanea/whisper.net) (beide MIT), die Oberfläche [egui](https://github.com/emilk/egui) (MIT/Apache-2.0) und die Schrift [Inter](https://rsms.me/inter/) (OFL).
