//! Allgemein: Status, Diktat-Taste, Einfügen, Mikrofon, Darstellung & System.

use crate::app::Ctx;
use crate::ipc;
use crate::net::Job;
use crate::platform::{Choice, Os};
use crate::theme;
use crate::widgets::{self, card, divider, row, section, toggle_row};
use egui::{RichText, Ui};
use serde_json::{Value, json};
#[allow(unused_imports)]
use crate::theme::Bold;

/// Anzeigename der Diktat-Taste (feste Wahl oder eigene Taste).
pub fn hotkey_label(ctx: &Ctx) -> String {
    let s = &ctx.store;
    let list = ctx.os.hotkeys();
    let v = s.str("hotkey", list[0].value);
    if v == "custom" {
        let name = s.str("customHotkeyName", "");
        if name.is_empty() { format!("Taste {}", s.int("customHotkeyCode", 0)) } else { name }
    } else {
        let l = list.iter().find(|c| c.value == v).map(|c| c.label).unwrap_or(list[0].label);
        l.trim_end_matches(" (empfohlen)").to_string()
    }
}

/// Was zum Diktieren noch fehlt – je ein Satz für den Nutzer, leer = startklar.
pub fn missing(ui: &Ui, ctx: &mut Ctx) -> Vec<String> {
    let mic = super::permissions::microphone_blocked(ui, ctx);
    let mut out = Vec::new();
    match ctx.store.str("engine", ctx.os.engines()[0].value).as_str() {
        "whisperLocal" => {
            let m = super::recognition::selected_model(ctx);
            out.extend(model_missing(m.name, crate::net::model_installed(&ctx.paths.models, m.file), ctx.ui.downloads.running()));
        }
        // Nur über die laufende App: ohne sie fragt auf dem Mac der Schlüsselbund nach
        "cloud" if ctx.link.running() => {
            let id = ctx.store.raw("cloudTranscription").and_then(|c| c.get(if ctx.os == Os::Mac { "providerID" } else { "providerId" }));
            let provider = crate::providers::by_id(id.and_then(Value::as_str).unwrap_or("groq"));
            if provider.needs_key {
                let st = &mut ctx.ui.speech_editor;
                st.load_key(&ctx.secrets, provider.id);
                out.extend(key_missing(provider.name, st.saved.as_deref()));
            }
        }
        _ => {}
    }
    out.extend(mic.map(|help| mic_blocked(&help)));
    out
}

fn model_missing(name: &str, installed: bool, download: Option<f32>) -> Option<String> {
    match download {
        _ if installed => None,
        Some(f) => Some(format!("Whisper-Modell lädt noch ({:.0} %) – Fenster bis dahin offen lassen.", f * 100.0)),
        None => Some(format!("Whisper-Modell fehlt – unter „Erkennung“ „{name}“ laden.")),
    }
}

/// `saved` None = ließ sich nicht lesen – dann nichts behaupten.
fn key_missing(provider: &str, saved: Option<&str>) -> Option<String> {
    (saved == Some("")).then(|| format!("API-Schlüssel für {provider} fehlt – unter „Erkennung“ eintragen."))
}

fn mic_blocked(help: &str) -> String {
    if help.is_empty() { "Mikrofon nicht freigegeben – unter „Berechtigungen“ prüfen.".into() } else { format!("Mikrofon nicht bereit. {help}") }
}

/// Eigene Hinweise ergänzen, die die App nicht schon selbst zum gleichen Thema meldet.
fn add_missing(problems: &mut Vec<String>, missing: Vec<String>) {
    for m in missing {
        let topic = ["Whisper-Modell", "API-Schlüssel", "Mikrofon"].into_iter().find(|t| m.starts_with(t)).unwrap_or(&m);
        if !problems.iter().any(|p| p.contains(topic)) {
            problems.push(m);
        }
    }
}

