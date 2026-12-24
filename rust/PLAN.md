# Flüster UI in Rust – Bauplan

Ziel: Einstellungen und Willkommensfenster (Einrichtung) als **eine** Rust-App für macOS, Windows und Linux.
Ersetzt `macos/Sources/Fluester/SettingsView.swift` + `OnboardingView.swift`, `windows/Fluester.Windows/Ui/*`
und `linux/Fluester.Linux/Gui/*`. Ausgeliefert wird erst, wenn **alles** unten abgehakt ist (Entscheidung Emil,
2026-12-24). Bis dahin bleiben die alten Fenster unverändert in den Releases.

## Warum so

- Ein Fenster statt drei getrennter Oberflächen (SwiftUI, WinForms, GTK) → gleiches Aussehen, ein Code, schneller.
- egui/eframe: sofortiges Rendern (GPU), keine Layout-Neuberechnung wie bei SwiftUI-Forms oder WinForms-Tabellen.
- Die Diktier-Apps (Swift/C#) bleiben: Taste, Mikrofon, Leiste, Einfügen. Die UI-App redet nur über Dateien und
  einen lokalen Kanal mit ihnen.

## Architektur

```
rust/fluester-ui/            Binär „fluester-ui“
  src/main.rs                Start: --settings [--page …] | --onboarding
  src/theme.rs               Farben, Schrift, Abstände (Violett aus dem App-Symbol, hell/dunkel)
  src/widgets.rs             Karte, Zeile, Schalter, Auswahl, Tasten-Kappe, Statuspunkt …
  src/store.rs               settings.json lesen/schreiben (unbekannte Felder bleiben erhalten), Dateiwächter
  src/platform.rs            Pfade, Plattform-Unterschiede (Taste, Erkennung, Schlüsselspeicher)
  src/secrets.rs             API-Schlüssel: macOS Schlüsselbund, Windows DPAPI (keys.dat), Linux keys.json (600)
  src/ipc.rs                 Kanal zur laufenden Diktier-App (Status, Taste neu starten, Taste aufnehmen …)
  src/pages/*.rs             Eine Datei pro Seite
```

### Gemeinsame Daten

| | Einstellungen | Verlauf | Schlüssel |
|---|---|---|---|
| Windows | `%APPDATA%\Fluester\settings.json` | `%LOCALAPPDATA%\Fluester\history.json` | `%APPDATA%\Fluester\keys.dat` (DPAPI, Entropie `Fluester.v1`) |
| Linux | `~/.config/fluester/settings.json` | `~/.local/share/fluester/history.json` | `~/.config/fluester/keys.json` (600) |
| macOS | **neu:** `~/Library/Application Support/Fluester/settings.json` (heute UserDefaults `fluester.settings.v1` → Swift-App muss umziehen und die Datei beobachten) | `~/Library/Application Support/Fluester/history.json` | Schlüsselbund, Dienst `app.fluester.api-keys`, Konto = Anbieter-ID |

Die JSON-Schemata von Swift und C# unterscheiden sich (Tasten-Enums, Erkennung `apple`, Feldnamen wie
`microphoneUID` vs. `microphoneId`). `store.rs` arbeitet deshalb auf dem rohen JSON und kennt pro Plattform die
Feldnamen und erlaubten Werte – Felder, die die UI nicht kennt, bleiben beim Speichern unangetastet.

### Kanal zur Diktier-App

- Linux: vorhandener Unix-Socket des Dienstes (`status-json`, …) – erweitern um `capture-key`, `restart-hotkey`.
- Windows: Named Pipe `\\.\pipe\fluester` (neu in der WinForms-App).
- macOS: Unix-Socket in `~/Library/Application Support/Fluester/ui.sock` (neu in der Swift-App).
- Befehle: `status` (bereit? Taste aktiv? Rechte?), `restart-hotkey`, `capture-key` (nächste Taste → Code+Name),
  `prewarm`, `open-privacy <bereich>` (macOS), `check-update`/`install-update`.

## Parität – erst ausliefern, wenn alles abgehakt ist

### Grundgerüst
- [x] Bauplan
- [x] Fenster, Seitenleiste mit Gruppen (Diktat · Persönlich · System), hell/dunkel
- [x] Einstellungen laden/speichern, Datei beobachten (Änderungen der App erscheinen live)
- [x] Bildschirmfotos aller Seiten in der CI (Linux, Xvfb) – wie beim heutigen GTK-Selbsttest

### Seiten
- [x] Allgemein: Status-Karte + Testfeld, Taste (feste Wahl + eigene Taste aufnehmen), Doppeltipp, Command Mode,
      Fn-Hinweis (Mac), Einfügen-Methode, Leerzeichen, Tastenkürzel zum Einfügen (Linux), Mikrofon-Auswahl,
      Pegel-Test, offen halten, Bluetooth meiden (Mac), Töne, Leiste im Ruhezustand, Verlauf an/aus, Autostart,
      Benachrichtigungen (Linux)
