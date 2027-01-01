//! Anbieter-Editor (Erkennung in der Cloud, Sprachmodell für die Bereinigung): Anbieter, Server-Adresse, Modell mit
//! Vorschlägen und „Modelle laden“, API-Schlüssel, Verbindungstest.

use crate::app::Ctx;
use crate::net::{self, Job, Shared};
use crate::platform::Os;
use crate::providers;
use crate::secrets::Secrets;
use crate::theme;
use crate::widgets::{self, card, divider, row};
use egui::{RichText, Ui};
use serde_json::{Map, Value};

/// Laufzeit-Zustand je Editor (Erkennung / Bereinigung).
#[derive(Default)]
pub struct EditorState {
    pub key: String,
    /// Anbieter, zu dem `key` gehört; leer = (neu) laden
    pub key_for: String,
    /// Zuletzt geladener bzw. gespeicherter Schlüssel. None = ließ sich nicht lesen.
    pub saved: Option<String>,
    pub models: Shared<Vec<String>>,
    pub test: Shared<String>,
}

impl EditorState {
    /// Schlüssel des Anbieters holen, falls er noch nicht da ist.
    pub fn load_key(&mut self, secrets: &Secrets, provider: &str) {
        if self.key_for == provider {
            return;
        }
        self.saved = secrets.get(provider);
        self.key = self.saved.clone().unwrap_or_default();
        self.key_for = provider.to_string();
        // Neue Felder statt `Idle`: Eine noch laufende Anfrage schriebe ihr Ergebnis sonst unter den neuen Anbieter
        self.models = Default::default();
        self.test = Default::default();
    }

    /// Schlüssel speichern – nur wenn er hier geändert wurde. Ein leeres Feld, weil das Lesen nicht klappte, würde den
    /// gespeicherten sonst löschen. Ok(true) = geschrieben.
    pub fn save_key(&mut self, secrets: &Secrets) -> Result<bool, String> {
        let key = self.key.trim();
        if self.key_for.is_empty() || key == self.saved.as_deref().unwrap_or("") {
            return Ok(false);
        }
        secrets.set(&self.key_for, key)?;
        self.saved = Some(key.to_string());
        Ok(true)
    }
}

/// Schlüssel sichern; der andere Editor (Erkennung/Bereinigung) lädt ihn beim nächsten Anzeigen neu, statt mit seinem
/// alten Stand weiterzuarbeiten. false = nicht gespeichert, der Fehler steht im Editor.
fn store_key(st: &mut EditorState, other: &mut EditorState, secrets: &Secrets) -> bool {
    match st.save_key(secrets) {
        Ok(written) => {
            if written && other.key_for == st.key_for {
                other.key_for.clear();
            }
            true
        }
        Err(e) => {
            *st.test.lock().unwrap() = Job::Failed(e);
            false
        }
    }
}

