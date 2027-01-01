//! Bausteine für alle Seiten: Abschnitt, Karte, Zeile (Titel + Hilfe links, Bedienelement rechts), Schalter,
//! Auswahl, Tasten-Kappe, Statuspunkt.

use crate::platform::Choice;
use crate::theme::{self, Palette};
use egui::{Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, Sense, Stroke, Ui, Vec2};
#[allow(unused_imports)]
use crate::theme::Bold;

/// Seitenkopf: großer Titel, darunter eine Zeile Erklärung.
pub fn header(ui: &mut Ui, p: &Palette, title: &str, subtitle: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(title).size(28.0).bold());
    if !subtitle.is_empty() {
        ui.add_space(2.0);
        ui.label(RichText::new(subtitle).color(p.dim));
    }
    ui.add_space(14.0);
}

/// Überschrift über einer Karte.
pub fn section(ui: &mut Ui, p: &Palette, title: &str) {
    ui.add_space(22.0);
    ui.label(RichText::new(title).size(15.0).bold().color(p.text));
    ui.add_space(8.0);
}

/// Karte mit feinem Rand; Inhalt untereinander, Zeilen durch Linien getrennt.
pub fn card<R>(ui: &mut Ui, p: &Palette, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(16, 4))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// Trennlinie zwischen Zeilen einer Karte.
pub fn divider(ui: &mut Ui, p: &Palette) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, p.border);
}

/// Zeile: Titel (+ Hilfe) links, Bedienelement rechts.
pub fn row<R>(ui: &mut Ui, p: &Palette, title: &str, help: &str, control: impl FnOnce(&mut Ui) -> R) -> R {
    ui.add_space(10.0);
    // Bedienelement rechts zuerst (nur so breit wie nötig, höchstens 300), Text links bekommt den Rest
    let top_left = ui.cursor().min;
    let total = ui.available_width();
    let max_right = (total * 0.5).clamp(140.0, 300.0);
    let right_rect = egui::Rect::from_min_max(
        egui::pos2(top_left.x + total - max_right, top_left.y),
        egui::pos2(top_left.x + total, top_left.y + 400.0),
    );
    let mut right = ui.new_child(egui::UiBuilder::new().max_rect(right_rect).layout(Layout::right_to_left(Align::Min)));
    let inner = control(&mut right);
    let used = right.min_rect();
    let left_w = (total - used.width() - 20.0).max(140.0);
    // Nur Titel (eine Zeile): mittig zum Bedienelement setzen
    let line = ui.text_style_height(&egui::TextStyle::Body);
    let dy = if help.is_empty() { ((used.height() - line) / 2.0).max(0.0) } else { 0.0 };
    let left_rect = egui::Rect::from_min_size(top_left + Vec2::new(0.0, dy), Vec2::new(left_w, 400.0));
    let mut left = ui.new_child(egui::UiBuilder::new().max_rect(left_rect).layout(Layout::top_down(Align::Min)));
    left.spacing_mut().item_spacing.y = 2.0;
    left.label(RichText::new(title).color(p.text));
    if !help.is_empty() {
        left.label(RichText::new(help).small().color(p.dim));
    }
    let h = (left.min_rect().height() + dy).max(used.height());
    ui.allocate_rect(egui::Rect::from_min_size(top_left, Vec2::new(total, h)), Sense::hover());
    ui.add_space(10.0);
    inner
}

/// Art eines Hinweises.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Callout {
    Info,
    Warn,
    Error,
}

/// Hinweisfläche: getönt, mit Symbol – für Warnungen und Fehler als eigener Absatz.
pub fn callout(ui: &mut Ui, p: &Palette, kind: Callout, text: &str) {
    let (color, icon) = match kind {
        Callout::Info => (theme::ACCENT_SOFT, egui_phosphor::fill::INFO),
        Callout::Warn => (theme::WARN, egui_phosphor::fill::WARNING),
        Callout::Error => (theme::BAD, egui_phosphor::fill::WARNING_CIRCLE),
    };
    let tint = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), if p.dark { 26 } else { 30 });
    let edge = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), if p.dark { 60 } else { 90 });
    // Text im Hellmodus dunkler als die Signalfarbe, sonst zu wenig Kontrast
    let text_color = if p.dark { p.text } else { Color32::from_rgb(60, 50, 30) };
    ui.add_space(4.0);
    Frame::new()
        .fill(tint)
        .stroke(Stroke::new(1.0, edge))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 9))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ui.label(RichText::new(icon).color(color).size(15.0));
                ui.add(egui::Label::new(RichText::new(text).color(text_color)).wrap());
            });
        });
    ui.add_space(4.0);
}

