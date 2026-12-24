//! Die Seiten der Einstellungen. Jede Seite liest und schreibt settings.json über `ctx.store`.

mod about;
mod dictionary;
mod general;
mod history;
mod snippets;

use crate::app::{Ctx, Page};
use crate::widgets;
use egui::Ui;

/// Zustand, der nur in der Oberfläche lebt (Eingaben vor dem Hinzufügen, Suche …).
#[derive(Default)]
pub struct UiState {
    pub sample: String,
    pub new_term: String,
    pub new_sounds: String,
    pub new_trigger: String,
    pub new_text: String,
    pub history_filter: String,
    pub confirm_clear: bool,
    pub copied: Option<(String, std::time::Instant)>,
}

pub fn show(page: Page, ui: &mut Ui, ctx: &mut Ctx) {
    match page {
        Page::General => general::show(ui, ctx),
        Page::Dictionary => dictionary::show(ui, ctx),
        Page::Snippets => snippets::show(ui, ctx),
        Page::History => history::show(ui, ctx),
        Page::About => about::show(ui, ctx),
        other => coming(ui, ctx, other),
    }
}

/// Seite, die noch gebaut wird (vor der Auslieferung ist keine mehr übrig – siehe rust/PLAN.md).
fn coming(ui: &mut Ui, ctx: &mut Ctx, page: Page) {
    let p = ctx.palette;
    widgets::header(ui, &p, page.title(), "Wird gerade in Rust neu gebaut.");
    widgets::card(ui, &p, |ui| {
        ui.add_space(8.0);
        ui.label("Diese Seite fehlt noch. Bis sie fertig ist, bleibt in Flüster das bisherige Einstellungsfenster.");
        ui.add_space(8.0);
    });
}
