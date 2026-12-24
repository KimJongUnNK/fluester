<p align="center">
  <img src="docs/icon.svg" width="112" height="112" alt="">
</p>

<h1 align="center">Flüster</h1>

<p align="center">
  <b>Dictate into any app.</b> Hold a key, speak, release.<br>
  Free, works offline, for macOS, Windows and Linux.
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
  <sub><a href="https://github.com/KimJongUnNK/fluester/releases/latest">All releases</a> · <a href="CHANGELOG.md">What’s new</a> · <a href="README.md">Deutsch</a></sub>
</p>

<br>

<p align="center">
  <img src="docs/img/settings-dark.png" width="820" alt="Flüster settings: sidebar with General, Recognition, AI cleanup, Styles, Dictionary, Snippets, History, Permissions and About; the General page shows status, dictation key and switches.">
</p>

<p align="center">
  <img src="docs/img/bar.png" width="420" alt="The flow bar while recording: red dot, waveform, timer, stop and discard buttons.">
</p>

Flüster types what you say wherever your cursor is: WhatsApp, Mail, Slack, Notion, Word, the browser, the terminal. Fillers disappear, punctuation is added, and “at 3, I mean at 4” becomes “at 4”.

> The interface is in **German**. The guides give the German labels in quotes.

## How it works

1. **Hold a key.** Fn on the Mac, right Ctrl on Windows and Linux – or any key you pick.
2. **Speak.** The bar shows Flüster is listening. Double-tap for hands-free.
3. **Release.** Clean text appears. Esc cancels.

## Features

| | |
| --- | --- |
| **Everywhere** | Works in any app that accepts text. Stop and discard right on the bar. |
| **Clean text** | Removes fillers and stutters, applies self-corrections, “new line” as a command, spoken lists become lists. |
| **Command Mode** | Select text, hold the key plus a modifier and say “make this more formal” or “translate this to German”. |
| **Style per app** | Casual in chats, formal in email, verbatim in code editors. |
| **Dictionary & snippets** | Names and terms always spelled right. “My address” becomes your full address. |
| **History** | Every dictation searchable, with words per minute and time saved. |
| **Languages** | German, English, mixed and more than 100 others. |

**Recognition:** offline with whisper.cpp on every system (Windows and Linux can use the GPU), Apple SpeechAnalyzer on the Mac – or in the cloud through Groq, OpenAI or your own server.
**Cleanup:** rules (instant, offline) or a language model of your choice: Claude, GPT, Gemini, Mistral, DeepSeek, Grok, Groq, OpenRouter, local Ollama or LM Studio, and Apple Intelligence on the Mac.

## Privacy

With local recognition and local or rule-based cleanup, no audio or text leaves your computer. No account, no tracking, no telemetry. API keys live in the Keychain on the Mac, DPAPI-encrypted on Windows and in a user-only file on Linux.

## Install

**macOS** (Apple silicon, macOS 14+) and **Linux** (x64/arm64, X11 and Wayland) – in a terminal:

```bash
curl -fsSL https://raw.githubusercontent.com/KimJongUnNK/fluester/main/scripts/install.sh | bash
```

**Windows** (10/11, 64-bit) – in PowerShell:

```powershell
irm https://raw.githubusercontent.com/KimJongUnNK/fluester/main/scripts/install.ps1 | iex
```

Step-by-step guides: **[macOS](docs/macos.en.md)** · **[Windows (DE)](docs/windows.md)** · **[Linux (DE)](docs/linux.md)**

To update, open **Über Flüster › Nach Updates suchen** in the app. The new version replaces the old one in place; settings, history and models stay.

## FAQ

**Does it cost anything?**
No. With local recognition there are no running costs either. Cloud providers bill you directly (Groq has a free tier).

**Mac: “Flüster is damaged” or “can’t be opened”.**
That’s Gatekeeper blocking apps without a paid signature. The install command above avoids it; otherwise use the `xattr` command from the [macOS guide](docs/macos.en.md).

**Windows: “Windows protected your PC”.**
Click “More info”, then “Run anyway”. The install command avoids this message.

## Development

```text
macos/              Mac app (Swift) – logic in macos/Sources/FluesterCore
dotnet/             shared Windows/Linux logic (C#): text cleanup, engine, tests
windows/            Windows app (keyboard hook, WASAPI, tray, bar)
linux/              Linux service (evdev, uinput, PipeWire/PulseAudio/ALSA) and bar
rust/fluester-ui/   settings and onboarding for all three systems (Rust, egui)
scripts/            installers and packaging
docs/               per-system guides
```

The dictation app and the interface talk over a local channel described in [rust/IPC.md](rust/IPC.md).

```bash
dotnet test dotnet/Fluester.Core.Tests          # Windows/Linux logic
(cd rust/fluester-ui && cargo test)             # interface
(cd macos && swift test)                         # Mac logic (on a Mac)
(cd macos && ./scripts/build-app.sh)             # build Flüster.app
```

## License

[MIT](LICENSE). Flüster is an independent project and not affiliated with Wispr. Speech recognition uses [whisper.cpp](https://github.com/ggml-org/whisper.cpp) and [Whisper.net](https://github.com/sandrohanea/whisper.net) (both MIT), the interface [egui](https://github.com/emilk/egui) (MIT/Apache-2.0) and the [Inter](https://rsms.me/inter/) typeface (OFL).
