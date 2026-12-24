//! Erkennung: Engine, Sprache, Whisper-Modelle (Download mit Fortschritt) bzw. Cloud-Anbieter.

use crate::app::Ctx;
use crate::net::{self, Job, Shared};
use crate::platform::{LANGUAGES, Os};
use crate::providers::WHISPER;
use crate::theme;
use crate::widgets::{self, card, divider, section, toggle_row};
use egui::{RichText, Ui};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Laufende Downloads je Modell-ID.
#[derive(Default)]
pub struct Downloads {
    pub jobs: HashMap<&'static str, (Shared<()>, Arc<AtomicBool>)>,
}

pub fn show(ui: &mut Ui, ctx: &mut Ctx) {
    let p = ctx.palette;
    let os = ctx.os;
    widgets::header(ui, &p, "Erkennung", "Wie aus Sprache Text wird.");

    card(ui, &p, |ui| {
        widgets::choice_row(ui, &p, &mut ctx.store, "engine", os.engines(), "Erkennung", "");
        divider(ui, &p);
        widgets::choice_row(ui, &p, &mut ctx.store, "language", LANGUAGES, "Sprache", "„Automatisch“ erkennt Deutsch, Englisch & Co. selbst.");
        if os == Os::Windows {
            divider(ui, &p);
            toggle_row(ui, &p, &mut ctx.store, "useGpu", true, "Grafikkarte nutzen", "Deutlich schneller; fällt bei Problemen von selbst auf den Prozessor zurück.");
        }
    });

    let engine = ctx.store.str("engine", os.engines()[0].value);
    match engine.as_str() {
        "apple" => {
            section(ui, &p, "Apple");
            card(ui, &p, |ui| {
                ui.add_space(8.0);
                ui.label("Läuft auf dem Mac, kostenlos und offline. Beim ersten Mal lädt macOS das Sprachpaket.");
                ui.add_space(8.0);
            });
        }
        "whisperLocal" => whisper(ui, ctx),
        _ => {
            section(ui, &p, "Anbieter");
            super::provider::show(ui, ctx, "cloudTranscription", true);
        }
    }
}

pub fn whisper(ui: &mut Ui, ctx: &mut Ctx) {
    let p = ctx.palette;
    let key = ctx.os.fields().whisper_model;
    section(ui, &p, "Whisper-Modelle");
    if ctx.os == Os::Mac {
        widgets::note(ui, &p, "Braucht whisper.cpp: im Terminal „brew install whisper-cpp“.");
    }
    let selected = ctx.store.str(key, "turbo-q5");
    let dir = ctx.paths.models.clone();
    let mut select = None;
    card(ui, &p, |ui| {
        for (n, m) in WHISPER.iter().enumerate() {
            if n > 0 {
                divider(ui, &p);
            }
            let installed = net::model_installed(&dir, m.file);
            let job = ctx.ui.downloads.jobs.get(m.id).map(|(s, _)| s.lock().unwrap().clone());
            // Fertig geladen → gleich auswählen
            if let Some(Job::Done(())) = job {
                ctx.ui.downloads.jobs.remove(m.id);
                select = Some(m.id);
            }
            let help = format!("{} · {} MB", m.note, m.size_mb);
            widgets::row(ui, &p, m.name, &help, |ui| match &job {
                Some(Job::Running(f)) => {
                    if ui.button("Abbrechen").clicked()
                        && let Some((_, c)) = ctx.ui.downloads.jobs.get(m.id) {
                            c.store(true, Ordering::Relaxed);
                        }
                    ui.add(egui::ProgressBar::new(*f).desired_width(140.0).show_percentage());
                }
                _ => {
                    if installed && ctx.ui.confirm_delete == Some(m.id) {
                        if ui.button("Abbrechen").clicked() {
                            ctx.ui.confirm_delete = None;
                        }
                        if ui.button(RichText::new("Löschen").color(theme::BAD)).clicked() {
                            ctx.ui.confirm_delete = None;
                            delete_model(ctx.os, dir.join(m.file));
                        }
                        ui.label(RichText::new("Aktives Modell löschen?").color(theme::BAD));
                    } else if installed {
                        if ui.button(RichText::new(egui_phosphor::fill::TRASH).color(p.dim)).on_hover_text("Modell löschen").clicked() {
                            if selected == m.id {
                                ctx.ui.confirm_delete = Some(m.id);
                            } else {
                                delete_model(ctx.os, dir.join(m.file));
                            }
                        }
                        if selected == m.id {
                            ui.label(RichText::new(format!("{} Aktiv", egui_phosphor::fill::CHECK_CIRCLE)).color(theme::GOOD));
                        } else if ui.button("Verwenden").clicked() {
                            select = Some(m.id);
                        }
                    } else {
                        if let Some(Job::Failed(e)) = &job {
                            ui.colored_label(theme::BAD, e);
                        }
                        if ui.button("Laden").clicked() {
                            let slot: Shared<()> = Default::default();
                            let cancel = Arc::new(AtomicBool::new(false));
                            *slot.lock().unwrap() = Job::Running(0.0);
                            ctx.ui.downloads.jobs.insert(m.id, (slot.clone(), cancel.clone()));
                            let (url, dest, size, uictx) = (m.url(), dir.join(m.file), m.size_mb * 1_000_000, ui.ctx().clone());
                            std::thread::spawn(move || {
                                let r = net::download(&url, dest, size, slot.clone(), cancel, uictx.clone());
                                *slot.lock().unwrap() = match r {
                                    Ok(()) => Job::Done(()),
                                    Err(e) => Job::Failed(e),
                                };
                                uictx.request_repaint();
                            });
                        }
                    }
                }
            });
        }
    });
    if let Some(id) = select {
        ctx.store.set_str(key, id);
    }
    widgets::note(ui, &p, &format!("Ordner: {}", dir.display()));
}

/// Modell löschen: erst die App das Modell entladen lassen (sonst ist die Datei unter Windows gesperrt), dann weg damit.
fn delete_model(os: crate::platform::Os, file: std::path::PathBuf) {
    std::thread::spawn(move || {
        let _ = crate::ipc::request(os, "unload-model", serde_json::json!({}));
        let _ = std::fs::remove_file(&file);
    });
}
