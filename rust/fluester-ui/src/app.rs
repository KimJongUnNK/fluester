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

    /// Symbol in der Seitenleiste (Phosphor; gleiche Zeichen in allen Varianten).
    fn glyph(self) -> &'static str {
        use egui_phosphor::fill as i;
        match self {
            Page::General => i::SLIDERS_HORIZONTAL,
            Page::Recognition => i::MICROPHONE,
            Page::Cleanup => i::SPARKLE,
            Page::Styles => i::TEXT_AA,
            Page::Dictionary => i::BOOK_OPEN,
            Page::Snippets => i::CLIPBOARD_TEXT,
            Page::History => i::CLOCK_COUNTER_CLOCKWISE,
            Page::Permissions => i::SHIELD_CHECK,
            Page::About => i::INFO,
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
    /// Zuletzt gezeigte Seite – beim Wechsel werden eingetippte Schlüssel gesichert
    shown: Option<Page>,
    /// Fenster sollte zugehen, aber ein Modell lädt noch: nachfragen
    ask_close: bool,
    /// „Trotzdem schließen“ gewählt
    close_anyway: bool,
    /// Erstes Bild gezeichnet → Fenster nach vorn (auf dem Mac startet die App uns als nackte Binärdatei)
    focused: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, mode: Mode) -> App {
        let os = Os::current();
        let paths = Paths::for_os(os);
        let mut fonts = egui::FontDefinitions::default();
        // Erst Symbole (landen in den Rückfällen), dann die UI-Schrift davor – auch die halbfette Familie kennt so die Symbole
        egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Fill);
        // Feine Strich-Variante für die Seitenleiste (gewählter Eintrag: gefüllt)
        egui_phosphor::add_font_bytes_as_family(&mut fonts, "phosphor-regular", egui_phosphor::Variant::Regular.font_bytes());
        let semibold = crate::native::add_system_fonts(&mut fonts, os);
        theme::SEMIBOLD_ON.store(semibold, std::sync::atomic::Ordering::Relaxed);
        cc.egui_ctx.set_fonts(fonts);
        // Zum Testen: FLUESTER_UI_THEME=light|dark erzwingt ein Erscheinungsbild
        match std::env::var("FLUESTER_UI_THEME").as_deref() {
            Ok("light") => cc.egui_ctx.set_theme(egui::Theme::Light),
            Ok("dark") => cc.egui_ctx.set_theme(egui::Theme::Dark),
            _ => {}
        }
        let dark = cc.egui_ctx.theme() == egui::Theme::Dark;
        let palette = Palette::for_os(dark, os);
        theme::apply(&cc.egui_ctx, palette);
        crate::native::style_window(cc, os, &palette);
        crate::native::place_window(cc);
        App {
            mode,
            told_saves: 0,
            shown: None,
            ask_close: false,
            close_anyway: false,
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
        let windows = self.ctx.os == Os::Windows;
        ui.add_space(16.0);
        // Marke: kleines violettes Quadrat mit Wellenform, daneben der Name
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            let (r, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
            ui.painter().rect_filled(r, CornerRadius::same(7), theme::ACCENT);
            ui.painter().text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                egui_phosphor::fill::WAVEFORM,
                egui::FontId::new(15.0, egui::FontFamily::Name("phosphor".into())),
                egui::Color32::WHITE,
            );
            ui.add_space(4.0);
            ui.label(RichText::new("Flüster").size(16.0).bold());
        });
        ui.add_space(6.0);
        for (group, pages) in Page::GROUPS {
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                ui.label(RichText::new(*group).size(12.0).color(p.dim));
            });
            ui.add_space(2.0);
            for page in pages.iter().copied() {
                let selected = *current == page;
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), Sense::click());
                if selected || resp.hovered() {
                    let fill = if selected { p.selected } else { p.selected.gamma_multiply(0.55) };
                    ui.painter().rect_filled(rect, CornerRadius::same(if windows { 4 } else { 7 }), fill);
                }
                if selected && windows {
                    let bar = egui::Rect::from_center_size(egui::pos2(rect.left() + 1.5, rect.center().y), Vec2::new(3.0, 16.0));
                    ui.painter().rect_filled(bar, CornerRadius::same(2), theme::ACCENT);
                }
                // Gewählt: gefülltes Symbol in Textfarbe; sonst feine Strich-Variante, gedämpft
                let (icon, family, icon_color) = if selected {
                    (page.glyph(), "phosphor", p.text)
                } else {
                    (page.glyph(), "phosphor-regular", p.dim)
                };
                ui.painter().text(
                    egui::pos2(rect.left() + 21.0, rect.center().y),
                    egui::Align2::CENTER_CENTER,
                    icon,
                    egui::FontId::new(17.0, egui::FontFamily::Name(family.into())),
                    icon_color,
                );
                ui.painter().text(
                    egui::pos2(rect.left() + 40.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    page.title(),
                    if selected { egui::FontId::new(14.0, theme::heading_family()) } else { egui::FontId::proportional(14.0) },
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
        self.draw(ui);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Schlüssel eingefügt und das Fenster gleich geschlossen: Das Feld hat den Fokus nie verloren
        pages::provider::save_keys(&mut self.ctx);
        self.ctx.store.flush();
        self.ctx.ui.downloads.stop();
    }
}

