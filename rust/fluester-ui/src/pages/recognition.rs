//! Erkennung: Engine, Sprache, Whisper-Modelle (Download mit Fortschritt) bzw. Cloud-Anbieter.

use crate::app::Ctx;
use crate::net::{self, Job, Shared};
use crate::platform::{LANGUAGES, Os};
use crate::providers::{WHISPER, WhisperModel};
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

impl Downloads {
    /// Fortschritt eines laufenden Downloads (0…1).
    pub fn running(&self) -> Option<f32> {
        self.jobs.values().find_map(|(s, _)| match &*s.lock().unwrap() {
            Job::Running(f) => Some(*f),
            _ => None,
        })
    }

    /// Fertig geladenes Modell abholen.
    fn take_done(&mut self) -> Option<&'static str> {
        let id = self.jobs.iter().find(|(_, (s, _))| matches!(*s.lock().unwrap(), Job::Done(())))?.0;
        self.jobs.remove_entry(*id).map(|(id, _)| id)
    }

    /// Fenster geht zu: Downloads abbrechen und kurz warten, bis die angefangenen Dateien gelöscht sind.
    pub fn stop(&self) {
        for (_, cancel) in self.jobs.values() {
            cancel.store(true, Ordering::Relaxed);
        }
        let start = std::time::Instant::now();
        while self.running().is_some() && start.elapsed().as_millis() < 1000 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
}

/// Fertig geladen → gleich auswählen. Läuft in jedem Bild, auch wenn man inzwischen auf einer anderen Seite ist.
pub fn select_finished(ctx: &mut Ctx) {
    if let Some(id) = ctx.ui.downloads.take_done() {
        ctx.store.set_str(ctx.os.fields().whisper_model, id);
    }
}

/// Das eingestellte Whisper-Modell (unbekannt: das empfohlene, wie in den Apps).
pub fn selected_model(ctx: &Ctx) -> &'static WhisperModel {
    let id = ctx.store.str(ctx.os.fields().whisper_model, "");
    WHISPER.iter().find(|m| m.id == id).unwrap_or(&WHISPER[0])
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
                            delete_model(ctx, m, dir.join(m.file), true);
                        }
                        ui.label(RichText::new("Aktives Modell löschen?").color(theme::BAD));
                    } else if installed {
                        if ui.button(RichText::new(egui_phosphor::fill::TRASH).color(p.dim)).on_hover_text("Modell löschen").clicked() {
                            if selected == m.id {
                                ctx.ui.confirm_delete = Some(m.id);
                            } else {
                                delete_model(ctx, m, dir.join(m.file), false);
                            }
                        }
                        if selected == m.id {
                            ui.label(RichText::new(format!("{} Aktiv", egui_phosphor::fill::CHECK_CIRCLE)).color(theme::GOOD));
                        } else if ui.button("Verwenden").clicked() {
                            select = Some(m.id);
                        }
                    } else {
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
            // Unter der Zeile: Daneben ist für „Server nicht erreichbar: …“ kein Platz, „Laden“ läge sonst außerhalb des Fensters
            if let Some(Job::Failed(e)) = &job
                && e != net::CANCELLED
            {
                widgets::callout(ui, &p, widgets::Callout::Error, e);
            }
        }
    });
    if let Some(id) = select {
        ctx.store.set_str(key, id);
    }
    widgets::note(ui, &p, &format!("Ordner: {}", dir.display()));
}

/// Modell löschen. Das aktive (oder gesperrte) muss die App vorher entladen; ein anderes nicht – sonst wäre das nächste Diktat langsam.
fn delete_model(ctx: &mut Ctx, m: &'static WhisperModel, file: std::path::PathBuf, active: bool) {
    let os = ctx.os;
    let slot: Shared<()> = Default::default();
    ctx.ui.downloads.jobs.insert(m.id, (slot.clone(), Default::default()));
    std::thread::spawn(move || {
        if !active && std::fs::remove_file(&file).is_ok() {
            return;
        }
        let _ = crate::ipc::request(os, "unload-model", serde_json::json!({}));
        if let Err(e) = std::fs::remove_file(&file)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            *slot.lock().unwrap() = Job::Failed(format!("Löschen fehlgeschlagen: {e}"));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finished_downloads_are_collected_once() {
        let mut d = Downloads::default();
        let slot: Shared<()> = Default::default();
        *slot.lock().unwrap() = Job::Running(0.4);
        d.jobs.insert("small", (slot.clone(), Default::default()));
        assert_eq!((d.running(), d.take_done()), (Some(0.4), None));
        *slot.lock().unwrap() = Job::Done(());
        assert_eq!((d.running(), d.take_done()), (None, Some("small")));
        assert_eq!(d.take_done(), None);
    }

    #[test]
    fn stop_cancels_and_waits() {
        let mut d = Downloads::default();
        let slot: Shared<()> = Default::default();
        let cancel: Arc<AtomicBool> = Default::default();
        *slot.lock().unwrap() = Job::Running(0.1);
        d.jobs.insert("base", (slot.clone(), cancel.clone()));
        let t = std::thread::spawn(move || {
            while !cancel.load(Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            *slot.lock().unwrap() = Job::Failed("Abgebrochen".into());
        });
        d.stop();
        assert_eq!(d.running(), None);
        t.join().unwrap();
    }
}
