//! Die Seiten der Einstellungen. Jede Seite liest und schreibt settings.json über `ctx.store`.

mod about;
pub mod cleanup;
mod dictionary;
pub mod general;
mod history;
pub mod permissions;
pub mod provider;
pub mod recognition;
mod snippets;
mod styles;

use crate::app::{Ctx, Page};
use crate::net::Shared;
use egui::Ui;
use serde_json::Value;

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
    pub new_override: String,
    pub speech_editor: provider::EditorState,
    pub chat_editor: provider::EditorState,
    pub downloads: recognition::Downloads,
    /// Antworten der App (Kanal, IPC.md)
    pub mics: Shared<Value>,
    pub mic_test: Shared<Value>,
    pub capture: Shared<Value>,
    pub try_text: String,
    pub try_result: Shared<Value>,
    pub perms: Shared<Value>,
    /// Letzte fertige Antwort auf `permissions` – während neu gefragt wird, bleibt sie stehen
    pub perms_seen: crate::net::Job<Value>,
    pub perms_at: Option<std::time::Instant>,
    pub update: Shared<Value>,
    pub install: Shared<Value>,
    /// Aktives Whisper-Modell, dessen Löschen gerade bestätigt werden soll
    pub confirm_delete: Option<&'static str>,
}

pub fn show(page: Page, ui: &mut Ui, ctx: &mut Ctx) {
    match page {
        Page::General => general::show(ui, ctx),
        Page::Recognition => recognition::show(ui, ctx),
        Page::Cleanup => cleanup::show(ui, ctx),
        Page::Styles => styles::show(ui, ctx),
        Page::Dictionary => dictionary::show(ui, ctx),
        Page::Snippets => snippets::show(ui, ctx),
        Page::History => history::show(ui, ctx),
        Page::Permissions => permissions::show(ui, ctx),
        Page::About => about::show(ui, ctx),
    }
}