- [x] Erkennung: Engine (Apple nur Mac · Whisper lokal · Cloud), Sprache, Whisper-Modelle (Liste, Download mit
      Fortschritt, Abbrechen, Löschen, Auswahl), GPU (Windows), Anbieter-Editor (Anbieter, Adresse, Modell +
      Vorschläge + „Modelle laden“, Schlüssel, Verbindungstest)
- [x] KI-Bereinigung: Regeln/Apple Intelligence (Mac)/Sprachmodell, Anbieter-Editor, Regel-Schalter, Ausprobieren
- [x] Stile: Kategorien (Nachrichten, E-Mail, Arbeit, Code, Sonstiges) × Stil, App-Zuordnungen
- [x] Wörterbuch: Liste, hinzufügen, „klingt wie“, löschen
- [x] Textbausteine: Liste, hinzufügen, bearbeiten, löschen
- [~] Verlauf: Statistik (Wörter, heute, WPM, gesparte Zeit), Liste, Suche, kopieren, löschen, alles löschen – „erneut einfügen“ gibt es nicht (kein Befehl in IPC.md; Kopieren deckt es ab)
- [x] Berechtigungen: Mac (Mikrofon, Bedienungshilfen, Spracherkennung, Taste aktiv), Linux (Gruppe input,
      uinput, Werkzeuge), Windows (Mikrofon-Datenschutz)
- [x] Über: Version, Links, Update suchen + installieren

### Willkommensfenster (Einrichtung)
- [x] Freigaben (Mac), Taste, Mikrofon mit Pegel, Erkennung (+ Modell laden), Ausprobieren, Fertig

### Einbindung und Auslieferung
- [ ] macOS: Einstellungen nach Datei umziehen (Migration aus UserDefaults), Datei beobachten, Socket, UI-Binärdatei
      im App-Bundle (`Contents/MacOS/fluester-ui`), signiert mit derselben Anforderung
- [ ] Windows: Pipe, `fluester-ui.exe` im Paket, Tray öffnet sie
- [ ] Linux: `fluester-ui` im Paket, `fluester app` startet sie
- [ ] CI: `cargo test`, Build auf allen drei Systemen, Bildschirmfotos, Pakete
- [ ] Alte Fenster entfernen

## Stand

- 2026-12-24: Grundgerüst (eframe/egui 0.38, Phosphor-Icons), Speicher mit Erhalt fremder Felder, Verlauf mit
  Statistik wie in den Apps, Seiten Allgemein (ohne Geräteliste/Tastenaufnahme), Wörterbuch, Textbausteine,
  Verlauf, Über. 10 Tests. Bildschirmfotos unter Xvfb geprüft.
- 2026-12-24 (2): Stile komplett; Erkennung (Engine, Sprache, GPU, Whisper-Modelle mit Download/Fortschritt/
  Abbrechen, Cloud-Anbieter) und KI-Bereinigung (Modus, Anbieter-Editor mit „Modelle laden“ und Verbindungstest,
  Regeln) – es fehlen: Modell löschen, „Ausprobieren“ (braucht Kanal zur App). Schlüsselspeicher für alle drei
  Systeme (macOS über `security` – **Risiko:** der Schlüsselbund fragt evtl. nach, weil eine andere Binärdatei
  zugreift → besser über den Kanal zur Swift-App lesen/schreiben). 16 Tests.
- Vorher geplant: Erkennung (Modelle laden mit Fortschritt, Anbieter-Editor mit HTTP), KI-Bereinigung, Stile,
  Schlüsselspeicher (Keychain/DPAPI/Datei), Mikrofonliste (cpal), Kanal zur App, Willkommensfenster.
- 2026-12-24 (3): Kanal zur App (src/ipc.rs, Protokoll IPC.md: Unix-Socket/Named Pipe, Zeitlimits, Status alle
  1,5 s im Hintergrund, `reload-settings` nach jedem Speichern). Schlüssel zuerst über die App (Mac-Rückfall
  `security`, Konto `key.<anbieter>`). Allgemein mit Live-Status, Mikrofonliste + Pegeltest, Taste aufnehmen;
  Ausprobieren (KI-Bereinigung), Modell löschen, Berechtigungen (live, 2 s), Über mit Update, Einrichtung
  `--onboarding` (7 Schritte, `--onboarding-step N` zum Testen). 22 Tests, clippy sauber. Bildschirmfotos aller
  Seiten und Schritte mit Test-Server (mac/windows/linux) geprüft.
