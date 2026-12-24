//! Über Flüster: Version, Links. (Update suchen/installieren folgt über den Kanal zur App – PLAN.md.)

use crate::app::Ctx;
use crate::widgets::{self, card, divider, row};
use egui::Ui;

pub fn show(ui: &mut Ui, ctx: &mut Ctx) {
    let p = ctx.palette;
    widgets::header(ui, &p, "Über Flüster", "Diktieren in jeder App: halten, sprechen, loslassen.");
    card(ui, &p, |ui| {
        row(ui, &p, "Oberfläche", "", |ui| {
            ui.label(format!("{} · {}", env!("CARGO_PKG_VERSION"), ctx.os.name()));
        });
        divider(ui, &p);
        row(ui, &p, "Einstellungen", "", |ui| {
            ui.label(egui::RichText::new(ctx.store.path().display().to_string()).small());
        });
        divider(ui, &p);
        row(ui, &p, "Links", "", |ui| {
            ui.hyperlink_to("Hilfe", "https://github.com/KimJongUnNK/fluester#readme");
            ui.hyperlink_to("Neueste Version", "https://github.com/KimJongUnNK/fluester/releases/latest");
            ui.hyperlink_to("GitHub", "https://github.com/KimJongUnNK/fluester");
        });
    });
}
