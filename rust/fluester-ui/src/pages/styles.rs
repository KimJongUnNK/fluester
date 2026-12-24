//! Stile: wie der Text je nach App klingt. Gleiches JSON in Swift und C#:
//! `styles: { messages, email, work, code, other: "formal|casual|veryCasual|excited|raw", overrides: { app: kategorie } }`.

use crate::app::Ctx;
use crate::theme;
use crate::widgets::{self, card, divider, section};
use egui::{CornerRadius, RichText, Stroke, Ui};
use serde_json::{Map, Value};
#[allow(unused_imports)]
use crate::theme::Bold;

pub const STYLES: &[(&str, &str, &str)] = &[
    ("formal", "Formell", "Hallo Lisa, passt dir Donnerstag um 15 Uhr? Liebe Grüße"),
    ("casual", "Locker", "Hallo Lisa, passt dir Donnerstag um 15 Uhr"),
    ("veryCasual", "Sehr locker", "hallo lisa passt dir donnerstag um 15 uhr"),
    ("excited", "Begeistert", "Hallo Lisa! Passt dir Donnerstag um 15 Uhr?"),
    ("raw", "Wörtlich", "Genau wie gesprochen, nur Füllwörter weg"),
];

/// Kategorie, Name, Beispiel-Apps, Standardstil.
pub const CATEGORIES: &[(&str, &str, &str, &str)] = &[
    ("messages", "Private Nachrichten", "WhatsApp, Telegram, Signal, Instagram", "casual"),
    ("email", "E-Mail", "Outlook, Thunderbird, Gmail, Mail", "formal"),
    ("work", "Arbeits-Chats", "Slack, Teams, Discord, Notion, Linear", "casual"),
    ("code", "Code & Terminal", "VS Code, Cursor, Xcode, Terminal", "raw"),
    ("other", "Alle anderen Apps", "Notizen, Word, Browser …", "formal"),
];

fn styles(ctx: &Ctx) -> Map<String, Value> {
    ctx.store.raw("styles").and_then(Value::as_object).cloned().unwrap_or_default()
}

/// Auswahl-Chip: violett umrandet, wenn gewählt.
fn chip(ui: &mut Ui, p: &theme::Palette, selected: bool, text: &str) -> bool {
    let b = egui::Button::new(RichText::new(text).color(if selected { theme::ACCENT } else { p.text }))
        .fill(if selected { p.selected } else { p.field })
        .stroke(Stroke::new(1.0, if selected { theme::ACCENT } else { p.border }))
        .corner_radius(CornerRadius::same(14));
    ui.add(b).clicked()
}

pub fn show(ui: &mut Ui, ctx: &mut Ctx) {
    let p = ctx.palette;
    widgets::header(ui, &p, "Stile", "Wie dein Text je nach App klingt. Greift, wenn die KI-Bereinigung mit Sprachmodell läuft.");
    let mut s = styles(ctx);
    let mut changed = false;

    section(ui, &p, "Stil pro App-Art");
    card(ui, &p, |ui| {
        for (n, (cat, name, apps, default)) in CATEGORIES.iter().enumerate() {
            if n > 0 {
                divider(ui, &p);
            }
            ui.add_space(8.0);
            ui.label(RichText::new(*name).bold());
            ui.label(RichText::new(*apps).small().color(p.dim));
            let cur = s.get(*cat).and_then(Value::as_str).unwrap_or(default).to_string();
            ui.horizontal_wrapped(|ui| {
                for (v, label, _) in STYLES {
                    if chip(ui, &p, cur == *v, label) && cur != *v {
                        s.insert(cat.to_string(), Value::String(v.to_string()));
                        changed = true;
                    }
                }
            });
            let example = STYLES.iter().find(|(v, _, _)| *v == cur).map(|(_, _, e)| *e).unwrap_or("");
            ui.label(RichText::new(format!("„{example}“")).italics().color(p.dim));
            ui.add_space(8.0);
        }
    });

    // Eigene Zuordnungen: App → Kategorie
    section(ui, &p, "Eigene Zuordnungen");
    let mut overrides = s.get("overrides").and_then(Value::as_object).cloned().unwrap_or_default();
    let mut ov_changed = false;
    card(ui, &p, |ui| {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut ctx.ui.new_override).hint_text(match ctx.os {
                crate::platform::Os::Mac => "Bundle-ID, z. B. com.tinyspeck.slackmacgap",
                _ => "Programmname, z. B. slack",
            }).desired_width(320.0));
            let ready = !ctx.ui.new_override.trim().is_empty();
            if ui.add_enabled(ready, egui::Button::new("Hinzufügen")).clicked() {
                overrides.insert(ctx.ui.new_override.trim().to_string(), Value::String("work".into()));
                ctx.ui.new_override.clear();
                ov_changed = true;
            }
        });
        ui.add_space(4.0);
        let keys: Vec<String> = overrides.keys().cloned().collect();
        if keys.is_empty() {
            ui.label(RichText::new("Keine – Flüster erkennt die üblichen Apps selbst.").small().color(p.dim));
        }
        let cats: Vec<(&str, &str)> = CATEGORIES.iter().map(|(v, l, _, _)| (*v, *l)).collect();
        for k in keys {
            divider(ui, &p);
            let cur = overrides.get(&k).and_then(Value::as_str).unwrap_or("other").to_string();
            widgets::row(ui, &p, &k, "", |ui| {
                if widgets::ghost(ui, &p, egui_phosphor::regular::TRASH, "Entfernen").clicked() {
                    overrides.remove(&k);
                    ov_changed = true;
                }
                if let Some(v) = widgets::choice_pairs(ui, &format!("ov-{k}"), &cur, &cats, 190.0) {
                    overrides.insert(k.clone(), Value::String(v));
                    ov_changed = true;
                }
            });
        }
        ui.add_space(8.0);
    });
    if ov_changed {
        s.insert("overrides".into(), Value::Object(overrides));
        changed = true;
    }
    if changed {
        ctx.store.set("styles", Value::Object(s));
    }
}
