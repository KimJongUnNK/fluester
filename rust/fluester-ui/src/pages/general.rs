//! Allgemein: Status, Diktat-Taste, Einfügen, Mikrofon, Darstellung & System.

use crate::app::Ctx;
use crate::platform::{Choice, Os};
use crate::theme;
use crate::widgets::{self, card, divider, row, section, toggle_row};
use egui::{RichText, Ui};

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

pub fn show(ui: &mut Ui, ctx: &mut Ctx) {
    let p = ctx.palette;
    let os = ctx.os;
    widgets::header(ui, &p, "Allgemein", "Taste halten, sprechen, loslassen – der Text landet dort, wo der Cursor steht.");

    // Auf einen Blick
    let key = hotkey_label(ctx);
    card(ui, &p, |ui| {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            widgets::status_dot(ui, theme::GOOD);
            ui.label(RichText::new("Bereit").strong());
            ui.add_space(8.0);
            widgets::key_cap(ui, &p, &key);
            ui.label(RichText::new("halten, sprechen, loslassen · 2× tippen = freihändig").color(p.dim));
        });
        ui.add_space(4.0);
        ui.add(
            egui::TextEdit::multiline(&mut ctx.ui.sample)
                .hint_text("Hier reinklicken und ausprobieren …")
                .desired_rows(2)
                .desired_width(f32::INFINITY),
        );
        ui.add_space(8.0);
    });

    // Taste
    section(ui, &p, "DIKTAT-TASTE");
    let store = &mut ctx.store;
    card(ui, &p, |ui| {
        let mut options: Vec<(&str, &str)> = os.hotkeys().iter().map(|c| (c.value, c.label)).collect();
        let custom_name = store.str("customHotkeyName", "");
        let custom_label = if custom_name.is_empty() { "Eigene Taste …".to_string() } else { format!("Eigene: {custom_name}") };
        if store.int("customHotkeyCode", -1) > 0 || store.str("hotkey", "") == "custom" {
            options.push(("custom", custom_label.as_str()));
        }
        let help = match os {
            Os::Mac => "Halten zum Sprechen. Fn/🌐 ist am bequemsten.",
            _ => "Halten zum Sprechen. Strg rechts stört beim Tippen am wenigsten.",
        };
        widgets::choice_row_pairs(ui, &p, store, "hotkey", &options, "Taste", help);
        divider(ui, &p);
        toggle_row(ui, &p, store, "handsFreeDoubleTap", true, "Doppeltipp: freihändig", "Zweimal kurz tippen startet, einmal tippen beendet.");
        divider(ui, &p);
        let cmd_help = format!("Text markieren, Taste + {} halten, „mach das förmlicher“ sagen. Braucht ein Sprachmodell.", os.command_modifier());
        toggle_row(ui, &p, store, "commandModeEnabled", true, "Command Mode", &cmd_help);
    });

    // Einfügen
    section(ui, &p, "EINFÜGEN");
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

    // Mikrofon (Auswahl der Geräte folgt mit der Geräteliste – siehe PLAN.md)
    section(ui, &p, "MIKROFON");
    card(ui, &p, |ui| {
        const KEEP_OPEN: &[Choice] = &[
            Choice { value: "0", label: "Aus" },
            Choice { value: "30", label: "30 Sekunden" },
            Choice { value: "120", label: "2 Minuten" },
            Choice { value: "600", label: "10 Minuten" },
            Choice { value: "-1", label: "Immer" },
        ];
        let name = store.str("microphoneName", "");
        row(ui, &p, "Eingang", "Fehlt das gewählte Mikrofon, nimmt Flüster den Systemstandard.", |ui| {
            ui.label(if name.is_empty() { "Systemstandard".to_string() } else { name.clone() });
        });
        if os == Os::Mac {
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

    // Darstellung & System
    section(ui, &p, "DARSTELLUNG & SYSTEM");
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
