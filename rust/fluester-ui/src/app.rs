//! Fenster: Seitenleiste mit Gruppen links, Seite rechts. Lädt Einstellungen und Verlauf, speichert verzögert.

use crate::history::History;
use crate::pages;
use crate::platform::{Os, Paths};
use crate::store::Store;
use crate::theme::{self, Palette};
use egui::{CornerRadius, Frame, Margin, RichText, Sense, Vec2};
#[allow(unused_imports)]
use crate::theme::Bold;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Recognition,
    Cleanup,
    Styles,
    Dictionary,
    Snippets,
    History,
    Permissions,
    About,
}

impl Page {
    pub const GROUPS: &'static [(&'static str, &'static [Page])] = &[
        ("Diktat", &[Page::General, Page::Recognition, Page::Cleanup, Page::Styles]),
        ("Persönlich", &[Page::Dictionary, Page::Snippets, Page::History]),
        ("System", &[Page::Permissions, Page::About]),
    ];

    pub fn title(self) -> &'static str {
        match self {
            Page::General => "Allgemein",
            Page::Recognition => "Erkennung",
            Page::Cleanup => "KI-Bereinigung",
            Page::Styles => "Stile",
            Page::Dictionary => "Wörterbuch",
            Page::Snippets => "Textbausteine",
            Page::History => "Verlauf",
            Page::Permissions => "Berechtigungen",
            Page::About => "Über Flüster",
        }
    }

    /// Symbol im Kästchen (Phosphor-Icons, auf allen Systemen gleich).
    fn glyph(self) -> &'static str {
        use egui_phosphor::fill as i;
        match self {
            Page::General => i::GEAR,
            Page::Recognition => i::MICROPHONE,
            Page::Cleanup => i::SPARKLE,
            Page::Styles => i::TEXT_AA,
            Page::Dictionary => i::BOOK_OPEN,
            Page::Snippets => i::TEXT_T,
            Page::History => i::CLOCK_COUNTER_CLOCKWISE,
            Page::Permissions => i::LOCK,
            Page::About => i::INFO,
        }
    }

    fn color(self) -> egui::Color32 {
        use egui::Color32 as C;
        match self {
            Page::General => C::from_rgb(142, 142, 147),
            Page::Recognition => C::from_rgb(10, 132, 255),
            Page::Cleanup => theme::ACCENT,
            Page::Styles => C::from_rgb(255, 149, 0),
            Page::Dictionary => C::from_rgb(162, 132, 94),
            Page::Snippets => C::from_rgb(48, 176, 199),
            Page::History => C::from_rgb(88, 86, 214),
            Page::Permissions => C::from_rgb(255, 59, 48),
            Page::About => C::from_rgb(142, 142, 147),
        }
    }

    /// Kennung für `--page` (Tray-Menü öffnet direkt eine Seite).
    pub fn from_id(id: &str) -> Option<Page> {
        Some(match id {
            "general" | "allgemein" => Page::General,
            "recognition" | "erkennung" => Page::Recognition,
            "cleanup" | "ai" | "ki" => Page::Cleanup,
            "styles" | "stile" => Page::Styles,
            "dictionary" | "woerterbuch" => Page::Dictionary,
            "snippets" | "textbausteine" => Page::Snippets,
            "history" | "verlauf" => Page::History,
            "permissions" | "rights" | "berechtigungen" => Page::Permissions,
            "about" | "ueber" => Page::About,
            _ => return None,
        })
    }
}

/// Alles, was die Seiten brauchen.
pub struct Ctx {
    pub os: Os,
    pub paths: Paths,
    pub store: Store,
    pub history: History,
    pub secrets: crate::secrets::Secrets,
    /// Verbindung zur Diktier-App (Status im Hintergrund)
    pub link: crate::ipc::Link,
    pub palette: Palette,
    /// Zustand einzelner Seiten (Eingabefelder, die erst beim Hinzufügen gespeichert werden …)
    pub ui: pages::UiState,
}

/// Was das Fenster zeigt: Einstellungen mit Seitenleiste oder die Einrichtung.
pub enum Mode {
    Settings(Page),
    Onboarding(crate::onboarding::Onboarding),
}

