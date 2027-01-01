//! Wörterbuch: Namen und Fachbegriffe, die Flüster richtig schreiben soll – optional mit „klingt wie“.
//! Format wie in den Apps: `dictionary: [{ id, term, soundsLike: [] }]`.

use crate::app::Ctx;
use crate::widgets::{self, card, divider, section};
use egui::Ui;
use serde_json::{Value, json};

pub fn show(ui: &mut Ui, ctx: &mut Ctx) {
    let p = ctx.palette;
    widgets::header(ui, &p, "Wörterbuch", "Namen und Begriffe, die Flüster genau so schreiben soll.");

    section(ui, &p, "Neuer Eintrag");
    card(ui, &p, |ui| {
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut ctx.ui.new_term).hint_text("So schreiben, z. B. „Beeni“").desired_width(220.0));
            ui.add(egui::TextEdit::singleline(&mut ctx.ui.new_sounds).hint_text("klingt wie … (optional, mit Komma)").desired_width(260.0));
            let ready = !ctx.ui.new_term.trim().is_empty();
            if ui.add_enabled(ready, egui::Button::new("Hinzufügen")).clicked()
                || (ready && ui.input(|i| i.key_pressed(egui::Key::Enter)))
            {
                let sounds: Vec<String> =
                    ctx.ui.new_sounds.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                let mut list = ctx.store.list("dictionary");
                list.insert(0, json!({ "id": new_id(ctx.os), "term": ctx.ui.new_term.trim(), "soundsLike": sounds }));
                ctx.store.set_list("dictionary", list);
                ctx.ui.new_term.clear();
                ctx.ui.new_sounds.clear();
            }
        });
        ui.add_space(8.0);
    });

    let list = ctx.store.list("dictionary");
    section(ui, &p, &format!("Einträge ({})", list.len()));
    if list.is_empty() {
        widgets::note(ui, &p, "Noch leer. Tipp: deinen Namen, Firmennamen und Fachbegriffe eintragen.");
        return;
    }
    let mut remove = None;
    card(ui, &p, |ui| {
        for (i, e) in list.iter().enumerate() {
            if i > 0 {
                divider(ui, &p);
            }
            let term = e.get("term").and_then(Value::as_str).unwrap_or("");
            let sounds: Vec<&str> = e.get("soundsLike").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
            widgets::row(ui, &p, term, &if sounds.is_empty() { String::new() } else { format!("klingt wie: {}", sounds.join(", ")) }, |ui| {
                if widgets::ghost(ui, &p, egui_phosphor::regular::TRASH, "Entfernen").clicked() {
                    remove = Some(i);
                }
            });
        }
    });
    if let Some(i) = remove {
        let mut l = list;
        l.remove(i);
        ctx.store.set_list("dictionary", l);
    }
}

/// Neue ID im Format der jeweiligen App (Swift: GROSS, .NET: klein – beide lesen beides).
pub fn new_id(os: crate::platform::Os) -> String {
    let id = uuid::Uuid::new_v4().to_string();
    if os == crate::platform::Os::Mac { id.to_uppercase() } else { id }
}
