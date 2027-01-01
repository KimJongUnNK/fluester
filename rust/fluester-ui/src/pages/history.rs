//! Verlauf: Statistik oben, darunter die Diktate mit Kopieren und Löschen.

use crate::app::Ctx;
use crate::history::summary;
use crate::theme;
use crate::widgets::{self, card, divider, section};
use egui::{CornerRadius, Frame, Margin, RichText, Stroke, Ui};
#[allow(unused_imports)]
use crate::theme::Bold;

fn stat(ui: &mut Ui, p: &crate::theme::Palette, width: f32, value: String, label: &str) {
    Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width(width);
            ui.vertical(|ui| {
                ui.label(RichText::new(value).size(22.0).bold());
                ui.label(RichText::new(label).small().color(p.dim));
            });
        });
}

pub fn show(ui: &mut Ui, ctx: &mut Ctx) {
    let p = ctx.palette;
    widgets::header(ui, &p, "Verlauf", "Deine Diktate – nur lokal gespeichert.");
    if let Some(problem) = &ctx.history.problem {
        widgets::callout(ui, &p, widgets::Callout::Warn, problem);
    }

    let s = summary(&ctx.history.items, chrono::Local::now().date_naive());
    // Vier gleich breite Kacheln über die ganze Breite (Rahmen + Innenabstand je Kachel: 30 px)
    let w = ((ui.available_width() - 3.0 * 8.0) / 4.0 - 30.0).max(90.0);
    ui.horizontal(|ui| {
        stat(ui, &p, w, s.words.to_string(), "Wörter insgesamt");
        stat(ui, &p, w, s.today_words.to_string(), "Wörter heute");
        stat(ui, &p, w, if s.wpm > 0 { s.wpm.to_string() } else { "–".into() }, "Wörter pro Minute");
        stat(ui, &p, w, format!("{} min", s.minutes_saved), "gespart ggü. Tippen");
    });

    section(ui, &p, &format!("Diktate ({})", ctx.history.items.len()));
    ui.horizontal_wrapped(|ui| {
        ui.add(egui::TextEdit::singleline(&mut ctx.ui.history_filter).hint_text("Suchen …").desired_width(260.0));
        if !ctx.history.items.is_empty() {
            if ctx.ui.confirm_clear {
                ui.label(RichText::new("Wirklich alles löschen?").color(theme::BAD));
                if ui.button(RichText::new("Ja, löschen").color(theme::BAD)).clicked() {
                    ctx.history.clear();
                    ctx.ui.confirm_clear = false;
                }
                if ui.button("Abbrechen").clicked() {
                    ctx.ui.confirm_clear = false;
                }
            } else if ui.button("Alles löschen").clicked() {
                ctx.ui.confirm_clear = true;
            }
        }
    });
    ui.add_space(4.0);

    let filter = ctx.ui.history_filter.to_lowercase();
    let shown: Vec<_> = ctx
        .history
        .items
        .iter()
        .filter(|i| filter.is_empty() || i.text.to_lowercase().contains(&filter) || i.app.to_lowercase().contains(&filter))
        .take(300)
        .cloned()
        .collect();
    if shown.is_empty() {
        widgets::note(ui, &p, if ctx.history.items.is_empty() { "Noch keine Diktate." } else { "Nichts gefunden." });
        return;
    }
    let mut delete = None;
    let copied = ctx.ui.copied.as_ref().filter(|(_, t)| t.elapsed().as_secs() < 2).map(|(id, _)| id.clone());
    card(ui, &p, |ui| {
        for (n, item) in shown.iter().enumerate() {
            if n > 0 {
                divider(ui, &p);
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(item.when()).small().color(p.dim));
                if !item.app.is_empty() {
                    ui.label(RichText::new(format!("· {}", item.app)).small().color(p.dim));
                }
                if item.command {
                    ui.label(RichText::new("· Befehl").small().color(theme::ACCENT_SOFT));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::ghost(ui, &p, egui_phosphor::regular::TRASH, "Löschen").clicked() {
                        delete = Some(item.id.clone());
                    }
                    let (icon, label) = if copied.as_deref() == Some(item.id.as_str()) { (egui_phosphor::regular::CHECK, "Kopiert") } else { (egui_phosphor::regular::COPY, "Kopieren") };
                    if widgets::ghost(ui, &p, icon, label).clicked() {
                        ui.ctx().copy_text(item.text.clone());
                        ctx.ui.copied = Some((item.id.clone(), std::time::Instant::now()));
                    }
                });
            });
            ui.label(&item.text);
            ui.add_space(6.0);
        }
    });
    if shown.len() == 300 {
        widgets::note(ui, &p, "Die 300 neuesten Treffer – zum Eingrenzen oben suchen.");
    }
    if let Some(id) = delete {
        ctx.history.delete(&id);
    }
}