/// Statuskarte: läuft die App, hört sie zu, gibt es Probleme? Darunter ein Feld zum Ausprobieren.
pub fn status_card(ui: &mut Ui, ctx: &mut Ctx) {
    let p = ctx.palette;
    let key = hotkey_label(ctx);
    let missing = missing(ui, ctx);
    let link = ctx.link.get();
    let (color, text) = match link.running {
        None => (p.dim, "Verbinde …"),
        Some(false) => (theme::WARN, "Flüster läuft nicht"),
        Some(true) => match link.state() {
            "recording" => (theme::BAD, "Hört zu"),
            "processing" => (theme::WARN, "Erkennt …"),
            _ if !missing.is_empty() => (theme::WARN, "Noch nicht startklar"),
            _ => (theme::GOOD, "Bereit"),
        },
    };
    card(ui, &p, |ui| {
        ui.add_space(12.0);
        // Zeile 1: Zustand groß, rechts die Taste
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(egui::Vec2::splat(12.0), egui::Sense::hover());
            ui.painter().circle_filled(r.center(), 5.0, color);
            if link.running == Some(true) && link.state() == "idle" {
                ui.painter().circle_stroke(r.center(), 8.0, egui::Stroke::new(1.5, color.gamma_multiply(0.35)));
            }
            ui.label(RichText::new(text).size(17.0).bold());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                widgets::key_cap(ui, &p, &key);
                ui.label(RichText::new("Taste").small().color(p.dim));
            });
        });
        // Zeile 2: Erklärung bzw. was gerade läuft
        let mut lines = vec!["Halten, sprechen, loslassen · zweimal tippen = freihändig".to_string()];
        if link.running == Some(true) {
            for (k, v) in [("Mikrofon", link.field("microphone")), ("Erkennung", link.field("engine"))] {
                if !v.is_empty() {
                    lines.push(format!("{k}: {v}"));
                }
            }
        }
        if link.running == Some(false) {
            lines.push("Einstellungen werden trotzdem gespeichert und beim nächsten Start übernommen.".into());
        }
        ui.add_space(2.0);
        for l in lines {
            ui.label(RichText::new(l).small().color(p.dim));
        }
        ui.add_space(8.0);
        ui.add(
            egui::TextEdit::multiline(&mut ctx.ui.sample)
                .hint_text("Hier reinklicken, Taste halten und sprechen …")
                .desired_rows(2)
                .margin(egui::Margin::symmetric(10, 8))
                .desired_width(f32::INFINITY),
        );
        // Probleme: unter einer dünnen Linie, kleine Punkte, normaler Text
        let hotkey_off = link.running == Some(true)
            && link.status.as_ref().and_then(|s| s.get("hotkeyActive")).and_then(Value::as_bool) == Some(false);
        let mut problems = link.problems();
        if hotkey_off && problems.is_empty() {
            problems.push("Die Diktat-Taste ist gerade nicht aktiv – Berechtigungen prüfen.".into());
        }
        add_missing(&mut problems, missing);
        if !problems.is_empty() {
            ui.add_space(10.0);
            divider(ui, &p);
            ui.add_space(8.0);
            ui.label(RichText::new(if problems.len() == 1 { "1 Hinweis".to_string() } else { format!("{} Hinweise", problems.len()) }).small().color(p.dim));
            for problem in problems {
                ui.horizontal_top(|ui| {
                    ui.add_space(2.0);
                    let (r, _) = ui.allocate_exact_size(egui::Vec2::new(8.0, 18.0), egui::Sense::hover());
                    ui.painter().circle_filled(r.center(), 3.0, theme::WARN);
                    ui.add(egui::Label::new(RichText::new(problem).color(p.text)).wrap());
                });
            }
        }
        ui.add_space(12.0);
    });
}

/// Ergebnis von `capture-key` übernehmen: Ist es eine der festen Tasten (`hotkey` ≠ "custom"), nur diese wählen –
/// sonst eigene Taste mit Code und Namen.
pub fn apply_captured_key(store: &mut crate::store::Store, v: &Value) {
    match v.get("hotkey").and_then(Value::as_str) {
        Some(h) if h != "custom" && !h.is_empty() => store.set_str("hotkey", h),
        _ => {
            let code = v.get("code").and_then(Value::as_i64).unwrap_or(-1);
            if code >= 0 {
                store.set_int("customHotkeyCode", code);
                store.set_str("customHotkeyName", v.get("name").and_then(Value::as_str).unwrap_or(""));
                store.set_str("hotkey", "custom");
            }
        }
    }
}