/// Schalter wie in den Systemeinstellungen. Liefert true bei Änderung.
pub fn toggle(ui: &mut Ui, on: &mut bool) -> bool {
    let size = Vec2::new(40.0, 22.0);
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(resp.id, *on);
    let bg = if *on { theme::ACCENT } else { ui.visuals().widgets.inactive.bg_stroke.color };
    let bg = Color32::from_rgba_unmultiplied(bg.r(), bg.g(), bg.b(), if *on { 255 } else { 200 });
    ui.painter().rect_filled(rect, CornerRadius::same(11), bg);
    let x = egui::lerp((rect.left() + 11.0)..=(rect.right() - 11.0), t);
    ui.painter().circle_filled(egui::pos2(x, rect.center().y), 8.5, Color32::WHITE);
    resp.changed()
}

/// Zeile mit Schalter für ein Feld in settings.json. Liefert den (neuen) Wert.
pub fn toggle_row(ui: &mut Ui, p: &Palette, store: &mut crate::store::Store, key: &str, default: bool, title: &str, help: &str) -> bool {
    let mut v = store.bool(key, default);
    if row(ui, p, title, help, |ui| toggle(ui, &mut v)) {
        store.set_bool(key, v);
    }
    v
}

/// Auswahlliste über festen Optionen. Unbekannter Wert (neuere App) wird angezeigt, aber nicht verändert.
pub fn choice(ui: &mut Ui, id: &str, current: &str, options: &[Choice], width: f32) -> Option<&'static str> {
    let pairs: Vec<(&str, &str)> = options.iter().map(|c| (c.value, c.label)).collect();
    let picked = choice_pairs(ui, id, current, &pairs, width)?;
    options.iter().find(|c| c.value == picked).map(|c| c.value)
}

/// Wie `choice`, aber mit Optionen, die erst zur Laufzeit feststehen (Mikrofone, eigene Taste …).
pub fn choice_pairs(ui: &mut Ui, id: &str, current: &str, options: &[(&str, &str)], width: f32) -> Option<String> {
    let shown = options.iter().find(|(v, _)| *v == current).map(|(_, l)| l.to_string()).unwrap_or_else(|| current.to_string());
    let mut picked = None;
    // Lange Namen („Mikrofonarray (Intel® Smart Sound …)“) kürzen, sonst schiebt sich die Liste über die Beschriftung links
    egui::ComboBox::from_id_salt(id).width(width).truncate().selected_text(shown).show_ui(ui, |ui| {
        for (v, l) in options {
            if ui.selectable_label(*v == current, *l).clicked() && *v != current {
                picked = Some(v.to_string());
            }
        }
    });
    picked
}

/// Zeile mit Auswahlliste für ein Feld in settings.json.
pub fn choice_row(ui: &mut Ui, p: &Palette, store: &mut crate::store::Store, key: &str, options: &[Choice], title: &str, help: &str) -> String {
    let pairs: Vec<(&str, &str)> = options.iter().map(|c| (c.value, c.label)).collect();
    choice_row_pairs(ui, p, store, key, &pairs, title, help)
}

pub fn choice_row_pairs(ui: &mut Ui, p: &Palette, store: &mut crate::store::Store, key: &str, options: &[(&str, &str)], title: &str, help: &str) -> String {
    let default = options.first().map(|(v, _)| *v).unwrap_or("");
    let current = store.str(key, default);
    if let Some(v) = row(ui, p, title, help, |ui| choice_pairs(ui, key, &current, options, 260.0)) {
        store.set_str(key, &v);
        return v;
    }
    current
}

/// Taste, gezeichnet wie auf der Tastatur.
pub fn key_cap(ui: &mut Ui, p: &Palette, text: &str) {
    Frame::new()
        .fill(if p.dark { Color32::from_rgb(52, 52, 60) } else { Color32::from_rgb(240, 240, 246) })
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).bold());
        });
}

/// Farbiger Punkt (grün = bereit, orange = Hinweis, rot = Problem).
pub fn status_dot(ui: &mut Ui, color: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 4.5, color);
}

/// Hauptknopf (gefüllt, Violett).
pub fn primary(ui: &mut Ui, text: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(text).color(Color32::WHITE).bold()).fill(theme::ACCENT).corner_radius(CornerRadius::same(8)))
}

/// Leiser Knopf für Aktionen in Listen (Kopieren, Löschen …): Symbol + Text, gedämpft, Rahmen erst beim Überfahren.
pub fn ghost(ui: &mut Ui, p: &Palette, icon: &str, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(format!("{icon} {text}")).size(13.0).color(p.dim))
            .frame_when_inactive(false)
            .corner_radius(CornerRadius::same(6)),
    )
}

/// Hinweis unter einer Karte.
pub fn note(ui: &mut Ui, p: &Palette, text: &str) {
    ui.add_space(2.0);
    ui.label(RichText::new(text).small().color(p.dim));
}
