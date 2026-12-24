//! KI-Bereinigung: Regeln, Apple Intelligence (Mac) oder Sprachmodell; Regel-Schalter.

use crate::app::Ctx;
use crate::platform::Os;
use crate::widgets::{self, card, divider, section, toggle_row};
use egui::Ui;
#[allow(unused_imports)]
use crate::theme::Bold;

pub fn show(ui: &mut Ui, ctx: &mut Ctx) {
    let p = ctx.palette;
    let os = ctx.os;
    widgets::header(ui, &p, "KI-Bereinigung", "Füllwörter raus, Satzzeichen rein, Selbstkorrekturen übernehmen.");
    card(ui, &p, |ui| {
        widgets::choice_row(ui, &p, &mut ctx.store, "cleanup", os.cleanups(), "Bereinigung", "Regeln laufen immer; ein Sprachmodell formuliert zusätzlich sauber.");
    });
    let mode = ctx.store.str("cleanup", os.cleanups()[0].value);
    if mode == "llm" {
        section(ui, &p, "Sprachmodell");
        super::provider::show(ui, ctx, "cloudChat", false);
        widgets::note(
            ui,
            &p,
            "Claude, GPT, Gemini, Mistral, DeepSeek, Grok, hunderte weitere über OpenRouter – oder lokal mit Ollama bzw. LM Studio. Fällt die KI aus, gelten die Regeln.",
        );
    } else if mode == "appleIntelligence" && os == Os::Mac {
        widgets::callout(ui, &p, widgets::Callout::Info, "Apple Intelligence läuft auf dem Mac (macOS 26). Ist es nicht verfügbar, gelten die Regeln.");
    }

    try_it(ui, ctx);

    section(ui, &p, "Regeln");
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

/// „Ausprobieren“: Text durch die echte Bereinigung der App schicken (aktuelle Einstellungen).
pub fn try_it(ui: &mut Ui, ctx: &mut Ctx) {
    use crate::net::Job;
    use egui::RichText;
    let p = ctx.palette;
    section(ui, &p, "Bereinigung testen");
    let running = ctx.link.running();
    let state = ctx.ui.try_result.lock().unwrap().clone();
    card(ui, &p, |ui| {
        ui.add_space(8.0);
        ui.add(
            egui::TextEdit::multiline(&mut ctx.ui.try_text)
                .hint_text("z. B. „äh also ich wollte sagen dass wir uns morgen um drei nein um vier treffen“")
                .desired_rows(2)
                .desired_width(f32::INFINITY),
        );
        ui.horizontal(|ui| {
            let busy = matches!(state, Job::Running(_));
            let ready = running && !busy && !ctx.ui.try_text.trim().is_empty();
            if ui.add_enabled(ready, egui::Button::new("Bereinigen")).clicked() {
                // Erst speichern, damit die App die eben gewählten Einstellungen nutzt
                ctx.store.flush();
                let text = ctx.ui.try_text.clone();
                let os = ctx.os;
                crate::net::spawn(ui.ctx(), &ctx.ui.try_result, move || {
                    let _ = crate::ipc::request(os, "reload-settings", serde_json::json!({}));
                    crate::ipc::request(os, "try-cleanup", serde_json::json!({ "text": text })).map_err(String::from)
                });
            }
            if busy {
                ui.add(egui::Spinner::new());
            }
            if !running {
                ui.label(RichText::new("Braucht die laufende App.").small().color(p.dim));
            }
        });
        match &state {
            Job::Done(v) => {
                let text = v.get("text").and_then(serde_json::Value::as_str).unwrap_or("");
                let ai = v.get("usedAi").and_then(serde_json::Value::as_bool) == Some(true);
                ui.label(RichText::new(if ai { "Ergebnis (mit KI):" } else { "Ergebnis (Regeln):" }).small().color(p.dim));
                ui.label(RichText::new(text).bold());
                if let Some(w) = v.get("warning").and_then(serde_json::Value::as_str).filter(|w| !w.is_empty()) {
                    widgets::callout(ui, &p, widgets::Callout::Warn, w);
                }
            }
            Job::Failed(e) => {
                widgets::callout(ui, &p, widgets::Callout::Error, e);
            }
            _ => {}
        }
        ui.add_space(8.0);
    });
}