/// Ist schon eine eigene Taste aufgenommen? Mac: −1 = keine (0 ist die Taste A). Windows/Linux: 0 = keine – die App fiele
/// mit „Eigene Taste“ still auf Strg rechts zurück.
fn has_custom_key(os: Os, store: &crate::store::Store) -> bool {
    store.int("customHotkeyCode", -1) >= if os == Os::Mac { 0 } else { 1 }
}

/// Auswahl der Diktat-Taste inkl. „Eigene Taste aufnehmen“ (die App fängt die Taste mit ihrem eigenen Hook).
pub fn hotkey_picker(ui: &mut Ui, ctx: &mut Ctx) {
    let p = ctx.palette;
    let os = ctx.os;
    // Ergebnis der Tastenaufnahme übernehmen
    let captured = ctx.ui.capture.lock().unwrap().clone();
    if let Job::Done(v) = &captured {
        apply_captured_key(&mut ctx.store, v);
        *ctx.ui.capture.lock().unwrap() = Job::Idle;
    }
    let store = &mut ctx.store;
    let mut options: Vec<(&str, &str)> = os.hotkeys().iter().map(|c| (c.value, c.label)).collect();
    let custom_name = store.str("customHotkeyName", "");
    let custom_label = if custom_name.is_empty() { "Eigene Taste".to_string() } else { format!("Eigene: {custom_name}") };
    if has_custom_key(os, store) || store.str("hotkey", "") == "custom" {
        options.push(("custom", custom_label.as_str()));
    }
    let help = match os {
        Os::Mac => "Halten zum Sprechen. Fn (Globus) ist am bequemsten.",
        _ => "Halten zum Sprechen. Strg rechts stört beim Tippen am wenigsten.",
    };
    widgets::choice_row_pairs(ui, &p, store, "hotkey", &options, "Taste", help);
    divider(ui, &p);
    let running = ctx.link.running();
    row(ui, &p, "Eigene Taste", "Beliebige Taste festlegen, z. B. F13 oder eine Maustaste der Tastatur.", |ui| {
        let busy = ipc::busy(&ctx.ui.capture);
        if busy {
            ui.label(RichText::new("Jetzt die Taste drücken …").color(theme::ACCENT_SOFT));
        } else if ui.add_enabled(running, egui::Button::new("Aufnehmen …")).on_disabled_hover_text("Braucht die laufende App").clicked() {
            ipc::spawn(ui.ctx(), ctx.os, &ctx.ui.capture, "capture-key", json!({ "timeoutMs": 10000 }));
        }
    });
    if let Job::Failed(e) = &captured {
        widgets::callout(ui, &p, widgets::Callout::Error, e);
    }
}

