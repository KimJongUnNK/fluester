//! KI-Bereinigung: Regeln, Apple Intelligence (Mac) oder Sprachmodell; Regel-Schalter.

use crate::app::Ctx;
use crate::platform::Os;
use crate::widgets::{self, card, divider, section, toggle_row};
use egui::Ui;

pub fn show(ui: &mut Ui, ctx: &mut Ctx) {
    let p = ctx.palette;
    let os = ctx.os;
    widgets::header(ui, &p, "KI-Bereinigung", "Füllwörter raus, Satzzeichen rein, Selbstkorrekturen übernehmen.");
    card(ui, &p, |ui| {
        widgets::choice_row(ui, &p, &mut ctx.store, "cleanup", os.cleanups(), "Bereinigung", "Regeln laufen immer; ein Sprachmodell formuliert zusätzlich sauber.");
    });
    let mode = ctx.store.str("cleanup", os.cleanups()[0].value);
    if mode == "llm" {
        section(ui, &p, "SPRACHMODELL");
        super::provider::show(ui, ctx, "cloudChat", false);
        widgets::note(
            ui,
            &p,
            "Claude, GPT, Gemini, Mistral, DeepSeek, Grok, hunderte weitere über OpenRouter – oder lokal mit Ollama bzw. LM Studio. Fällt die KI aus, gelten die Regeln.",
        );
    } else if mode == "appleIntelligence" && os == Os::Mac {
        widgets::note(ui, &p, "Apple Intelligence läuft auf dem Mac (macOS 26). Ist es nicht verfügbar, gelten die Regeln.");
    }

    section(ui, &p, "REGELN");
    card(ui, &p, |ui| {
        let s = &mut ctx.store;
        toggle_row(ui, &p, s, "removeFillers", true, "Füllwörter und Stotterer entfernen", "äh, ähm, um, uh …");
        divider(ui, &p);
        toggle_row(ui, &p, s, "applySelfCorrections", true, "Selbstkorrekturen übernehmen", "„um 3, ich meine um 4“ → „um 4“");
        divider(ui, &p);
        toggle_row(ui, &p, s, "formatLists", true, "Aufzählungen als Liste", "„erstens …, zweitens …“");
        divider(ui, &p);
        toggle_row(ui, &p, s, "spokenCommands", true, "Sprachbefehle", "„neue Zeile“, „neuer Absatz“");
        divider(ui, &p);
        toggle_row(ui, &p, s, "spokenPunctuation", false, "Gesprochene Satzzeichen", "„Komma“, „Punkt“, „Fragezeichen“");
    });
}
