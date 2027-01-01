# Changelog

Alle wichtigen Änderungen an Flüster. Versionen folgen [Semantic Versioning](https://semver.org/lang/de/).

## [1.6.2] – 2027-01-01

Zweite große Fehlersuche für Windows. Für macOS gibt es auch diese Version nicht – dort bitte bei der installierten bleiben, bis die nächste erscheint.

- **Kein Diktat geht mehr verloren (Windows):** Ein zweites Diktat, während das erste noch geschrieben wird, kommt jetzt an statt zu verschwinden. Sperrt man den PC beim Sprechen oder geht er in den Ruhezustand, endet die Aufnahme sauber und der Text liegt in der Zwischenablage.
- **Hängende Diktat-Taste (Windows):** Ging das Loslassen verloren (Win+L, Admin-Fenster, UAC-Abfrage), lief die Aufnahme weiter und der nächste Tastendruck tat nichts. Flüster merkt das jetzt selbst.
- **Zwischenablage (Windows):** Diktate landen nicht mehr im Zwischenablage-Verlauf, und Kennzeichen von Passwortmanagern bleiben beim Zurücklegen erhalten. Zeilenumbrüche kommen auch in einfachen Textfeldern an.
- **Text:** Weniger verschluckte Wörter: doppelte Wörter, die gewollt sind („die, die“), Selbstkorrekturen und „streich das“ greifen vorsichtiger. Links, „3 Komma 5“ und Abkürzungen bleiben heil. Nach einem entfernten „Ähm“ beginnt der Satz groß, ein einzelnes „Ähm“ fügt nichts mehr ein.
- **Textbausteine** funktionieren jetzt auch mitten im Satz und werden von der KI nicht mehr umgeschrieben.
- **Leise Mikrofone:** Leises Sprechen wird nicht mehr als Stille verworfen.
- **Einstellungen, Schlüssel, Verlauf:** Ist eine Datei beim Start gesperrt (Virenscanner, Cloud-Abgleich), überschreibt Flüster sie nicht mehr mit Standardwerten. Ein eingefügter API-Schlüssel wird auch gespeichert, wenn man direkt die Seite wechselt. Leere Felder beim Anbieter nehmen den Standard statt einer Fehlermeldung.
- **Modelle laden:** Schließt man das Fenster während des Ladens, fragt Flüster nach. Stehende Downloads enden mit einer klaren Meldung. „Laden“ bleibt auch bei langen Fehlermeldungen sichtbar.
- **Oberfläche:** Öffnet vollständig auf dem Bildschirm, mit eigenem Symbol. Nichts überlappt mehr bei schmalem Fenster. Startet sie nicht, öffnet sich das einfache Fenster. Verbindungen nutzen die Zertifikate von Windows (Firmennetz, Virenscanner).
- **Update (Windows):** Ersetzt nur noch Flüsters eigene Dateien. Wer die ZIP in einen Ordner mit anderen Dateien entpackt hatte, verlor diese beim Update. Ist eine Datei gesperrt, bleibt die alte Version vollständig erhalten, und Flüster sagt Bescheid.
- **Start mit Windows:** Ein verschwundener Autostart-Eintrag wird wiederhergestellt. Im Protokoll steht jetzt, warum Flüster beendet wurde.

## [1.6.1] – 2026-12-25

Fehlerbehebungen für Windows. Für macOS gibt es diese Version nicht – dort bitte bei der installierten bleiben, bis die nächste erscheint.

- **Kein Terminal mehr (Windows):** Neben den Einstellungen und der Einrichtung öffnete sich ein Konsolenfenster; schloss man es, war auch die Oberfläche weg.
- **Kein falsches „Mikrofon gesperrt“ mehr (Windows):** Die Seite „Berechtigungen“ meldete das Mikrofon als gesperrt, obwohl es in Windows erlaubt war – sie las einen veralteten Eintrag. Jetzt fragt Flüster Windows direkt.
- **Stille richtig benannt:** Kommt beim Diktat oder Mikrofontest gar kein Ton an, steht dort „Nichts gehört“ mit einem Tipp statt einer irreführenden Meldung.
- **Erstes Diktat schneller:** Mit Grafikkarte dauerte das erste Diktat nach dem Start mehrere Sekunden länger als alle weiteren. Flüster bereitet die Karte jetzt schon beim Start vor.
- **Ehrlicher Status:** „Bereit“ und „Fertig!“ erscheinen erst, wenn Modell oder Schlüssel und Mikrofon wirklich da sind. Sonst steht dort, was noch fehlt.
- **Verlauf:** In den Einstellungen gelöschte Diktate kamen beim nächsten Diktat zurück. War die Datei beim Start kurz gesperrt, konnte der ganze Verlauf verloren gehen.
- **Einstellungen und Schlüssel:** Oberfläche und App überschreiben sich nicht mehr gegenseitig. Ein neuer API-Schlüssel ging verloren, wenn man danach auf der anderen Seite „Verbindung testen“ klickte oder das Fenster gleich schloss.
- **Einfügen (Windows):** Wechselt man während der Erkennung das Fenster, landet der Text in der Zwischenablage statt im falschen Programm. Der vorherige Inhalt der Zwischenablage bleibt besser erhalten.
- **Taste und Leiste (Windows):** Hängende Tasten nach dem Aufnehmen einer eigenen Taste, AltGr als linke Strg-Taste und eine stehen gebliebene Leiste behoben.
- **Text:** „Vergiss das nicht“ löscht keinen Satz mehr – „streich das“ gilt nur noch als eigener Einwurf zwischen Satzzeichen. Zahlen („eins eins null“, „5 Stühle, ich meine 6“), Datum, Uhrzeit, „iPhone“, „.NET“ und Links bleiben heil.
- **KI-Bereinigung:** Abgeschnittene Antworten und Webseiten statt Antworten (falsche Adresse, WLAN-Anmeldung) werden nicht mehr eingefügt.
- **Modelle laden:** „Abbrechen“ wirkt sofort, hängende Verbindungen enden nach einer Minute, langsame werden nicht mehr nach einer Stunde gekappt.
- **Update und Installation (Windows):** Scheitert das Ersetzen, kommt die alte Version zuverlässiger zurück.

## [1.6.0] – 2026-12-24

Neue Einstellungen und neue Einrichtung – auf allen Systemen dieselbe, schnelle Oberfläche.

- **Einstellungen in Rust neu gebaut (Mac, Windows, Linux):** Ein eigenes, schlankes Programm (`fluester-ui`) ersetzt SwiftUI-, WinForms- und GTK-Fenster. Öffnet sofort, ruckelt nicht, sieht überall gleich aus. Seiten: Allgemein, Erkennung, KI-Bereinigung, Stile, Wörterbuch, Textbausteine, Verlauf, Berechtigungen, Über.
- **Live mit der App verbunden:** Status („Bereit“, „Hört zu“, Probleme), Mikrofonliste mit Pegeltest, eigene Taste aufnehmen, „Ausprobieren“ der KI-Bereinigung, Berechtigungen mit „Öffnen“, Update suchen und installieren. Änderungen wirken sofort, ohne Neustart.
- **Neue Einrichtung:** Sieben kurze Schritte – Berechtigungen, Mikrofon, Taste, Erkennung (Modell laden oder Anbieter + Schlüssel), Ausprobieren.
- **KI-Anbieter:** „Modelle laden“ holt die Liste direkt vom Anbieter, „Verbindung testen“ prüft Schlüssel und Modell. Whisper-Modelle mit Fortschritt laden, abbrechen und löschen.
- **Mac:** Einstellungen liegen jetzt in `settings.json` (werden beim ersten Start automatisch übernommen).
- **Windows-Optik:** Segoe-UI-Schrift, Titelleiste in Fensterfarbe, runde Ecken, Windows-11-Grautöne, Akzentstrich an der gewählten Seite. Tray-Menü im Windows-11-Stil (hell und dunkel, runde Ecken, Statuszeile als Überschrift).
- **Neue Aufnahme-Leiste (alle Systeme):** Echte Sprachausschläge statt wandernder Punkte – die Wellenform passt sich dem Mikrofon an, leise Mikrofone füllen die Leiste, Stille bleibt eine ruhige Linie. Breitere, weich animierte Balken von der Mitte aus, Zeit immer sichtbar (freihändig mit Schloss), dezente Stopp-/✕-Knöpfe, Glas-Pille mit feinem Rand.
- **Design:** Inter-Schrift (Windows: Segoe UI), einfarbige Symbole, klare Überschriften, Hinweise als ruhige Kästen, Hell- und Dunkelmodus abgestimmt.
- **Rückfall:** Fehlt die neue Oberfläche, öffnet sich das bisherige Fenster.

## [1.5.0] – 2026-12-23

Schneller beim Tastendruck, aufgeräumtere Oberfläche.

- **Taste reagiert sofort (Mac):** Die Tastenerkennung läuft jetzt auf einem eigenen Thread statt auf dem der Oberfläche. War die App kurz beschäftigt (Fenster zeichnen, Text einfügen), kam der Tastendruck verspätet an – bei längerer Blockade schaltete macOS die Erkennung sogar kurz ab, und Drücken oder Loslassen ging verloren. Halten und Doppeltipp werden mit dem echten Zeitpunkt des Tastendrucks ausgewertet.
- **Aufnahmestart ohne Hänger (Mac):** Fenstertitel und Markierung der Ziel-App fragt Flüster jetzt im Hintergrund ab und wartet höchstens eine halbe Sekunde. Bei Chrome, Slack und anderen Electron-Apps hielt das vorher den Start auf.
- **Leiste und Ton sofort (Windows, Linux):** Leiste und Start-Ton kommen jetzt beim Tastendruck, das Mikrofon öffnet parallel. Vorher erschienen sie erst, wenn das Mikrofon offen war. Halten und Doppeltipp werden mit dem Zeitpunkt aus der Tastenerkennung ausgewertet.
- **Neue Leiste (alle Systeme):** Dunkles Glas mit feinem Rand, roter Aufnahme-Punkt mit Puls-Ring, ruhigere Wellenform (laut = heller), Zeit immer sichtbar, Stopp-Knopf rot hervorgehoben, beim Schreiben hüpfende Punkte.
- **Einstellungen (Mac):** Seitenleiste in Gruppen (Diktat, Persönlich, System). Oben in „Allgemein“ eine Status-Karte: bereit oder nicht, welche Taste, mit Testfeld zum Ausprobieren und „Beheben“-Knopf, wenn eine Freigabe fehlt.
- **Einstellungen (Windows):** Status-Karte mit Taste und Testfeld oben in „Allgemein“, Karten mit feinem Rahmen.

## [1.4.2] – 2026-12-09

- **Mac – AirPods-Mikrofon ohne Wartezeit:** AirPods & Co. brauchen beim Öffnen des Mikrofons 1–2 Sekunden zum Umschalten (Lautstärke-Anzeige oben, Musik kurz dumpf) – so lange kam nichts an. Das Mikrofon bleibt jetzt nach einem Diktat 2 Minuten offen (einstellbar: Aus, 30 s, 2 min, 10 min, immer). Das nächste Diktat startet sofort, mit 0,3 s Vorlauf, damit die erste Silbe nicht fehlt.
- **Mac – „Mikro startet …“:** Muss das Mikrofon erst aufwachen, zeigt die Leiste das an. Der Start-Ton kommt erst, wenn wirklich Ton ankommt – er heißt: jetzt sprechen.
- **Mac – Taste reagierte verzögert oder gar nicht:** Das Öffnen des Mikrofons lief auf dem Haupt-Thread und hielt die Tastenerkennung an, solange das Gerät aufwachte. Loslassen und Doppeltipp kamen zu spät an. Das Mikrofon öffnet jetzt im Hintergrund.
- **Einmal kurz tippen:** Statt stumm nichts zu tun, zeigt die Leiste kurz, wie es geht („halten zum Sprechen · 2× tippen = freihändig“).
- Wer lieber das eingebaute Mikrofon will, wenn AirPods verbunden sind: Allgemein › Mikrofon.

## [1.4.1] – 2026-11-28

- **Mac – nach jedem Update erneut Bedienungshilfen erlauben:** Jede Version hatte eine eigene Signatur, macOS hielt sie für eine neue App – die Freigabe galt nicht mehr und das Willkommensfenster kam wieder. Ab jetzt ist die Signatur an die App-Kennung gebunden, die Freigaben bleiben bei Updates erhalten. Einmal (beim Update auf 1.4.1) fragt macOS noch neu, danach nicht mehr.

## [1.4.0] – 2026-11-23

Knöpfe auf der Leiste, eigene Diktat-Taste und viel mehr KI-Anbieter.

- **■ und ✕ auf der Leiste:** Während der Aufnahme beendet ■ das Diktat und fügt den Text ein, ✕ verwirft es. Während der Verarbeitung bricht ✕ ab. Hilft, wenn die Taste mal nicht reagiert. Der Klick nimmt der App nicht den Fokus, der Text landet weiter dort, wo der Cursor steht. Außerhalb der Knöpfe gehen Klicks wie bisher durch die Leiste durch. Mac, Windows und Linux.
- **Eigene Diktat-Taste:** Einstellungen › Allgemein › „Eigene Taste …“ und die gewünschte Taste drücken. Geht mit jeder Taste, die keinen Text tippt: F13–F24, Pause, Einfg, Menü-Taste, Ziffernblock, linke Strg/Alt/⌥/⌘, Makro- und Maustasten, die eine Taste senden. Tasten mit Zeichen (Buchstaben, Leertaste …) und Umschalt lehnt Flüster ab – die wären danach zum Schreiben weg. Drückt man eine der festen Tasten (z. B. Strg rechts), wird die feste Wahl gesetzt. Hinweise, Leiste und Menü zeigen den Namen der eigenen Taste.
- **Viel mehr KI-Anbieter für die Bereinigung und den Command Mode:** Anthropic (Claude), Google Gemini, Mistral, DeepSeek, xAI (Grok), OpenRouter (hunderte Modelle), LM Studio (lokal) – zusätzlich zu Groq, OpenAI, Ollama und eigenem Server. Jeder Anbieter bringt Modell-Vorschläge mit, das Modell lässt sich frei eintippen, und „Modelle laden“ holt die komplette Liste deines Kontos.
- **Neuere Modelle laufen:** Claude, GPT-5 und die o-Reihe lehnen eine eigene „Temperatur“ ab – Flüster lässt sie dort weg und versucht es bei anderen Modellen mit derselben Meldung automatisch ohne. Claude bekommt die nötigen Kopfzeilen.

## [1.3.3] – 2026-11-14

Zweite Fehlersuche: Textregeln, die echte Sätze zerstört haben, und Tastenerkennung, die ausfallen konnte.

- **Ganze Sätze verschwanden:** „Danke dir, bis zum nächsten Mal“ wurde komplett gelöscht, weil Flüster jeden Satz mit dieser Floskel für eine Whisper-Halluzination hielt. Jetzt fällt sie nur weg, wenn sonst nichts erkannt wurde. „Vielen Dank fürs Zuschauen“ & Co. nur noch als eigener Satz, nicht mitten in einem echten.
- **„neue Zeile“ und „neuer Absatz“ als Inhalt:** „Die neue Zeile im Code ist falsch“ wurde zu „Die⏎Im Code ist falsch“. Nach einem Artikel (die, einen, the …) ist es jetzt Text, kein Befehl. Gilt auch für gesprochene Satzzeichen („der Punkt ist wichtig“).
- **Aufzählungen:** „The first time …, the second time …“ wurde zur nummerierten Liste. Englische „first/second/…“ zählen nur noch, wenn die Aufzählung am Satzanfang beginnt und kein Artikel davorsteht.
- **Selbstkorrekturen:** „Lies den Text, korrigiere Fehler“ wurde zu „Lies den Fehler“ („korrigiere“ ist kein Korrektur-Signal mehr). „…, sorry, ich meine X“ ließ ein „sorry“ stehen bzw. löschte das falsche Wort.
- **Rechnungen:** „5 * 3 * 2“ verlor die 3 (als Geräusch-Marker `*…*` gelesen).
- **Großschreibung nach Abkürzungen:** „z.B. So“ → „z.B. so“; auch d.h., u.a., Nov., Str., Tel. und weitere.
- **Windows – Taste fiel aus („Taste nicht aktiv“):** Die Tastenerkennung lief auf dem Fenster-Thread. War der kurz beschäftigt (Mikrofon öffnen, Markierung kopieren), während die gehaltene Taste Wiederholungen schickte, konnte Windows sie still abschalten – bis zum Neustart. Sie läuft jetzt auf einem eigenen Thread.
- **Mac – Loslassen ging verloren:** Schaltete macOS die Tastenerkennung kurz ab (System unter Last), kam das Loslassen nicht an und die Aufnahme lief weiter. Flüster prüft jetzt beim Wiedereinschalten, ob die Taste noch gehalten wird.
- **Abbrechen mit Esc, dann sofort neu diktieren:** Meldete das abgebrochene Diktat danach noch einen Fehler (z. B. Netzwerk), setzte das den Zustand zurück – die neue Aufnahme ließ sich nicht mehr beenden. Mac, Windows und Linux.

## [1.3.2] – 2026-11-12

Update-Knopf am Mac und unter Windows, dazu Fehlersuche über die ganze App: Fixes für Tastenerkennung, Datenverlust, Zwischenablage und Textbereinigung.

- **Update-Knopf (Mac und Windows):** Einstellungen › Über Flüster › „Nach Updates suchen“ › „Jetzt aktualisieren“. Flüster lädt die neue Version, prüft sie (SHA-256 aus dem Release, am Mac zusätzlich die Signatur), ersetzt die App bzw. den Programmordner genau dort, wo sie liegen, und startet neu. Keine zweite Kopie mehr. Geht etwas schief, bleibt die alte Version. Linux hatte den Knopf schon.

- **Windows und Linux – Loslassen ging verloren:** Speicherte Flüster beim Aufnahmestart etwas (z. B. den Mikrofon-Namen, beim ersten Diktat nach 1.3.1), vergaß es, dass die Taste gerade gehalten wird. Das Loslassen kam nicht an, die Aufnahme lief weiter, bis man nochmal drückte. Jetzt setzt nur ein Wechsel der Taste den Zustand zurück.
- **Linux – Tastenerkennung threadsicher:** Mehrere Tastaturen (z. B. Laptop plus USB) melden auf eigenen Threads. Der Zustand der Diktat-Taste ist jetzt gegen gleichzeitige Zugriffe geschützt.
- **Kein stiller Datenverlust mehr bei kaputten Dateien:** War `settings.json` (z. B. von Hand bearbeitet), der Verlauf oder die Schlüsseldatei nicht lesbar, startete Flüster mit Standardwerten und überschrieb beim nächsten Speichern Wörterbuch, Textbausteine, Verlauf bzw. API-Schlüssel. Jetzt wird die Datei vorher als `….kaputt-Datum` gesichert. Am Mac ebenso (Einstellungen unter `fluester.settings.v1.kaputt`). Liest der Linux-Dienst eine gerade halb gespeicherte Datei neu ein, behält er die bisherigen Einstellungen.
- **Einzelne kaputte Einträge** (`null` im Wörterbuch, Eintrag ohne ID am Mac) machen nicht mehr das ganze Wörterbuch unlesbar und bringen Flüster nicht zum Absturz.
- **Zwischenablage gesperrt (Windows) oder still nicht gesetzt (Linux):** Strg+V fügte dann den *alten* Inhalt ein, womöglich ein kopiertes Passwort. Jetzt tippt Flüster den Text stattdessen bzw. meldet den Fehler.
- **Linux – Schlüsseldatei** ist von Anfang an nur für dich lesbar (vorher kurz für alle, bis die Rechte gesetzt waren).
- **Abgebrochener Modell-Download** wird erkannt (Größe passt nicht), statt ein halbes Modell zu speichern. Windows, Linux und Mac.
- **Zeitüberschreitung beim Lesen der Antwort** von Groq/OpenAI/Ollama zeigt jetzt „Zeitüberschreitung“ statt einer Systemmeldung.
- **Textbereinigung:** „Das glaube ich, ich bin sicher“ wurde zu „Das glaube ich bin sicher“ – die Stotterer-Erkennung hat über ein Komma hinweg ein echtes Wort gelöscht. Über ein Komma hinweg gilt eine Wiederholung jetzt nur am Satzanfang als Stotterer („Ich, ich wollte …“).

## [1.3.1] – 2026-11-01

Mikrofon-Auswahl verlässlich, vor allem mit USB-Mikros direkt am Rechner oder über einen Hub.

- **Mikrofon wird wiedererkannt, auch an einem anderen USB-Port oder Hub.** Mikros ohne Seriennummer bekommen ihre Kennung vom Anschluss. Nach dem Umstecken nahm Flüster deshalb still den Systemstandard. Jetzt findet es das gewählte Mikro über Kennung, Gerät und Namen wieder und merkt sich die neue Kennung. macOS, Windows (auch „2- Yeti“) und Linux (neuer Pfad, Profil Stereo ↔ Mono). Bei zwei gleichen Mikros wird nicht geraten.
- **Alle Kanäle zählen.** Bei Audio-Interfaces und manchen USB-Mikros liegt die Stimme nur auf einem Kanal. Der Mac hörte bisher nur Kanal 1 (Mikro an Eingang 2 = stumm), Windows mittelte alle (halbe Lautstärke). Jetzt werden nur Kanäle mit Ton gemischt.
- **Mikro fällt mitten im Diktat weg** (Kabel, Hub trennt kurz, Abtastrate geändert): macOS und Windows nehmen weiter auf, statt den Rest still zu verlieren. Das bisher Gesagte bleibt.
- **Frisch eingesteckt oder gerade aufgewacht:** Startet das Mikro nicht sofort, versucht Flüster es noch einmal und nimmt sonst den Systemstandard, statt mit Fehler abzubrechen.
- **macOS:** Die Aufnahme übernimmt die Abtastrate des Geräts (44,1 / 48 / 96 kHz). Ein falsches Format konnte Flüster beim Start abstürzen lassen. Die Mikrofonliste aktualisiert sich beim An- und Abstecken, zeigt den aktuellen Systemstandard und blendet verborgene Geräte aus. Ein abgestecktes Mikro steht als „nicht angeschlossen“ in der Liste, statt dass die Auswahl leer ist.
- **Windows:** „Standard“ folgt jetzt dem Standard-Eingang aus den Windows-Einstellungen, nicht dem Kommunikationsgerät. Stumme Mikros sind in der Liste markiert. Eine klare Meldung, wenn eine andere App das Mikro exklusiv belegt.

## [1.3.0] – 2026-10-15

Linux bekommt ein App-Fenster wie am Mac. Windows öffnet sein Fenster jetzt wie eine App.

- **Linux – App-Fenster „Flüster“** (GTK 4 und libadwaita, passt zu GNOME und KDE, hell und dunkel):
  - Seitenleiste mit denselben Bereichen wie am Mac: Allgemein, Erkennung, KI-Bereinigung, Stile, Wörterbuch, Textbausteine, Verlauf, Berechtigungen, Über Flüster.
  - **Allgemein:** Diktieren an/aus, Hinweise des Dienstes mit „Beheben“-Knopf, Taste, Mikrofon mit Live-Pegel, Einfügen, Töne, Leiste, Autostart.
  - **Erkennung:** Modelle per Klick laden (mit Fortschritt), auswählen und löschen; Cloud-Anbieter mit Schlüssel und Verbindungstest.
  - **Verlauf:** Statistik, Suche, Klick kopiert. Neue Diktate erscheinen sofort.
  - **Berechtigungen:** Gruppe `input` und `/dev/uinput` mit einem Klick einrichten (Passwortabfrage über pkexec), fehlende Werkzeuge nachinstallieren. Wirkt sofort, ohne Neuanmelden.
  - **Über Flüster:** sucht nach Updates und aktualisiert mit einem Klick.
  - Das Fenster steuert nur; diktiert wird weiter vom Hintergrunddienst. Schließen beendet Flüster nicht. Öffnet man es ein zweites Mal, kommt das offene Fenster nach vorn.
- **Linux – grafische Einrichtung** in sechs Schritten: Willkommen, Berechtigungen, Mikrofon (mit Pegel), Taste, Erkennung (Modell laden), Ausprobieren. Der Installer öffnet sie nach der Erstinstallation von selbst. Ohne GTK 4/libadwaita oder ohne grafische Sitzung bleibt es beim Assistenten im Terminal.
- **Linux – App-Menü:** Eintrag „Flüster“ mit eigenem Symbol und der Aktion „Diktat an/aus“ (Rechtsklick). Der frühere Extra-Eintrag „Flüster: Diktat an/aus“ entfällt. Neu: `fluester app`, `fluester integrate`.
- **Linux – Terminal-Assistent:** stürzt nicht mehr ab, wenn ein Systembefehl wie `modprobe` fehlt (z. B. in Containern), sondern überspringt ihn mit Hinweis.
- **Linux – Dienst:** liefert seinen Stand maschinenlesbar (`status-json`) für das Fenster. Ein inzwischen geladenes Modell verschwindet aus den Problemen, ohne Neustart.
- **Modell-Spiegel:** `FLUESTER_MODEL_MIRROR` lädt Whisper-Modelle von einem Spiegel statt von Hugging Face (Firmennetz, Firewall).
- **Windows:** Start aus dem Startmenü öffnet das Einstellungsfenster wie bei einer App, statt nur eine Sprechblase zu zeigen. Beim ersten Schließen erklärt eine Sprechblase, dass Flüster im Infobereich weiterläuft. Der Autostart bleibt still.
- **CI:** Der Linux-Selbsttest öffnet das Fenster und zeichnet jede Seite und jeden Einrichtungsschritt als Bild (Artefakt „App-Fenster-Linux“). Geprüft werden außerdem der App-Menü-Eintrag (`desktop-file-validate`) und dass der Installer ihn anlegt und wieder entfernt.

## [1.2.0] – 2026-10-15

Linux: Flow-Leiste wie auf Mac und Windows.

- **Flow-Leiste unten in der Bildschirmmitte:**
  - Zeigt beim Zuhören eine Live-Wellenform und die Dauer, im Command Mode violett.
  - Danach „Schreibt …“, dann „✓ 12 Wörter“ oder einen Fehler bzw. Hinweis.
  - Vorher gab es unter Linux nur Töne, man sah nicht, ob Flüster zuhört, rechnet oder hängt.
  - Technik: ein X11-Fenster ohne Fensterverwaltung, das immer oben liegt, nie den Fokus nimmt und Klicks durchlässt. Es läuft unter X11 und unter Wayland über Xwayland (GNOME, KDE, Sway, Hyprland) und ist mit cairo gezeichnet.
  - Ohne Anzeige meldet sich Flüster über Benachrichtigungen, jetzt auch bei „hört zu“ und „fertig“.
- **Nur kurz getippt:** Statt still abzubrechen, erklärt Flüster jetzt: „Strg rechts halten zum Sprechen · 2× tippen = freihändig“.
- **`fluester bar`:** zeigt die Leiste zur Probe. `fluester status` zeigt, wo sie sitzt oder warum sie aus ist.
- **Start mit Gruppe `input`:** `fluester start` nimmt `sg input`, sobald du eingetragen bist. Das hilft auch, wenn der systemd-Nutzerdienst noch mit den alten Gruppen läuft.
- **Selbsttest und CI:** zeichnen jeden Zustand der Leiste als Bild (CI-Artefakt „Flow-Leiste-Linux“) und prüfen das echte Fenster: sichtbar, ohne Fensterverwaltung, blendet sich aus. Der Ende-zu-Ende-Test läuft mit Leiste.

## [1.1.2] – 2026-10-14

Linux: Flüster bleibt zuverlässig an, auch nach dem ersten Diktat.

- **Unabhängig vom Terminal:** `fluester start` startet den Dienst als eigene systemd-Einheit `fluester`. Ohne systemd läuft er in eigener Sitzung. Schließt du das Terminal, läuft er weiter, und nach einem Absturz startet er nach 2 Sekunden neu. Den Autostart erledigt jetzt auch `fluester start`.
- **Hängende Erkennung:** Kommt die Erkennung nicht zurück (z. B. Grafikkarten-Treiber über Vulkan), startet Flüster nach einer Zeitgrenze neu und rechnet ab dann mit dem Prozessor. Vorher blieb Flüster für immer auf „verarbeitet“, und jede weitere Taste wurde ignoriert.
- **Wächter:** Hängt der Dienst an einem Werkzeug, das nicht antwortet, startet er nach 25 Sekunden neu. Externe Werkzeuge können ihn nicht mehr endlos blockieren.
- **Rückmeldung:** Wer während der Erkennung erneut drückt, bekommt „Moment …“ statt Stille. `fluester status` zeigt, seit wann erkannt wird.
- **Protokoll:** Jeder Schritt steht mit Dauer in `fluester.log`: Aufnahme, Erkennung, Einfügen, Abstürze und Signale. Der diktierte Text steht dort nie.
- **Hintergrundbetrieb:** SIGHUP wird ignoriert, Ausgaben gehen nicht mehr ins Leere.
- **Letzte Silbe:** Nach dem Loslassen nimmt Flüster noch 150 ms weiter auf, damit das Ende nicht abgeschnitten wird.
- **`fluester status`:** Ein bewusst gewähltes Gerät wie ein Monitor erscheint nicht mehr fälschlich als „nicht angeschlossen“.
- **CI:** neuer Ende-zu-Ende-Test mit echter Taste (evdev), Einfügen über uinput, echtem Mikrofon-Audio und Whisper. Er macht mehrere Diktate hintereinander, Start über `fluester start` wie bei Nutzern, und prüft, dass der Dienst das Ende der startenden Shell überlebt.

## [1.1.1] – 2026-10-14

Linux: Mikrofon wählen, Tastaturzugriff ohne Neuanmelden.

- **„Kein Zugriff auf /dev/input/…“:**
  - Flüster sagt jetzt genau, was fehlt: Gruppe `input` nicht eingetragen, oder eingetragen, aber noch nicht neu angemeldet.
  - Im zweiten Fall startet `fluester start` den Dienst über `sg input` sofort mit Tastaturzugriff. Ab- und Anmelden ist dafür nicht mehr nötig.
  - Das Setup bietet das direkt an.
  - Auf Fedora Silverblue/Kinoite übernimmt es die Gruppe vorher aus `/usr/lib/group`, sonst scheitert `usermod` dort.

- **Neuer Befehl `fluester mic`:**
  - Zeigt alle Mikrofone mit Nummer, ohne Lautsprecher-Monitore.
  - Auswahl per Nummer oder Namensteil, danach Pegeltest mit Live-Anzeige.
  - Hebt auf Wunsch die Stummschaltung auf.
  - Dazu `fluester mic list`, `fluester mic test`, `fluester mic 0` (Systemstandard).
- **Einrichtung:** `fluester setup` hat jetzt einen eigenen Schritt „Mikrofon“.
- **Abgestecktes Mikrofon:** Flüster nimmt solange den Systemstandard und meldet das einmal, statt stumm aufzunehmen.
- **Fehler sichtbar:** Scheitert die Aufnahme, kommt eine Meldung mit dem Grund, statt dass das Diktat einfach nichts tut.
- **Einstellungen:** Änderungen über `fluester mic`, `fluester model` und `fluester setup` übernimmt der laufende Dienst jetzt sofort. Vorher erst nach einem Neustart.
- **PipeWire 1.0 (z. B. Ubuntu 24.04):** Die Aufnahme über `pw-record` funktioniert jetzt auch dort.
- **`fluester status` und `fluester selftest`:** zeigen das gewählte Mikrofon und den Pegel jedes Mikrofons.
- **Windows:** Ist das gewählte Mikrofon abgesteckt, nimmt Flüster jetzt den Standard, statt mit „Mikrofon lässt sich nicht öffnen“ abzubrechen.

## [1.1.0] – 2026-10-14

Flüster gibt es jetzt auch für **Windows** und **Linux**.

- **Windows 10/11:**
  - Tray-App mit Flow-Leiste, Einstellungen und Einrichtung.
  - Diktat-Taste Strg rechts, alternativ Strg+Win, ⇪, Alt rechts oder F8.
  - Whisper läuft direkt in der App, mit Grafikkarte über Vulkan.
  - Einfügen per Strg+V mit Wiederherstellung der Zwischenablage, oder per Tippen.
  - API-Schlüssel mit DPAPI verschlüsselt.
  - Installation per PowerShell-Einzeiler, ohne Administratorrechte, mit Eintrag unter „Apps“.
- **Linux (x64/arm64):**
  - Hintergrunddienst für X11 und Wayland: Diktat-Taste über evdev, Einfügen über eine eigene virtuelle Tastatur (uinput).
  - Aufnahme über PipeWire/PulseAudio/ALSA, Rückmeldung per Benachrichtigung.
  - Assistent `fluester setup` richtet Rechte, Pakete, Modell und Autostart ein.
- **Gemeinsame C#-Logik für Windows und Linux:** Sie verhält sich identisch zur Mac-Version, geprüft mit denselben Testfällen.
- **Repo:** neu gegliedert in `macos/`, `windows/`, `linux/`, `dotnet/`, mit Anleitungen je System unter `docs/`.
- **Ein Release mit allen Paketen:** Vorher prüft die CI auf allen drei Systemen echte Spracherkennung und Installer.

## [1.0.0] – 2026-10-14

Erste öffentliche Version.

- Diktieren in jeder App: Fn halten, sprechen, loslassen. Doppeltipp für freihändig, Esc bricht ab.
- Rechte ⌥, ⌘ oder ⌃ als Alternative zur Fn-Taste.
- Erkennung wählbar:
  - Apple SpeechAnalyzer (macOS 26), mit automatischem Rückfall auf die ältere Apple-Erkennung, solange das Sprachpaket lädt.
  - whisper.cpp lokal mit Large v3 Turbo.
  - Cloud: Groq, OpenAI oder ein eigener Server.
- KI-Bereinigung wählbar:
  - Apple Intelligence.
  - Sprachmodell über Groq, OpenAI oder Ollama.
  - Nur Regeln.
- Regeln entfernen Füllwörter und Stotterer, übernehmen Selbstkorrekturen und formatieren Aufzählungen. „Neue Zeile“ und „neuer Absatz“ funktionieren als Befehl.
- Command Mode: markierten Text per Sprache umschreiben.
- Stil je App-Gruppe, persönliches Wörterbuch, Textbausteine.
- Verlauf mit Suche, Statistik (Wörter pro Minute, gesparte Zeit).
- Flow-Leiste mit Live-Wellenform, Menüleisten-App, Einrichtung in vier Schritten.
- Installation und Update mit einem Befehl (`scripts/install.sh`).