/// Mikrofonliste der App (gleiche IDs wie in settings.json) + Pegeltest.
pub fn mic_picker(ui: &mut Ui, ctx: &mut Ctx) {
    let p = ctx.palette;
    let key = ctx.os.fields().microphone_id;
    let running = ctx.link.running();
    if running && matches!(*ctx.ui.mics.lock().unwrap(), Job::Idle) {
        ipc::spawn(ui.ctx(), ctx.os, &ctx.ui.mics, "mics", json!({}));
    }
    let cur_id = ctx.store.str(key, "");
    let cur_name = ctx.store.str("microphoneName", "");
    let state = ctx.ui.mics.lock().unwrap().clone();
    let default_name = match &state {
        Job::Done(v) => v.get("defaultName").and_then(Value::as_str).unwrap_or("").to_string(),
        _ => String::new(),
    };
    let default_label = if default_name.is_empty() { "Systemstandard".to_string() } else { format!("Systemstandard ({default_name})") };
    let mut list: Vec<(String, String, String)> = vec![(String::new(), default_label, String::new())];
    if let Job::Done(v) = &state {
        for m in v.get("mics").and_then(Value::as_array).into_iter().flatten() {
            let id = m.get("id").and_then(Value::as_str).unwrap_or("").to_string();
            if id.is_empty() {
                continue;
            }
            let name = m.get("name").and_then(Value::as_str).unwrap_or("").to_string();
            let mut label = name.clone();
            if m.get("bluetooth").and_then(Value::as_bool) == Some(true) {
                label.push_str(" · Bluetooth");
            }
            if m.get("isDefault").and_then(Value::as_bool) == Some(true) {
                label.push_str(" · Standard");
            }
            list.push((id, label, name));
        }
    }
    if !cur_id.is_empty() && !list.iter().any(|(id, _, _)| *id == cur_id) {
        let label = if cur_name.is_empty() { "Gespeichertes Mikrofon".to_string() } else { cur_name.clone() };
        let label = if matches!(state, Job::Done(_)) { format!("{label} (nicht angeschlossen)") } else { label };
        list.push((cur_id.clone(), label, cur_name.clone()));
    }
    let pairs: Vec<(&str, &str)> = list.iter().map(|(i, l, _)| (i.as_str(), l.as_str())).collect();
    let mut refresh = false;
    if let Some(v) = row(ui, &p, "Eingang", "Fehlt das gewählte Mikrofon, nimmt Flüster den Systemstandard.", |ui| {
        if ui.add_enabled(running, egui::Button::new(egui_phosphor::fill::ARROWS_CLOCKWISE)).on_hover_text("Liste neu laden").clicked() {
            refresh = true;
        }
        widgets::choice_pairs(ui, "mikrofon", &cur_id, &pairs, 260.0)
    }) {
        let name = list.iter().find(|(i, _, _)| *i == v).map(|(_, _, n)| n.clone()).unwrap_or_default();
        ctx.store.set_str(key, &v);
        ctx.store.set_str("microphoneName", &name);
        // Neues Feld statt `Idle`: Ein laufender Test des alten Mikrofons meldet sich sonst noch hier
        ctx.ui.mic_test = Default::default();
    }
    if refresh {
        ipc::spawn(ui.ctx(), ctx.os, &ctx.ui.mics, "mics", json!({}));
    }
    match &state {
        Job::Failed(e) if running => {
            widgets::callout(ui, &p, widgets::Callout::Error, e);
        }
        _ if !running => widgets::note(ui, &p, "Die Geräteliste kommt von der App – Flüster starten, dann erscheint sie hier."),
        _ => {}
    }
    divider(ui, &p);
    let test = ctx.ui.mic_test.lock().unwrap().clone();
    row(ui, &p, "Mikrofon testen", "3 Sekunden sprechen – der Balken zeigt, wie laut es ankommt.", |ui| {
        match &test {
            Job::Running(_) => {
                ui.add(egui::Spinner::new());
                ui.label(RichText::new("Sprich jetzt …").color(theme::ACCENT_SOFT));
            }
            _ => {
                if ui.add_enabled(running, egui::Button::new("Testen")).clicked() {
                    let id = ctx.store.str(key, "");
                    ipc::spawn(ui.ctx(), ctx.os, &ctx.ui.mic_test, "mic-test", json!({ "id": id, "seconds": 3 }));
                }
                if let Job::Done(v) = &test {
                    let peak = v.get("peak").and_then(Value::as_f64).unwrap_or(0.0) as f32;
                    ui.add(egui::ProgressBar::new(peak.clamp(0.0, 1.0)).desired_width(140.0).fill(level_color(peak)));
                }
            }
        }
    });
    match &test {
        Job::Done(v) => {
            let peak = v.get("peak").and_then(Value::as_f64).unwrap_or(0.0) as f32;
            let (c, t) = level_text(peak);
            match super::permissions::microphone_blocked(ui, ctx) {
                Some(help) if peak < QUIET => widgets::callout(ui, &p, widgets::Callout::Error, &format!("Es kommt kein Ton an. {}", mic_blocked(&help))),
                _ => {
                    ui.colored_label(c, t);
                }
            }
        }
        Job::Failed(e) => {
            widgets::callout(ui, &p, widgets::Callout::Error, e);
        }
        _ => {}
    }
}

fn level_color(peak: f32) -> egui::Color32 {
    level_text(peak).0
}

/// Darunter ist die Aufnahme zu leise.
const QUIET: f32 = 0.08;

