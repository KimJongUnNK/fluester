//! Über Flüster: Versionen, Update prüfen und installieren (über die App), Links.

use crate::app::Ctx;
use crate::ipc;
use crate::net::Job;
use crate::theme;
use crate::widgets::{self, card, divider, row};
use egui::{RichText, Ui};
use serde_json::{Value, json};

pub fn show(ui: &mut Ui, ctx: &mut Ctx) {
    let p = ctx.palette;
    widgets::header(ui, &p, "Über Flüster", "Diktieren in jeder App: halten, sprechen, loslassen.");
    let link = ctx.link.get();
    let running = link.running == Some(true);
    card(ui, &p, |ui| {
        row(ui, &p, "Flüster", "", |ui| {
            ui.label(match (running, link.app_version()) {
                (true, Some(v)) => format!("{v} · {}", ctx.os.name()),
                (true, None) => format!("läuft · {}", ctx.os.name()),
                _ => "läuft nicht".into(),
            });
        });
        divider(ui, &p);
        row(ui, &p, "Oberfläche", "", |ui| {
            ui.label(env!("CARGO_PKG_VERSION"));
        });
        divider(ui, &p);
        let update = ctx.ui.update.lock().unwrap().clone();
        let install = ctx.ui.install.lock().unwrap().clone();
        row(ui, &p, "Updates", "Ersetzt die installierte Version, Einstellungen bleiben.", |ui| {
            if matches!(install, Job::Running(_)) {
                ui.add(egui::Spinner::new());
                ui.label("Lädt und installiert …");
                return;
            }
            if let Job::Done(v) = &update
                && v.get("available").and_then(Value::as_bool) == Some(true) && widgets::primary(ui, "Jetzt installieren").clicked() {
                    let os = ctx.os;
                    // Die App ersetzt sich und beendet ggf. die Verbindung (Windows sogar diese Oberfläche) –
                    // eine abgerissene Antwort heißt hier „Update läuft“, kein Fehler.
                    crate::net::spawn(ui.ctx(), &ctx.ui.install, move || match ipc::request(os, "install-update", json!({})) {
                        Ok(v) => Ok(v),
                        Err(ipc::Error::Broken(_)) => Ok(json!({})),
                        Err(e) => Err(e.to_string()),
                    });
                }
            if matches!(update, Job::Running(_)) {
                ui.add(egui::Spinner::new());
            } else if ui.add_enabled(running, egui::Button::new("Nach Updates suchen")).clicked() {
                ipc::spawn(ui.ctx(), ctx.os, &ctx.ui.update, "check-update", json!({}));
            }
        });
        match &update {
            Job::Done(v) => {
                let latest = v.get("latest").and_then(Value::as_str).unwrap_or("");
                if v.get("available").and_then(Value::as_bool) == Some(true) {
                    ui.colored_label(theme::ACCENT_SOFT, format!("Version {latest} ist verfügbar."));
                    if let Some(notes) = v.get("notes").and_then(Value::as_str).filter(|n| !n.trim().is_empty()) {
                        ui.label(RichText::new(notes).small().color(p.dim));
                    }
                } else {
                    ui.colored_label(theme::GOOD, "Flüster ist aktuell.");
                }
            }
            Job::Failed(e) => {
                widgets::callout(ui, &p, widgets::Callout::Error, e);
            }
            _ => {}
        }
        match &install {
            Job::Done(v) => {
                let version = v.get("version").and_then(Value::as_str).map(|v| format!(" auf {v}")).unwrap_or_default();
                ui.colored_label(theme::GOOD, format!("Update{version} gestartet – Flüster startet gleich neu."));
            }
            Job::Failed(e) => {
                widgets::callout(ui, &p, widgets::Callout::Error, e);
            }
            _ => {}
        }
        if !running {
            ui.label(RichText::new("Updates laufen über die App – Flüster starten.").small().color(p.dim));
        }
        divider(ui, &p);
        row(ui, &p, "Einstellungen", "", |ui| {
            let path = ctx.store.path().display().to_string();
            ui.add(egui::Label::new(RichText::new(&path).small()).truncate()).on_hover_text(path);
        });
        divider(ui, &p);
        row(ui, &p, "Links", "", |ui| {
            // rechts beginnend: erscheint als „Hilfe · Neueste Version · GitHub“
            ui.hyperlink_to("GitHub", "https://github.com/KimJongUnNK/fluester");
            ui.hyperlink_to("Neueste Version", "https://github.com/KimJongUnNK/fluester/releases/latest");
            ui.hyperlink_to("Hilfe", "https://github.com/KimJongUnNK/fluester#readme");
        });
        ui.add_space(4.0);
    });
}
