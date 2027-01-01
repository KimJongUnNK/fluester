# Kanal zwischen Oberfläche (fluester-ui) und Diktier-App

Die Diktier-App (Swift auf macOS, .NET auf Windows/Linux) ist der **Server**, `fluester-ui` der **Client**.
Die Oberfläche funktioniert auch ohne laufende App (Einstellungen werden direkt in settings.json geschrieben);
was nur die App kann (Mikrofone, Taste aufnehmen, Rechte, Updates, „Ausprobieren“), zeigt dann „Flüster läuft nicht“.

## Transport

| System  | Adresse |
|---------|---------|
| macOS   | Unix-Socket `~/Library/Application Support/Fluester/ui.sock` (mit `FLUESTER_HOME`: `$FLUESTER_HOME/ui.sock`), Rechte 600 |
| Linux   | bestehender Socket `$XDG_RUNTIME_DIR/fluester.sock` (sonst `$TMPDIR/fluester.sock`) |
| Windows | Named Pipe `\\.\pipe\fluester-ui-<USERNAME>` (nur aktueller Nutzer, `PipeOptions.CurrentUserOnly`) |

Eine Verbindung = eine Anfrage. Client schreibt **eine Zeile JSON + `\n`**, Server antwortet **eine Zeile JSON + `\n`**
und schließt. Zeitlimit Client: 5 s (Ausnahmen: `capture-key` 15 s, `try-cleanup` 60 s, `install-update` 60 min, `check-update` 15 s).
Linux: Zeilen, die mit `{` beginnen, gehen an den JSON-Handler; alte Textbefehle (`toggle`, `status-json` …) bleiben.
Der Server muss Anfragen bis 64 KB lesen (bis `\n`), nicht nur 256 Byte.

## Format

Anfrage: `{"cmd":"<name>", ...argumente}`
Antwort Erfolg: `{"ok":true, ...}` · Fehler: `{"ok":false,"error":"<deutscher Text für den Nutzer>"}`
Unbekannter Befehl: `{"ok":false,"error":"unbekannter Befehl"}` (Client zeigt dann „Bitte Flüster aktualisieren“).
Felder camelCase. Unbekannte Felder ignorieren.

## Befehle

| cmd | Argumente | Antwort (zusätzlich zu ok) |
|-----|-----------|----------------------------|
| `hello` | `{"client":"fluester-ui","version":"x.y.z"}` | `{"app":"x.y.z","os":"mac|windows|linux","protocol":1}` |
| `status` | – | `{"state":"idle|recording|processing","hotkeyLabel":"Strg rechts","microphone":"Name (oder leer)","problems":["…"],"engine":"…"}` – optional `"page":"history"`: diese Seite zeigen (Tray-Menü bei offenem Fenster), steht nur in einer Antwort |
| `reload-settings` | – | `{}` – App liest settings.json sofort neu (zusätzlich beobachtet sie die Datei selbst) |
| `mics` | – | `{"mics":[{"id":"…","name":"…","isDefault":true,"bluetooth":false}]}` – `id` = genau der Wert, der in `microphoneUID` (mac) / `microphoneId` (C#) gespeichert wird; Systemstandard hat id `""` und wird nicht mitgeliefert |
| `mic-test` | `{"id":"…","seconds":3}` | `{"peak":0.0-1.0,"rms":0.0-1.0}` – nimmt kurz auf und misst; blockiert höchstens seconds+2 s |
| `capture-key` | `{"timeoutMs":10000}` | `{"code":123,"name":"F13","hotkey":"custom"}` (`hotkey` = feste Wahl wie `rightCtrl`/`fn` oder `custom`; Oberfläche speichert bei fester Wahl nur `hotkey`, sonst zusätzlich `customHotkeyCode`/`customHotkeyName`) oder `{"ok":false,"error":"Keine Taste gedrückt"}` – App fängt die nächste Taste mit ihrem eigenen Hook (gleiche Codes wie `customHotkeyCode`), speichert **nicht** selbst |
| `try-cleanup` | `{"text":"äh also ich mein morgen um drei"}` | `{"text":"Morgen um drei.","usedAi":true}` – läuft durch die echte Bereinigung mit aktuellen Einstellungen |
| `permissions` | – | `{"items":[{"id":"microphone|accessibility|inputMonitoring|keyboard|typing","name":"Mikrofon","ok":true,"help":"…","canOpen":true}]}` – je System die relevanten |
| `open-permission` | `{"id":"accessibility"}` | `{}` – öffnet die passende Systemeinstellung bzw. fragt das Recht an |
| `secret-get` | `{"provider":"groq"}` | `{"key":"…"}` (leer, wenn keiner) |
| `secret-set` | `{"provider":"groq","key":"…"}` | `{}` – leerer key = löschen |
| `unload-model` | – | `{}` – lokales Whisper-Modell entladen (vor Löschen/Wechsel) |
| `check-update` | – | `{"current":"1.5.0","latest":"1.6.0","available":true,"notes":"…"}` |
| `install-update` | – | `{}` und die App aktualisiert sich (beendet sich ggf.) |
| `onboarding-done` | – | `{}` – setzt `onboardingDone=true` und startet normalen Betrieb (Hotkey etc.) |

## Starten der Oberfläche

Die App startet `fluester-ui` als eigenen Prozess:

- Einstellungen: `fluester-ui [--page general|recognition|cleanup|styles|dictionary|snippets|history|permissions|about]`
- Einrichtung: `fluester-ui --onboarding`

Ablage: macOS `Flüster.app/Contents/MacOS/fluester-ui`, Windows neben `Fluester.exe`, Linux neben dem Programm `fluester`.
Die App merkt sich den Kindprozess: läuft er noch, wird **kein zweiter** gestartet (macOS: stattdessen
`NSRunningApplication(processIdentifier:).activate()`; Windows: `SetForegroundWindow` auf das Hauptfenster des Prozesses;
Linux: nichts oder erneut starten erlaubt). Fehlt die Datei, öffnet die App ihr altes Fenster (Notfall-Rückfall).
Die Umgebung wird vererbt (`FLUESTER_HOME` usw.).

## Einstellungen

- Alle drei Apps lesen/schreiben `settings.json` (mac: `~/Library/Application Support/Fluester/settings.json`,
  einmalige Übernahme aus UserDefaults `fluester.settings.v1`, gleiches JSON wie bisher).
- Die App **beobachtet** settings.json (Änderungszeit, alle 500 ms oder FileSystemWatcher/DispatchSource) und übernimmt
  Änderungen sofort (Taste neu registrieren, Mikrofon wechseln …). Unbekannte Felder beim eigenen Speichern **nicht**
  verlieren ist wünschenswert, aber Pflicht ist nur: die Oberfläche schreibt nur Felder, die die App kennt.

## Zusatzfelder (von den Apps geliefert, optional)

`mics.defaultName`, `status.hotkeyActive`, `status.defaultMicrophone`, `try-cleanup.warning`, `install-update.version`,
`permissions.items[].actionTitle` (Knopfbeschriftung). Testumgebung: `FLUESTER_UI_SOCKET=<pfad>` verbindet die Oberfläche
mit einem beliebigen Unix-Socket.
