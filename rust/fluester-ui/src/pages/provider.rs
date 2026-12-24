//! Anbieter-Editor (Erkennung in der Cloud, Sprachmodell für die Bereinigung): Anbieter, Server-Adresse, Modell mit
//! Vorschlägen und „Modelle laden“, API-Schlüssel, Verbindungstest.

use crate::app::Ctx;
use crate::net::{self, Job, Shared};
use crate::platform::Os;
use crate::providers;
use crate::theme;
use crate::widgets::{self, card, divider, row};
use egui::{RichText, Ui};
use serde_json::{Map, Value};

/// Laufzeit-Zustand je Editor (Erkennung / Bereinigung).
#[derive(Default)]
pub struct EditorState {
    pub key: String,
    pub key_for: String,
    pub models: Shared<Vec<String>>,
    pub test: Shared<String>,
}

/// Feldnamen im JSON: Swift `providerID`/`baseURL`, C# `providerId`/`baseUrl`.
fn names(os: Os) -> (&'static str, &'static str) {
    if os == Os::Mac { ("providerID", "baseURL") } else { ("providerId", "baseUrl") }
}

pub fn show(ui: &mut Ui, ctx: &mut Ctx, obj_key: &str, transcription: bool) {
    let p = ctx.palette;
    let (pid_k, url_k) = names(ctx.os);
    let mut cfg: Map<String, Value> = ctx.store.raw(obj_key).and_then(Value::as_object).cloned().unwrap_or_default();
    let get = |m: &Map<String, Value>, k: &str| m.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let mut pid = get(&cfg, pid_k);
    if pid.is_empty() {
        pid = "groq".into();
    }
    let preset = providers::by_id(&pid);
    let mut url = get(&cfg, url_k);
    let mut model = get(&cfg, "model");
    // Noch nichts gespeichert: Vorlage des Anbieters zeigen (die App nimmt dieselben Standardwerte)
    if preset.id != "custom" {
        if url.is_empty() {
            url = preset.base_url.to_string();
        }
        if model.is_empty() {
            model = if transcription { preset.transcription_model } else { preset.chat_model }.to_string();
        }
    }
    let mut changed = false;

    let st = if transcription { &mut ctx.ui.speech_editor } else { &mut ctx.ui.chat_editor };
    if st.key_for != pid {
        st.key = ctx.secrets.get(&pid);
        st.key_for = pid.clone();
        *st.models.lock().unwrap() = Job::Idle;
        *st.test.lock().unwrap() = Job::Idle;
    }

    card(ui, &p, |ui| {
        // Anbieter
        let options: Vec<(&str, &str)> = providers::for_kind(transcription).map(|p| (p.id, p.name)).collect();
        if let Some(new) = row(ui, &p, "Anbieter", "", |ui| widgets::choice_pairs(ui, &format!("{obj_key}-anbieter"), &pid, &options, 280.0)) {
            let np = providers::by_id(&new);
            pid = new;
            if np.id != "custom" {
                url = np.base_url.to_string();
                model = if transcription { np.transcription_model } else { np.chat_model }.to_string();
            }
            changed = true;
        }
        divider(ui, &p);
        row(ui, &p, "Server-Adresse", "", |ui| {
            if ui.add(egui::TextEdit::singleline(&mut url).hint_text("https://…/v1").desired_width(280.0)).changed() {
                changed = true;
            }
        });
        divider(ui, &p);
        // Modell: frei eintippen oder aus Vorschlägen/geladener Liste wählen
        let loaded = match &*st.models.lock().unwrap() {
            Job::Done(list) => Some(list.clone()),
            _ => None,
        };
        let suggestions = loaded.unwrap_or_else(|| providers::by_id(&pid).suggestions(transcription, &model));
        row(ui, &p, "Modell", "Eintippen oder aus der Liste wählen.", |ui| {
            egui::ComboBox::from_id_salt(format!("{obj_key}-modelle")).width(24.0).selected_text("").show_ui(ui, |ui| {
                for m in &suggestions {
                    if ui.selectable_label(*m == model, m).clicked() {
                        model = m.clone();
                        changed = true;
                    }
                }
            });
            if ui.add(egui::TextEdit::singleline(&mut model).desired_width(240.0)).changed() {
                changed = true;
            }
        });
        divider(ui, &p);
        let needs_key = providers::by_id(&pid).needs_key;
        let mut save_key = false;
        row(ui, &p, "API-Schlüssel", if needs_key { "Erforderlich." } else { "Optional." }, |ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut st.key).password(true).desired_width(280.0));
            if r.lost_focus() {
                save_key = true;
            }
        });
        if save_key
            && let Err(e) = ctx.secrets.set(&pid, &st.key) {
                *st.test.lock().unwrap() = Job::Failed(e);
            }
        divider(ui, &p);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let testing = matches!(*st.test.lock().unwrap(), Job::Running(_));
            let loading = matches!(*st.models.lock().unwrap(), Job::Running(_));
            if ui.add_enabled(!testing, egui::Button::new(if testing { "Teste …" } else { "Verbindung testen" })).clicked() {
                let _ = ctx.secrets.set(&pid, &st.key);
                let (u, k, m) = (url.clone(), st.key.trim().to_string(), model.clone());
                net::spawn(ui.ctx(), &st.test, move || if transcription { net::test_transcription(&u, &k, &m) } else { net::test_chat(&u, &k, &m) });
            }
            if ui.add_enabled(!loading, egui::Button::new(if loading { "Lade …" } else { "Modelle laden" })).clicked() {
                let _ = ctx.secrets.set(&pid, &st.key);
                let (u, k) = (url.clone(), st.key.trim().to_string());
                net::spawn(ui.ctx(), &st.models, move || net::list_models(&u, &k, transcription));
            }
            let key_url = providers::by_id(&pid).key_url;
            if !key_url.is_empty() {
                let arrow = egui_phosphor::fill::ARROW_SQUARE_OUT;
                ui.hyperlink_to(if needs_key { format!("Schlüssel holen {arrow}") } else { format!("Herunterladen {arrow}") }, key_url);
            }
        });
        match &*st.test.lock().unwrap() {
            Job::Done(m) => {
                ui.colored_label(theme::GOOD, m);
            }
            Job::Failed(e) => {
                widgets::callout(ui, &p, widgets::Callout::Error, e);
            }
            _ => {}
        }
        match &*st.models.lock().unwrap() {
            Job::Done(list) => {
                ui.label(RichText::new(format!("{} Modelle geladen – oben bei „Modell“ aufklappen", list.len())).small().color(p.dim));
            }
            Job::Failed(e) => {
                widgets::callout(ui, &p, widgets::Callout::Error, e);
            }
            _ => {}
        }
        ui.add_space(6.0);
    });

    if changed {
        cfg.insert(pid_k.into(), Value::String(pid));
        cfg.insert(url_k.into(), Value::String(url.trim().to_string()));
        cfg.insert("model".into(), Value::String(model.trim().to_string()));
        ctx.store.set(obj_key, Value::Object(cfg));
    }
}