impl App {
    fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if self.ctx.store.tick() {
            ctx.request_repaint();
        }
        self.ctx.history.tick();
        pages::recognition::select_finished(&mut self.ctx);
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

        self.confirm_close(&ctx);

        let p = self.ctx.palette;
        // Tray-Menü › „Ganzen Verlauf zeigen“, während das Fenster schon offen ist
        if let Mode::Settings(current) = &mut self.mode
            && let Some(wanted) = self.ctx.link.take_page().as_deref().and_then(Page::from_id)
        {
            *current = wanted;
        }
        if let Mode::Onboarding(o) = &mut self.mode {
            o.ui(ui, &mut self.ctx);
            return;
        }
        // Die Seite von vor dem Klick in die Seitenleiste noch einmal zeichnen: Erst dabei merken ihre Felder, dass sie den Fokus
        // verloren haben, und speichern (API-Schlüssel, leeres Modell)
        let Mode::Settings(page) = self.mode else { return };
        if self.shown.replace(page).is_some_and(|before| before != page) {
            pages::provider::save_keys(&mut self.ctx);
        }
        egui::Panel::left("seitenleiste")
            .resizable(false)
            .exact_size(220.0)
            .frame(Frame::new().fill(p.sidebar).inner_margin(Margin::symmetric(10, 6)))
            .show(ui, |ui| self.sidebar(ui));
        egui::CentralPanel::default()
            .frame(Frame::new().fill(p.window).inner_margin(Margin::symmetric(32, 22)))
            .show(ui, |ui| {
                if let Some(problem) = self.ctx.store.problem.clone() {
                    crate::widgets::callout(ui, &p, crate::widgets::Callout::Warn, &problem);
                }
                // Inhalt höchstens 760 breit, nie breiter als das Fenster
                // (12 px Platz für die Bildlaufleiste, sonst liegt sie auf dem Kartenrand)
                let w = (ui.available_width() - 12.0).min(760.0);
                // Eigene Kennung je Seite – sonst übernimmt die nächste die Bildlaufposition
                egui::ScrollArea::vertical().id_salt(page.title()).auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_max_width(w);
                    pages::show(page, ui, &mut self.ctx);
                    ui.add_space(24.0);
                });
            });
    }

    /// Schließen, während ein Modell lädt (547 MB bis 1,6 GB): nachfragen, statt den Download still wegzuwerfen.
    fn confirm_close(&mut self, ctx: &egui::Context) {
        let loading = self.ctx.ui.downloads.running();
        if loading.is_some() && !self.close_anyway && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.ask_close = true;
        }
        let Some(done) = loading.filter(|_| self.ask_close && !self.close_anyway) else {
            self.ask_close = false;
            return;
        };
        egui::Modal::new(egui::Id::unique("schliessen")).show(ctx, |ui| {
            ui.set_width(330.0);
            ui.label(RichText::new("Das Modell lädt noch").size(17.0).bold());
            ui.add_space(4.0);
            ui.label(format!("{:.0} % sind da. Schließt du das Fenster jetzt, bricht der Download ab und beginnt beim nächsten Mal von vorn.", done * 100.0));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if crate::widgets::primary(ui, "Weiter laden").clicked() {
                    self.ask_close = false;
                }
                if ui.button("Trotzdem schließen").clicked() {
                    self.close_anyway = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::{Link, LinkState};
    use crate::onboarding::{Onboarding, Step};

    /// Oberfläche ohne Fenster: eigener Datenordner, App „läuft“ laut festem Stand. Os::Linux, damit unter Windows keine
    /// Anfrage an eine wirklich laufende App geht.
    fn setup(name: &str, settings: &str) -> (egui::Context, Ctx) {
        let dir = std::env::temp_dir().join(format!("fluester-ui-bild-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("settings.json"), settings).unwrap();
        let os = Os::Linux;
        let paths = Paths { settings: dir.join("settings.json"), history: dir.join("history.json"), keys: Some(dir.join("keys.json")), models: dir.join("models") };
        let egui = egui::Context::default();
        let mut fonts = egui::FontDefinitions::default();
        egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Fill);
        egui_phosphor::add_font_bytes_as_family(&mut fonts, "phosphor-regular", egui_phosphor::Variant::Regular.font_bytes());
        crate::native::add_system_fonts(&mut fonts, os);
        egui.set_fonts(fonts);
        let ctx = Ctx {
            os,
            store: Store::open(paths.settings.clone()),
            history: History::open(paths.history.clone()),
            secrets: crate::secrets::Secrets::new(os, &paths),
            link: Link::fixed(os, LinkState { running: Some(true), ..Default::default() }),
            paths,
            palette: Palette::for_os(false, os),
            ui: pages::UiState::default(),
        };
        (egui, ctx)
    }

    /// Alle sichtbaren Texte mit ihrer Höhe im Fenster.
    fn texts(mut out: egui::FullOutput) -> Vec<(String, f32)> {
        fn walk(s: &egui::Shape, out: &mut Vec<(String, f32)>) {
            match s {
                egui::Shape::Text(t) => out.push((t.galley.text().to_string(), t.pos.y)),
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                _ => {}
            }
        }
        let mut v = Vec::new();
        out.shapes.iter().for_each(|s| walk(&s.shape, &mut v));
        out.textures_delta.clear(); // sonst meldet egui nicht übernommene Texturen
        v
    }

    fn input(time: f64, events: Vec<egui::Event>) -> egui::RawInput {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(600.0, 480.0));
        egui::RawInput { screen_rect: Some(screen), time: Some(time), events, ..Default::default() }
    }

    fn draw(egui: &egui::Context, o: &mut Onboarding, ctx: &mut Ctx, time: f64, events: Vec<egui::Event>) -> Vec<(String, f32)> {
        texts(egui.run_ui(input(time, events), |ui| o.ui(ui, ctx)))
    }

    fn has(texts: &[(String, f32)], start: &str) -> bool {
        texts.iter().any(|(t, _)| t.starts_with(start))
    }

    #[test]
    fn setup_without_model_does_not_claim_success() {
        let (egui, mut ctx) = setup("ohne-modell", r#"{ "engine": "whisperLocal" }"#);
        let mut o = Onboarding::new(Step::Try);
        draw(&egui, &mut o, &mut ctx, 0.0, vec![]);
        let t = draw(&egui, &mut o, &mut ctx, 0.1, vec![]);
        assert!(has(&t, "Noch nicht startklar") && has(&t, "Whisper-Modell fehlt") && !has(&t, "Bereit"), "{t:?}");
        assert!(has(&t, "Weiter"));
        o.step = Step::Done;
        draw(&egui, &mut o, &mut ctx, 0.2, vec![]);
        let t = draw(&egui, &mut o, &mut ctx, 0.3, vec![]);
        assert!(has(&t, "Fast fertig") && has(&t, "Whisper-Modell fehlt") && has(&t, "Los geht's"), "{t:?}");
        // Modell da → wie gehabt
        let model = ctx.paths.models.join(crate::providers::WHISPER[0].file);
        std::fs::create_dir_all(&ctx.paths.models).unwrap();
        std::fs::File::create(model).unwrap().set_len(10_000_001).unwrap();
        let t = draw(&egui, &mut o, &mut ctx, 0.4, vec![]);
        assert!(has(&t, "Fertig!") && !has(&t, "Whisper-Modell fehlt"), "{t:?}");
        o.step = Step::Try;
        draw(&egui, &mut o, &mut ctx, 0.5, vec![]);
        assert!(has(&draw(&egui, &mut o, &mut ctx, 0.6, vec![]), "Bereit"));
    }

    #[test]
    fn cloud_without_key_is_named() {
        let (egui, mut ctx) = setup("ohne-schluessel", r#"{ "engine": "cloud", "cloudTranscription": { "providerId": "openai" } }"#);
        let mut o = Onboarding::new(Step::Done);
        draw(&egui, &mut o, &mut ctx, 0.0, vec![]);
        assert!(has(&draw(&egui, &mut o, &mut ctx, 0.1, vec![]), "API-Schlüssel für OpenAI (GPT) fehlt"));
    }

    #[test]
    fn next_step_starts_at_the_top() {
        let (egui, mut ctx) = setup("bildlauf", r#"{ "engine": "whisperLocal" }"#);
        let mut o = Onboarding::new(Step::Engine);
        let headline = |t: &[(String, f32)], text: &str| t.iter().find(|(s, _)| s == text).map(|(_, y)| *y);
        draw(&egui, &mut o, &mut ctx, 0.0, vec![]);
        let before = headline(&draw(&egui, &mut o, &mut ctx, 0.1, vec![]), "Wie aus Sprache Text wird.").unwrap();
        let wheel = |y| egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: Vec2::new(0.0, y), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Default::default() };
        for i in 0..20 {
            draw(&egui, &mut o, &mut ctx, 0.2 + i as f64 * 0.05, vec![egui::Event::PointerMoved(egui::pos2(300.0, 250.0)), wheel(-60.0)]);
        }
        let after = headline(&draw(&egui, &mut o, &mut ctx, 1.5, vec![]), "Wie aus Sprache Text wird.");
        assert!(after.is_none_or(|y| y < before - 50.0), "nicht gescrollt: {before} → {after:?}");
        o.step = Step::Try;
        draw(&egui, &mut o, &mut ctx, 1.6, vec![]);
        let t = draw(&egui, &mut o, &mut ctx, 1.7, vec![]);
        assert!(headline(&t, "Ins Feld klicken, Taste halten und sprechen.").is_some_and(|y| y > 0.0 && (y - before).abs() < 5.0), "{t:?}");
    }

    /// Ganzes Fenster mit Seitenleiste, bedient wie mit Maus und Tastatur.
    struct Window {
        egui: egui::Context,
        app: App,
        size: Vec2,
        time: f64,
        closing: bool,
        commands: Vec<egui::ViewportCommand>,
    }

    #[derive(Debug)]
    struct Seen {
        text: String,
        rect: egui::Rect,
        rows: Vec<egui::Rect>,
        clip: egui::Rect,
    }

    impl Window {
        fn open(name: &str, settings: &str, page: Page, width: f32) -> Window {
            let (egui, ctx) = setup(name, settings);
            let app = App { mode: Mode::Settings(page), ctx, dark: None, told_saves: 0, shown: None, ask_close: false, close_anyway: false, focused: true };
            let mut w = Window { egui, app, size: Vec2::new(width, 3000.0), time: 0.0, closing: false, commands: Vec::new() };
            w.frame(vec![]);
            w
        }

        fn frame(&mut self, events: Vec<egui::Event>) -> Vec<Seen> {
            self.time += 0.1;
            let mut input = input(self.time, events);
            input.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.size));
            if std::mem::take(&mut self.closing) {
                input.viewports.entry(egui::ViewportId::ROOT).or_default().events.push(egui::ViewportEvent::Close);
            }
            let mut out = self.egui.run_ui(input, |ui| self.app.draw(ui));
            self.commands = out.viewport_output.remove(&egui::ViewportId::ROOT).map(|v| v.commands).unwrap_or_default();
            fn walk(s: &egui::Shape, clip: egui::Rect, out: &mut Vec<Seen>) {
                match s {
                    egui::Shape::Text(t) => out.push(Seen {
                        text: t.galley.text().to_string(),
                        rect: t.galley.rect.translate(t.pos.to_vec2()),
                        // Ab dem ersten Zeichen: In umbrechenden Zeilen gehört der Einzug davor mit zur Zeile
                        rows: t.galley.rows.iter().filter(|r| !r.glyphs.is_empty()).map(|r| {
                            let mut rect = r.rect().translate(t.pos.to_vec2());
                            rect.min.x += r.glyphs[0].pos.x;
                            rect
                        }).collect(),
                        clip,
                    }),
                    egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, clip, out)),
                    _ => {}
                }
            }
            let mut seen = Vec::new();
            out.shapes.iter().for_each(|s| walk(&s.shape, s.clip_rect, &mut seen));
            out.textures_delta.clear();
            seen
        }

        fn at(&mut self, text: &str) -> egui::Pos2 {
            let seen = self.frame(vec![]);
            seen.iter().find(|s| s.text == text).unwrap_or_else(|| panic!("„{text}“ fehlt in {seen:?}")).rect.center()
        }

        fn click(&mut self, pos: egui::Pos2) {
            let press = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            self.frame(vec![egui::Event::PointerMoved(pos)]);
            self.frame(vec![press(true)]);
            self.frame(vec![press(false)]);
            self.frame(vec![]);
        }

        fn download(&mut self, job: crate::net::Job<()>) {
            self.app.ctx.ui.downloads.jobs.insert("turbo-q5", (std::sync::Arc::new(std::sync::Mutex::new(job)), Default::default()));
        }

        /// Texte, die rechts oder links abgeschnitten sind oder übereinander liegen.
        fn flaws(&mut self) -> Vec<String> {
            self.frame(vec![]);
            let seen: Vec<Seen> = self.frame(vec![]).into_iter().filter(|s| !s.text.trim().is_empty()).collect();
            let mut flaws = Vec::new();
            for (i, a) in seen.iter().enumerate() {
                if a.rows.iter().any(|r| r.left() < a.clip.left() - 2.0 || r.right() > a.clip.right() + 2.0) {
                    flaws.push(format!("abgeschnitten: {:?}", a.text));
                }
                for b in &seen[i + 1..] {
                    let touch = |x: &egui::Rect, y: &egui::Rect| x.intersect(*y).width() > 3.0 && x.intersect(*y).height() > 4.0;
                    if a.rows.iter().any(|x| b.rows.iter().any(|y| touch(x, y))) {
                        flaws.push(format!("übereinander: {:?} | {:?}", a.text, b.text));
                    }
                }
            }
            flaws
        }
    }

    const CLOUD: &str = r#"{ "engine": "cloud", "cloudTranscription": { "providerId": "groq", "baseUrl": "https://api.groq.com/openai/v1", "model": "whisper-large-v3-turbo" } }"#;

    #[test]
    fn pasted_key_is_saved_when_another_page_is_clicked() {
        let mut w = Window::open("schluessel-seite", CLOUD, Page::Recognition, 980.0);
        let field = egui::pos2(850.0, w.at("API-Schlüssel").y);
        w.click(field);
        w.frame(vec![egui::Event::Paste("gsk_test123".into())]);
        assert_eq!(w.app.ctx.secrets.get("groq").unwrap_or_default(), "");
        let nav = w.at("Allgemein");
        w.click(nav);
        assert!(matches!(w.app.mode, Mode::Settings(Page::General)));
        assert_eq!(w.app.ctx.secrets.get("groq").as_deref(), Some("gsk_test123"));
        // Auch wenn das Tray-Menü die Seite wechselt
        w.app.ctx.ui.speech_editor.key = "gsk_neu".into();
        w.app.mode = Mode::Settings(Page::History);
        w.frame(vec![]);
        assert_eq!(w.app.ctx.secrets.get("groq").as_deref(), Some("gsk_neu"));
    }

    #[test]
    fn cleared_model_gets_the_default_when_another_page_is_clicked() {
        let mut w = Window::open("modell-seite", CLOUD, Page::Recognition, 980.0);
        let field = w.at("whisper-large-v3-turbo");
        w.click(field);
        let key = |key, modifiers| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
        let ctrl = egui::Modifiers { ctrl: true, command: true, ..Default::default() };
        w.frame(vec![key(egui::Key::A, ctrl), key(egui::Key::Backspace, Default::default())]);
        // Beim Tippen bleibt das Feld leer
        assert!(!w.frame(vec![]).iter().any(|s| s.text == "whisper-large-v3-turbo"));
        let nav = w.at("Allgemein");
        w.click(nav);
        w.app.ctx.store.flush();
        let file = std::fs::read_to_string(&w.app.ctx.paths.settings).unwrap();
        let file: serde_json::Value = serde_json::from_str(&file).unwrap();
        assert_eq!(file["cloudTranscription"]["model"], "whisper-large-v3-turbo");
    }

    #[test]
    fn closing_during_a_download_asks_first() {
        let mut w = Window::open("schliessen", r#"{ "engine": "whisperLocal" }"#, Page::Recognition, 980.0);
        w.closing = true;
        w.frame(vec![]);
        assert!(w.commands.is_empty(), "ohne Download einfach zu");
        w.download(crate::net::Job::Running(0.4));
        // Auch beim zweiten ✕ bleibt das Fenster offen
        for _ in 0..2 {
            w.closing = true;
            w.frame(vec![]);
            assert!(w.commands.contains(&egui::ViewportCommand::CancelClose), "{:?}", w.commands);
        }
        let stay = w.at("Weiter laden");
        w.click(stay);
        assert!(!w.frame(vec![]).iter().any(|s| s.text == "Weiter laden"));
        w.closing = true;
        w.frame(vec![]);
        let leave = w.at("Trotzdem schließen");
        w.click(leave);
        w.closing = true;
        w.frame(vec![]);
        assert!(!w.commands.contains(&egui::ViewportCommand::CancelClose));
    }

    #[test]
    fn nothing_overlaps_or_leaves_the_window() {
        let mic = "Mikrofonarray (Intel® Smart Sound Technologie für digitale Mikrofone)";
        let settings = format!(r#"{{ "engine": "whisperLocal", "cleanup": "llm", "microphoneId": "x", "microphoneName": "{mic}", "dictionary": [{{ "id": "a", "term": "Beeni", "soundsLike": ["bini"] }}], "snippets": [{{ "id": "s", "trigger": "Adresse", "text": "Weg 1" }}] }}"#);
        let mut flaws = Vec::new();
        for width in [760.0, 980.0] {
            for page in Page::GROUPS.iter().flat_map(|(_, pages)| pages.iter().copied()) {
                let mut w = Window::open(&format!("layout-{width}-{page:?}"), &settings, page, width);
                w.app.ctx.ui.confirm_clear = true;
                w.app.ctx.history.items = vec![crate::history::Item {
                    id: "1".into(),
                    date: "2026-12-24T10:15:00+01:00".into(),
                    text: "Hallo zusammen".into(),
                    raw: String::new(),
                    app: "Outlook".into(),
                    seconds: 2.0,
                    command: false,
                }];
                w.download(crate::net::Job::Failed("Server nicht erreichbar: io: Der angegebene Host ist unbekannt. (os error 11001)".into()));
                flaws.extend(w.flaws().into_iter().map(|f| format!("{page:?} bei {width}: {f}")));
                if page == Page::Recognition {
                    w.at("Laden");
                }
            }
        }
        assert!(flaws.is_empty(), "{flaws:#?}");
    }

    #[test]
    fn every_page_draws() {
        let (egui, mut ctx) = setup("seiten", r#"{ "engine": "cloud", "cleanup": "llm", "dictionary": [{ "id": "a", "term": "Beeni", "soundsLike": ["bini"] }], "snippets": [{ "id": "s", "trigger": "Adresse", "text": "Weg 1" }] }"#);
        let mut time = 0.0;
        for page in Page::GROUPS.iter().flat_map(|(_, pages)| pages.iter().copied()) {
            for _ in 0..2 {
                time += 0.1;
                let t = texts(egui.run_ui(input(time, vec![]), |ui| pages::show(page, ui, &mut ctx)));
                assert!(!t.is_empty(), "{page:?}");
            }
        }
        // Ansehen allein ändert nichts an den Einstellungen
        assert!(!ctx.store.has_pending());
    }

    #[test]
    fn cleared_model_field_falls_back_to_the_default_in_the_file() {
        let (egui, mut ctx) = setup("leer", r#"{ "engine": "cloud", "cloudTranscription": { "providerId": "groq", "baseUrl": "", "model": "" } }"#);
        texts(egui.run_ui(input(0.0, vec![]), |ui| pages::show(Page::Recognition, ui, &mut ctx)));
        ctx.store.flush();
        let s = Store::open(ctx.paths.settings.clone());
        assert_eq!(s.nested_str("cloudTranscription", "baseUrl", ""), "https://api.groq.com/openai/v1");
        assert_eq!(s.nested_str("cloudTranscription", "model", ""), "whisper-large-v3-turbo");
    }
}