/// Eingetippte Schlüssel beider Editoren sichern (Seite gewechselt, Fenster zu).
pub fn save_keys(ctx: &mut Ctx) {
    let (speech, chat) = (&mut ctx.ui.speech_editor, &mut ctx.ui.chat_editor);
    store_key(speech, chat, &ctx.secrets);
    store_key(chat, speech, &ctx.secrets);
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
    let mut url = get(&cfg, url_k);
    let mut model = get(&cfg, "model");
    let mut changed = false;
    let (url_id, model_id) = (egui::Id::unique((obj_key, "adresse")), egui::Id::unique((obj_key, "modell")));
    // Leer: Vorlage des Anbieters nehmen – aber nicht, während man das Feld gerade leert, um etwas anderes einzutippen.
    // Fehlt das Feld in der Datei, nimmt die App dieselben Standardwerte; steht es leer drin, muss die Vorlage hinein.
    let fill = |ui: &Ui, cfg: &Map<String, Value>, pid: &str, url: &mut String, model: &mut String| {
        let preset = providers::by_id(pid);
        let mut changed = false;
        if preset.id != "custom" {
            let default_model = if transcription { preset.transcription_model } else { preset.chat_model };
            for (key, id, value, default) in [(url_k, url_id, url, preset.base_url), ("model", model_id, model, default_model)] {
                if value.trim().is_empty() && !ui.memory(|m| m.has_focus(id)) {
                    *value = default.to_string();
                    changed |= cfg.contains_key(key);
                }
            }
        }
        changed
    };
    changed |= fill(ui, &cfg, &pid, &mut url, &mut model);

    let (st, other) = if transcription { (&mut ctx.ui.speech_editor, &mut ctx.ui.chat_editor) } else { (&mut ctx.ui.chat_editor, &mut ctx.ui.speech_editor) };
    st.load_key(&ctx.secrets, &pid);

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
            if ui.add(egui::TextEdit::singleline(&mut url).id(url_id).hint_text("https://…/v1").desired_width(280.0)).changed() {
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
            if ui.add(egui::TextEdit::singleline(&mut model).id(model_id).desired_width(240.0)).changed() {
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
        if save_key {
            store_key(st, other, &ctx.secrets);
        }
        divider(ui, &p);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let testing = matches!(*st.test.lock().unwrap(), Job::Running(_));
            let loading = matches!(*st.models.lock().unwrap(), Job::Running(_));
            if ui.add_enabled(!testing, egui::Button::new(if testing { "Teste …" } else { "Verbindung testen" })).clicked() && store_key(st, other, &ctx.secrets) {
                let (u, k, m) = (url.clone(), st.key.trim().to_string(), model.clone());
                net::spawn(ui.ctx(), &st.test, move || if transcription { net::test_transcription(&u, &k, &m) } else { net::test_chat(&u, &k, &m) });
            }
            if ui.add_enabled(!loading, egui::Button::new(if loading { "Lade …" } else { "Modelle laden" })).clicked() && store_key(st, other, &ctx.secrets) {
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

    // Noch einmal: Das Feld kann eben erst den Fokus verloren haben – und gleich ist vielleicht eine andere Seite dran
    changed |= fill(ui, &cfg, &pid, &mut url, &mut model);
    if changed {
        cfg.insert(pid_k.into(), Value::String(pid));
        cfg.insert(url_k.into(), Value::String(url.trim().to_string()));
        cfg.insert("model".into(), Value::String(model.trim().to_string()));
        ctx.store.set(obj_key, Value::Object(cfg));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::Paths;

    /// Schlüsselspeicher in einem eigenen Ordner (Linux-Format: JSON-Datei, ohne laufende App).
    fn secrets(name: &str) -> (Secrets, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("fluester-ui-editor-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("keys.json");
        let paths = Paths { settings: dir.join("s.json"), history: dir.join("h.json"), keys: Some(file.clone()), models: dir.join("m") };
        (Secrets::new(Os::Linux, &paths), file)
    }

    #[test]
    fn stale_editor_does_not_overwrite_the_new_key() {
        let (secrets, _) = secrets("zwei");
        let (mut speech, mut chat) = (EditorState::default(), EditorState::default());
        chat.load_key(&secrets, "groq"); // Seite „KI-Bereinigung“ zuerst offen: noch kein Schlüssel
        speech.load_key(&secrets, "groq");
        speech.key = " neu ".into();
        assert!(store_key(&mut speech, &mut chat, &secrets));
        // Zurück auf „KI-Bereinigung“, „Verbindung testen“
        chat.load_key(&secrets, "groq");
        assert_eq!(chat.key, "neu");
        assert!(store_key(&mut chat, &mut speech, &secrets));
        assert_eq!(secrets.get("groq").as_deref(), Some("neu"));
        // Selbst geleert = löschen
        chat.key.clear();
        assert!(store_key(&mut chat, &mut speech, &secrets));
        assert_eq!(secrets.get("groq").as_deref(), Some(""));
    }

    #[test]
    fn unreadable_key_is_not_deleted_by_an_empty_field() {
        let (secrets, file) = secrets("unlesbar");
        std::fs::write(&file, "gerade nicht lesbar").unwrap();
        let mut st = EditorState::default();
        st.load_key(&secrets, "groq");
        assert_eq!((st.key.as_str(), st.saved.clone()), ("", None));
        assert_eq!(st.save_key(&secrets), Ok(false));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "gerade nicht lesbar");
    }

    #[test]
    fn late_results_do_not_reach_the_next_provider() {
        let (secrets, _) = secrets("wechsel");
        let mut st = EditorState::default();
        st.load_key(&secrets, "groq");
        let running = st.test.clone();
        *running.lock().unwrap() = Job::Running(0.0);
        st.load_key(&secrets, "openai");
        *running.lock().unwrap() = Job::Done("Verbindung steht".into());
        assert_eq!(*st.test.lock().unwrap(), Job::Idle);
    }
}
