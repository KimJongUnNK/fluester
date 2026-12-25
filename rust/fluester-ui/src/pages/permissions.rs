//! Berechtigungen: was Flüster vom System braucht, live von der App abgefragt (`permissions`), mit Knopf zum Öffnen.

use crate::app::Ctx;
use crate::ipc;
use crate::net::Job;
use crate::platform::Os;
use crate::theme;
use crate::widgets::{self, card, divider};
use egui::{RichText, Ui};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

/// Alle 2 s neu fragen, solange der Stand sichtbar ist. Liefert die letzte fertige Antwort.
fn refresh(ui: &Ui, ctx: &mut Ctx) -> Job<Value> {
    request(ui, ctx);
    let state = ctx.ui.perms.lock().unwrap().clone();
    if !matches!(state, Job::Running(_)) {
        ctx.ui.perms_seen = state;
    }
    ctx.ui.perms_seen.clone()
}

/// Meldet die App, dass das Mikrofon gesperrt ist? Liefert ihren Hinweis, was zu tun ist.
pub fn microphone_blocked(ui: &Ui, ctx: &mut Ctx) -> Option<String> {
    match refresh(ui, ctx) {
        Job::Done(v) if ctx.link.running() => blocked(&v, "microphone"),
        _ => None,
    }
}

fn blocked(answer: &Value, id: &str) -> Option<String> {
    let item = answer.get("items")?.as_array()?.iter().find(|i| i.get("id").and_then(Value::as_str) == Some(id))?;
    (item.get("ok").and_then(Value::as_bool) == Some(false)).then(|| item.get("help").and_then(Value::as_str).unwrap_or("").to_string())
}

fn request(ui: &Ui, ctx: &mut Ctx) {
    if !ctx.link.running() || ipc::busy(&ctx.ui.perms) {
        return;
    }
    if ctx.ui.perms_at.is_none_or(|t| t.elapsed() >= Duration::from_secs(2)) {
        ctx.ui.perms_at = Some(Instant::now());
        ipc::spawn(ui.ctx(), ctx.os, &ctx.ui.perms, "permissions", json!({}));
    }
    ui.ctx().request_repaint_after(Duration::from_millis(2000));
}

/// Was ohne laufende App angezeigt wird (je System, ohne Status).
fn offline_items(os: Os) -> &'static [(&'static str, &'static str)] {
    match os {
        Os::Mac => &[
            ("Mikrofon", "Zum Aufnehmen. macOS fragt beim ersten Diktat."),
            ("Bedienungshilfen", "Zum Einfügen des Textes in andere Apps."),
            ("Spracherkennung", "Für die Apple-Erkennung auf dem Mac."),
            ("Tastatur", "Damit die Diktat-Taste überall erkannt wird (Eingabeüberwachung)."),
        ],
        Os::Windows => &[("Mikrofon", "Einstellungen → Datenschutz → Mikrofon: Desktop-Apps zulassen.")],
        Os::Linux => &[
            ("Mikrofon", "PipeWire/PulseAudio – meist ohne Zutun."),
            ("Tastatur", "Lesezugriff auf /dev/input (Gruppe „input“) für die Diktat-Taste."),
            ("Tippen", "ydotool/wtype bzw. xdotool zum Einfügen."),
            ("Zwischenablage", "wl-clipboard bzw. xclip zum schnellen Einfügen."),
        ],
    }
}

/// Liste der Rechte mit Status und „Öffnen“. Gibt true zurück, wenn alles erteilt ist (oder unbekannt).
pub fn list(ui: &mut Ui, ctx: &mut Ctx) -> bool {
    let p = ctx.palette;
    let state = refresh(ui, ctx);
    let items: Vec<Value> = match &state {
        Job::Done(v) => v.get("items").and_then(Value::as_array).cloned().unwrap_or_default(),
        _ => Vec::new(),
    };
    let running = ctx.link.running();
    let mut all_ok = true;
    card(ui, &p, |ui| {
        if items.is_empty() {
            for (n, (name, help)) in offline_items(ctx.os).iter().enumerate() {
                if n > 0 {
                    divider(ui, &p);
                }
                widgets::row(ui, &p, name, help, |ui| {
                    ui.label(RichText::new(if running { "Prüfe …" } else { "unbekannt" }).color(p.dim));
                });
            }
            return;
        }
        for (n, it) in items.iter().enumerate() {
            if n > 0 {
                divider(ui, &p);
            }
            let id = it.get("id").and_then(Value::as_str).unwrap_or("").to_string();
            let name = it.get("name").and_then(Value::as_str).unwrap_or(&id).to_string();
            let help = it.get("help").and_then(Value::as_str).unwrap_or("").to_string();
            let ok = it.get("ok").and_then(Value::as_bool).unwrap_or(false);
            let can_open = it.get("canOpen").and_then(Value::as_bool).unwrap_or(false);
            let action = it.get("actionTitle").and_then(Value::as_str).filter(|a| !a.is_empty()).unwrap_or("Öffnen").to_string();
            all_ok &= ok;
            widgets::row(ui, &p, &name, &help, |ui| {
                if ok {
                    ui.label(RichText::new("Erteilt").color(theme::GOOD));
                    widgets::status_dot(ui, theme::GOOD);
                } else {
                    if can_open && ui.button(&action).clicked() {
                        // Linux (Tastatur/Tippen): Flüster startet dafür neu – kurz „läuft nicht“ ist normal
                        ipc::fire(ctx.os, "open-permission", json!({ "id": id }));
                        ctx.ui.perms_at = None;
                    }
                    ui.label(RichText::new("Fehlt").color(theme::BAD));
                    widgets::status_dot(ui, theme::BAD);
                }
            });
        }
    });
    if let Job::Failed(e) = &state {
        widgets::callout(ui, &p, widgets::Callout::Warn, e);
    }
    if !running {
        widgets::note(ui, &p, "Flüster läuft nicht – der Stand lässt sich nur mit laufender App prüfen.");
    }
    all_ok
}

pub fn show(ui: &mut Ui, ctx: &mut Ctx) {
    let p = ctx.palette;
    widgets::header(ui, &p, "Berechtigungen", "Was Flüster vom System braucht. Aktualisiert sich von selbst.");
    let ok = list(ui, ctx);
    if ctx.link.running() && ok && matches!(ctx.ui.perms_seen, Job::Done(_)) {
        widgets::note(ui, &p, "Alles erteilt – Flüster kann loslegen.");
    }
    if ctx.os == Os::Mac {
        widgets::note(ui, &p, "Nach einer Änderung in den Systemeinstellungen kann macOS einen Neustart von Flüster verlangen.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocked_microphone_is_found_in_the_answer() {
        let v = json!({ "ok": true, "items": [
            { "id": "microphone", "name": "Mikrofon", "ok": false, "help": "Gesperrt: …", "canOpen": true },
            { "id": "keyboard", "name": "Diktat-Taste", "ok": true, "help": "", "canOpen": false },
        ] });
        assert_eq!(blocked(&v, "microphone").as_deref(), Some("Gesperrt: …"));
        assert_eq!(blocked(&v, "keyboard"), None);
        assert_eq!(blocked(&v, "gibt-es-nicht"), None);
        assert_eq!(blocked(&json!({ "ok": true }), "microphone"), None);
    }
}
