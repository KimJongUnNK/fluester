//! Textbausteine: Stichwort sagen → fertiger Text. Format: `snippets: [{ id, trigger, text }]`.

use crate::app::Ctx;
use crate::widgets::{self, card, divider, section};
use egui::{RichText, Ui};
use serde_json::{Value, json};

pub fn show(ui: &mut Ui, ctx: &mut Ctx) {
    let p = ctx.palette;
    widgets::header(ui, &p, "Textbausteine", "Ein Stichwort diktieren, Flüster setzt den ganzen Text ein – z. B. Adresse, Signatur, Links.");

    section(ui, &p, "NEUER BAUSTEIN");
    card(ui, &p, |ui| {
        ui.add_space(8.0);
        ui.add(egui::TextEdit::singleline(&mut ctx.ui.new_trigger).hint_text("Stichwort, z. B. „meine Adresse“").desired_width(f32::INFINITY));
        ui.add(
            egui::TextEdit::multiline(&mut ctx.ui.new_text)
                .hint_text("Text, der eingesetzt wird")
                .desired_rows(3)
                .desired_width(f32::INFINITY),
        );
        let ready = !ctx.ui.new_trigger.trim().is_empty() && !ctx.ui.new_text.trim().is_empty();
        if ui.add_enabled(ready, egui::Button::new("Hinzufügen")).clicked() {
            let mut list = ctx.store.list("snippets");
            list.insert(0, json!({ "id": super::dictionary::new_id(ctx.os), "trigger": ctx.ui.new_trigger.trim(), "text": ctx.ui.new_text.trim_end() }));
            ctx.store.set_list("snippets", list);
            ctx.ui.new_trigger.clear();
            ctx.ui.new_text.clear();
        }
        ui.add_space(8.0);
    });

    let mut list = ctx.store.list("snippets");
    section(ui, &p, &format!("BAUSTEINE ({})", list.len()));
    if list.is_empty() {
        widgets::note(ui, &p, "Noch keine Bausteine.");
        return;
    }
    let mut remove = None;
    let mut edited = false;
    card(ui, &p, |ui| {
        for (i, e) in list.iter_mut().enumerate() {
            if i > 0 {
                divider(ui, &p);
            }
            ui.add_space(6.0);
            let mut trigger = e.get("trigger").and_then(Value::as_str).unwrap_or("").to_string();
            let mut text = e.get("text").and_then(Value::as_str).unwrap_or("").to_string();
            ui.horizontal(|ui| {
                ui.label(RichText::new("„").color(p.dim));
                if ui.add(egui::TextEdit::singleline(&mut trigger).desired_width(ui.available_width() - 110.0)).changed() {
                    e["trigger"] = Value::String(trigger.clone());
                    edited = true;
                }
                if ui.button(RichText::new("Entfernen").color(p.dim)).clicked() {
                    remove = Some(i);
                }
            });
            if ui.add(egui::TextEdit::multiline(&mut text).desired_rows(2).desired_width(f32::INFINITY)).changed() {
                e["text"] = Value::String(text);
                edited = true;
            }
            ui.add_space(6.0);
        }
    });
    if let Some(i) = remove {
        list.remove(i);
        edited = true;
    }
    if edited {
        ctx.store.set_list("snippets", list);
    }
}