pub struct App {
    mode: Mode,
    ctx: Ctx,
    dark: Option<bool>,
    /// Stand von `store.saves`, für den die App schon `reload-settings` bekommen hat
    told_saves: u64,
    /// Erstes Bild gezeichnet → Fenster nach vorn (auf dem Mac startet die App uns als nackte Binärdatei)
    focused: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, mode: Mode) -> App {
        let os = Os::current();
        let paths = Paths::for_os(os);
        let mut fonts = egui::FontDefinitions::default();
        let semibold = crate::native::add_system_fonts(&mut fonts, os);
        theme::SEMIBOLD_ON.store(semibold, std::sync::atomic::Ordering::Relaxed);
        egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Fill);
        cc.egui_ctx.set_fonts(fonts);
        let dark = cc.egui_ctx.theme() == egui::Theme::Dark;
        let palette = Palette::for_os(dark, os);
        theme::apply(&cc.egui_ctx, palette);
        crate::native::style_window(cc, os, &palette);
        App {
            mode,
            told_saves: 0,
            focused: false,
            ctx: Ctx {
                os,
                store: Store::open(paths.settings.clone()),
                history: History::open(paths.history.clone()),
                secrets: crate::secrets::Secrets::new(os, &paths),
                link: crate::ipc::Link::start(os, &cc.egui_ctx),
                paths,
                palette,
                ui: pages::UiState::default(),
            },
            dark: Some(dark),
        }
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        let Mode::Settings(current) = &mut self.mode else { return };
        let p = self.ctx.palette;
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.label(RichText::new("Flüster").size(18.0).bold());
        });
        for (group, pages) in Page::GROUPS {
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(RichText::new(*group).small().bold().color(p.dim));
            });
            for page in pages.iter().copied() {
                let selected = *current == page;
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), Sense::click());
                if selected || resp.hovered() {
                    let fill = if selected { p.selected } else { p.selected.gamma_multiply(0.5) };
                    ui.painter().rect_filled(rect, CornerRadius::same(if self.ctx.os == Os::Windows { 4 } else { 8 }), fill);
                }
                if selected && self.ctx.os == Os::Windows {
                    let bar = egui::Rect::from_center_size(egui::pos2(rect.left() + 1.5, rect.center().y), Vec2::new(3.0, 16.0));
                    ui.painter().rect_filled(bar, CornerRadius::same(2), theme::ACCENT);
                }
                let tile = egui::Rect::from_center_size(egui::pos2(rect.left() + 20.0, rect.center().y), Vec2::splat(22.0));
                ui.painter().rect_filled(tile, CornerRadius::same(6), page.color());
                ui.painter().text(
                    tile.center(),
                    egui::Align2::CENTER_CENTER,
                    page.glyph(),
                    egui::FontId::proportional(13.0),
                    egui::Color32::WHITE,
                );
                ui.painter().text(
                    egui::pos2(rect.left() + 40.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    page.title(),
                    egui::FontId::proportional(14.0),
                    p.text,
                );
                if resp.clicked() {
                    *current = page;
                }
                resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            }
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // Hell/dunkel folgt dem System
        let dark = ctx.theme() == egui::Theme::Dark;
        if self.dark != Some(dark) {
            self.dark = Some(dark);
            self.ctx.palette = Palette::for_os(dark, self.ctx.os);
            theme::apply(&ctx, self.ctx.palette);
            crate::native::style_window(frame, self.ctx.os, &self.ctx.palette);
        }
        if self.ctx.store.tick() {
            ctx.request_repaint();
        }
        self.ctx.history.tick();
        // Gesammelte Änderungen und Änderungen der App erkennen, auch ohne Mausbewegung
        ctx.request_repaint_after(std::time::Duration::from_millis(if self.ctx.store.has_pending() { 100 } else { 1000 }));

        if !self.focused {
            self.focused = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        // Gespeichert → App sofort neu laden lassen (sie beobachtet die Datei auch selbst)
        if self.ctx.store.saves != self.told_saves {
            self.told_saves = self.ctx.store.saves;
            crate::ipc::fire(self.ctx.os, "reload-settings", serde_json::json!({}));
        }

        let p = self.ctx.palette;
        if let Mode::Onboarding(o) = &mut self.mode {
            o.ui(ui, &mut self.ctx);
            return;
        }
        egui::Panel::left("seitenleiste")
            .resizable(false)
            .exact_size(220.0)
            .frame(Frame::new().fill(p.sidebar).inner_margin(Margin::symmetric(10, 6)))
            .show(ui, |ui| self.sidebar(ui));
        let Mode::Settings(page) = self.mode else { return };
        egui::CentralPanel::default()
            .frame(Frame::new().fill(p.window).inner_margin(Margin::symmetric(32, 22)))
            .show(ui, |ui| {
                if let Some(problem) = self.ctx.store.problem.clone() {
                    ui.colored_label(theme::WARN, problem);
                }
                // Inhalt höchstens 760 breit, nie breiter als das Fenster
                // (12 px Platz für die Bildlaufleiste, sonst liegt sie auf dem Kartenrand)
                let w = (ui.available_width() - 12.0).min(760.0);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_max_width(w);
                    pages::show(page, ui, &mut self.ctx);
                    ui.add_space(24.0);
                });
            });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.ctx.store.flush();
    }
}
