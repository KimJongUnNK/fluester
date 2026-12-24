//! Aussehen: Violett aus dem App-Symbol, ruhige Flächen, klare Abstände. Hell und dunkel nach System.

use egui::{Color32, CornerRadius, FontFamily, FontId, Margin, Stroke, TextStyle, Visuals};

pub const ACCENT: Color32 = Color32::from_rgb(124, 92, 255);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(184, 153, 255);
pub const GOOD: Color32 = Color32::from_rgb(52, 199, 89);
pub const WARN: Color32 = Color32::from_rgb(255, 159, 10);
pub const BAD: Color32 = Color32::from_rgb(255, 77, 69);

/// Farben, die von hell/dunkel abhängen.
#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub window: Color32,
    pub sidebar: Color32,
    pub card: Color32,
    pub border: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub selected: Color32,
    pub field: Color32,
}

/// Ist die halbfette Systemschrift geladen? (Windows: Segoe UI Semibold)
pub static SEMIBOLD_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// `.bold()`: kräftige Schrift – halbfette Systemschrift, wenn vorhanden, sonst egui-„strong“.
pub trait Bold {
    fn bold(self) -> egui::RichText;
}

impl Bold for egui::RichText {
    fn bold(self) -> egui::RichText {
        let r = self.strong();
        if SEMIBOLD_ON.load(std::sync::atomic::Ordering::Relaxed) {
            r.family(FontFamily::Name(crate::native::SEMIBOLD.into()))
        } else {
            r
        }
    }
}

impl Palette {
    /// Farben je System: Windows nach Windows 11 (neutrale Grautöne wie die Einstellungen-App), sonst Flüster-Look.
    pub fn for_os(dark: bool, os: crate::platform::Os) -> Palette {
        if os != crate::platform::Os::Windows {
            return Palette::new(dark);
        }
        if dark {
            Palette {
                dark,
                window: Color32::from_rgb(32, 32, 32),
                sidebar: Color32::from_rgb(32, 32, 32),
                card: Color32::from_rgb(43, 43, 43),
                border: Color32::from_rgb(29, 29, 29),
                text: Color32::from_rgb(255, 255, 255),
                dim: Color32::from_rgb(197, 197, 197),
                selected: Color32::from_rgba_unmultiplied(255, 255, 255, 15),
                field: Color32::from_rgb(45, 45, 45),
            }
        } else {
            Palette {
                dark,
                window: Color32::from_rgb(243, 243, 243),
                sidebar: Color32::from_rgb(243, 243, 243),
                card: Color32::from_rgb(251, 251, 251),
                border: Color32::from_rgb(229, 229, 229),
                text: Color32::from_rgb(26, 26, 26),
                dim: Color32::from_rgb(96, 96, 96),
                selected: Color32::from_rgba_unmultiplied(0, 0, 0, 10),
                field: Color32::from_rgb(255, 255, 255),
            }
        }
    }

    pub fn new(dark: bool) -> Palette {
        if dark {
            Palette {
                dark,
                window: Color32::from_rgb(28, 28, 32),
                sidebar: Color32::from_rgb(22, 22, 26),
                card: Color32::from_rgb(36, 36, 41),
                border: Color32::from_rgb(48, 48, 55),
                text: Color32::from_rgb(238, 238, 242),
                dim: Color32::from_rgb(156, 156, 166),
                selected: Color32::from_rgba_unmultiplied(255, 255, 255, 14),
                field: Color32::from_rgb(30, 30, 36),
            }
        } else {
            Palette {
                dark,
                window: Color32::from_rgb(245, 245, 248),
                sidebar: Color32::from_rgb(236, 236, 241),
                card: Color32::WHITE,
                border: Color32::from_rgb(228, 228, 234),
                text: Color32::from_rgb(24, 24, 28),
                dim: Color32::from_rgb(104, 104, 114),
                selected: Color32::from_rgba_unmultiplied(0, 0, 0, 13),
                field: Color32::from_rgb(250, 250, 252),
            }
        }
    }
}

/// Familie für Überschriften: halbfett, wenn geladen.
pub fn heading_family() -> FontFamily {
    if SEMIBOLD_ON.load(std::sync::atomic::Ordering::Relaxed) {
        FontFamily::Name(crate::native::SEMIBOLD.into())
    } else {
        FontFamily::Proportional
    }
}

pub fn apply(ctx: &egui::Context, p: Palette) {
    let mut v = if p.dark { Visuals::dark() } else { Visuals::light() };
    v.panel_fill = p.window;
    v.window_fill = p.card;
    v.extreme_bg_color = p.field;
    v.faint_bg_color = p.sidebar;
    v.override_text_color = Some(p.text);
    v.selection.bg_fill = Color32::from_rgba_unmultiplied(124, 92, 255, if p.dark { 120 } else { 70 });
    v.selection.stroke = Stroke::new(1.0, p.text);
    v.hyperlink_color = ACCENT;
    let r = CornerRadius::same(7);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = r;
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.inactive.bg_fill = p.field;
    v.widgets.inactive.weak_bg_fill = p.field;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
    // Violett nur für Auswahl, Primäraktion, Schalter und Links – Hover/Druck bleiben neutral
    let hover = if p.dark { Color32::from_rgb(52, 52, 60) } else { Color32::from_rgb(238, 238, 243) };
    let hover_stroke = if p.dark { Color32::from_rgb(74, 74, 84) } else { Color32::from_rgb(200, 200, 210) };
    v.widgets.hovered.bg_fill = hover;
    v.widgets.hovered.weak_bg_fill = hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, hover_stroke);
    v.widgets.active.bg_fill = hover;
    v.widgets.active.weak_bg_fill = hover;
    v.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    v.widgets.open.weak_bg_fill = hover;
    v.widgets.open.bg_stroke = Stroke::new(1.0, hover_stroke);
    v.window_corner_radius = CornerRadius::same(12);
    ctx.set_visuals(v);

    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
        s.spacing.button_padding = egui::vec2(12.0, 5.0);
        s.spacing.combo_height = 320.0;
        s.spacing.interact_size.y = 30.0;
        s.spacing.window_margin = Margin::same(16);
        s.text_styles = [
            (TextStyle::Heading, FontId::new(28.0, heading_family())),
            (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(14.0, FontFamily::Proportional)),
            (TextStyle::Small, FontId::new(12.5, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
        ]
        .into();
    });
}