/// Bewertung des Pegels (Spitze 0…1).
pub fn level_text(peak: f32) -> (egui::Color32, &'static str) {
    if peak < 0.005 {
        // Auch ein stiller Raum rauscht: praktisch null heißt gesperrt oder stumm, nicht „zu leise gesprochen“
        (theme::BAD, "Es kommt kein Ton an – Stummtaste am Mikrofon prüfen, sonst die Mikrofon-Freigabe (Berechtigungen).")
    } else if peak < 0.02 {
        (theme::BAD, "Nichts zu hören – stummgeschaltet oder falsches Mikrofon?")
    } else if peak < QUIET {
        (theme::WARN, "Sehr leise – näher ran oder Eingangspegel erhöhen.")
    } else if peak > 0.98 {
        (theme::WARN, "Übersteuert – etwas leiser oder weiter weg.")
    } else {
        (theme::GOOD, "Klingt gut.")
    }
}

pub fn show(ui: &mut Ui, ctx: &mut Ctx) {
    let p = ctx.palette;
    let os = ctx.os;
    widgets::header(ui, &p, "Allgemein", "Taste halten, sprechen, loslassen – der Text landet dort, wo der Cursor steht.");
    status_card(ui, ctx);

    section(ui, &p, "Diktat-Taste");
    card(ui, &p, |ui| {
        hotkey_picker(ui, ctx);
        let store = &mut ctx.store;
        divider(ui, &p);
        toggle_row(ui, &p, store, "handsFreeDoubleTap", true, "Doppeltipp: freihändig", "Zweimal kurz tippen startet, einmal tippen beendet.");
        divider(ui, &p);
        let cmd_help = format!("Text markieren, Taste + {} halten, „mach das förmlicher“ sagen. Braucht ein Sprachmodell.", os.command_modifier());
        toggle_row(ui, &p, store, "commandModeEnabled", true, "Command Mode", &cmd_help);
    });

    section(ui, &p, "Einfügen");
    let store = &mut ctx.store;
    card(ui, &p, |ui| {
        widgets::choice_row(ui, &p, store, "insertMethod", os.insert_methods(), "Methode", "„Tippen“ hilft bei Feldern, die kein Einfügen annehmen.");
        divider(ui, &p);
        toggle_row(ui, &p, store, "smartSpacing", true, "Leerzeichen automatisch ergänzen", "Zwischen zwei Diktaten im selben Feld.");
        if os == Os::Linux {
            divider(ui, &p);
            const SHORTCUTS: &[Choice] = &[
                Choice { value: "auto", label: "Automatisch" },
                Choice { value: "ctrl+v", label: "Strg+V" },
                Choice { value: "ctrl+shift+v", label: "Strg+Umschalt+V" },
                Choice { value: "shift+insert", label: "Umschalt+Einfg" },
            ];
            widgets::choice_row(ui, &p, store, "pasteShortcut", SHORTCUTS, "Tastenkürzel zum Einfügen", "Automatisch: Strg+Umschalt+V in Terminals, sonst Strg+V.");
        }
    });

    section(ui, &p, "Mikrofon");
    card(ui, &p, |ui| {
        mic_picker(ui, ctx);
        let store = &mut ctx.store;
        if os == Os::Mac {
            const KEEP_OPEN: &[Choice] = &[
                Choice { value: "0", label: "Aus" },
                Choice { value: "30", label: "30 Sekunden" },
                Choice { value: "120", label: "2 Minuten" },
                Choice { value: "600", label: "10 Minuten" },
                Choice { value: "-1", label: "Immer" },
            ];
            divider(ui, &p);
            let cur = store.int("keepMicOpenSeconds", 120).to_string();
            if let Some(v) = row(ui, &p, "Nach dem Diktat offen halten", "Nächstes Diktat ohne Verzögerung (AirPods & Co.).", |ui| {
                widgets::choice(ui, "keepMicOpenSeconds", &cur, KEEP_OPEN, 200.0)
            }) {
                store.set_int("keepMicOpenSeconds", v.parse().unwrap_or(120));
            }
            divider(ui, &p);
            toggle_row(ui, &p, store, "avoidBluetoothMic", false, "Bei Bluetooth-Kopfhörern das eingebaute Mikrofon nehmen", "Kein Umschalten der Kopfhörer, dafür nicht das Headset-Mikro.");
        }
    });

    section(ui, &p, "Darstellung & System");
    let store = &mut ctx.store;
    card(ui, &p, |ui| {
        toggle_row(ui, &p, store, "sounds", true, "Töne beim Start und Ende", "");
        divider(ui, &p);
        toggle_row(ui, &p, store, "showIdleBar", false, "Leiste auch im Ruhezustand zeigen", "");
        divider(ui, &p);
        toggle_row(ui, &p, store, "keepHistory", true, "Verlauf speichern", "Nur lokal auf diesem Gerät.");
        divider(ui, &p);
        toggle_row(ui, &p, store, "launchAtLogin", os != Os::Mac, "Bei Anmeldung starten", "");
        if os == Os::Linux {
            divider(ui, &p);
            toggle_row(ui, &p, store, "notifications", true, "Benachrichtigungen", "Bei Aufnahme und Ergebnis, wenn die Leiste nicht verfügbar ist.");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captured_key_respects_fixed_hotkeys() {
        let dir = std::env::temp_dir().join(format!("fluester-ui-capture-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut s = crate::store::Store::open(dir.join("settings.json"));
        s.set_int("customHotkeyCode", 105);
        s.set_str("customHotkeyName", "F13");
        // Feste Taste erkannt (mac: rechte Option) → nur hotkey, eigene Taste bleibt gespeichert
        apply_captured_key(&mut s, &json!({ "ok": true, "code": 61, "name": "Rechte Option", "hotkey": "rightOption" }));
        assert_eq!(s.str("hotkey", ""), "rightOption");
        assert_eq!(s.int("customHotkeyCode", -1), 105);
        // Eigene Taste (ohne oder mit hotkey=custom)
        apply_captured_key(&mut s, &json!({ "ok": true, "code": 0, "name": "A" }));
        assert_eq!((s.str("hotkey", ""), s.int("customHotkeyCode", -1), s.str("customHotkeyName", "")), ("custom".into(), 0, "A".into()));
        apply_captured_key(&mut s, &json!({ "ok": true, "code": 111, "name": "F12", "hotkey": "custom" }));
        assert_eq!(s.int("customHotkeyCode", -1), 111);
    }

    #[test]
    fn custom_key_is_only_offered_when_recorded() {
        let dir = std::env::temp_dir().join(format!("fluester-ui-eigene-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut s = crate::store::Store::open(dir.join("settings.json"));
        assert!(!has_custom_key(Os::Windows, &s));
        s.set_int("customHotkeyCode", 0); // schreibt die Windows-App als Standard
        assert!(!has_custom_key(Os::Windows, &s) && !has_custom_key(Os::Linux, &s));
        assert!(has_custom_key(Os::Mac, &s)); // Taste A
        s.set_int("customHotkeyCode", 124);
        assert!(has_custom_key(Os::Windows, &s));
    }

    #[test]
    fn missing_parts_are_named() {
        assert_eq!(model_missing("Small", true, None), None);
        assert_eq!(model_missing("Small", true, Some(0.5)), None);
        assert_eq!(model_missing("Small", false, None).unwrap(), "Whisper-Modell fehlt – unter „Erkennung“ „Small“ laden.");
        assert!(model_missing("Small", false, Some(0.426)).unwrap().contains("(43 %)"));
        assert_eq!(key_missing("Groq", Some("k")), None);
        assert_eq!(key_missing("Groq", None), None);
        assert!(key_missing("Groq", Some("")).unwrap().starts_with("API-Schlüssel für Groq fehlt"));
        assert_eq!(mic_blocked("Gesperrt: …"), "Mikrofon nicht bereit. Gesperrt: …");
    }

    #[test]
    fn hints_are_not_doubled() {
        let mut p = vec!["Mikrofon gesperrt – Windows-Einstellungen › Datenschutz › Mikrofon".to_string()];
        add_missing(&mut p, vec![model_missing("Small", false, None).unwrap(), mic_blocked("Gesperrt: …")]);
        assert_eq!(p.len(), 2);
        assert!(p[1].starts_with("Whisper-Modell fehlt"));
    }

    #[test]
    fn no_signal_is_not_called_quiet() {
        assert!(level_text(0.0).1.starts_with("Es kommt kein Ton an"));
        assert!(level_text(0.004).1.contains("Berechtigungen"));
        assert!(level_text(0.05).1.starts_with("Sehr leise"));
        assert_eq!(level_text(0.4).1, "Klingt gut.");
    }
}
