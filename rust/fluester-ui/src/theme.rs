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

impl Palette {
    pub fn new(dark: bool) -> Palette {
        if dark {
            Palette {
                dark,
                window: Color32::from_rgb(28, 28, 32),
                sidebar: Color32::from_rgb(22, 22, 26),
                card: Color32::from_rgb(38, 38, 44),
                border: Color32::from_rgb(54, 54, 62),
                text: Color32::from_rgb(238, 238, 242),
                dim: Color32::from_rgb(150, 150, 160),
                selected: Color32::from_rgba_unmultiplied(124, 92, 255, 60),
                field: Color32::from_rgb(30, 30, 36),
            }
        } else {
            Palette {
                dark,
                window: Color32::from_rgb(245, 245, 248),
                sidebar: Color32::from_rgb(236, 236, 241),
                card: Color32::WHITE,
                border: Color32::from_rgb(222, 222, 230),
                text: Color32::from_rgb(24, 24, 28),
                dim: Color32::from_rgb(110, 110, 120),
                selected: Color32::from_rgba_unmultiplied(124, 92, 255, 40),
                field: Color32::from_rgb(250, 250, 252),
            }
        }
    }
}

pub fn apply(ctx: &egui::Context, p: Palette) {
    let mut v = if p.dark { Visuals::dark() } else { Visuals::light() };
    v.panel_fill = p.window;
    v.window_fill = p.card;
    v.extreme_bg_color = p.field;
    v.faint_bg_color = p.sidebar;
    v.override_text_color = Some(p.text);
    v.selection.bg_fill = ACCENT;
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    v.hyperlink_color = ACCENT;
    let r = CornerRadius::same(8);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = r;
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.inactive.bg_fill = p.field;
    v.widgets.inactive.weak_bg_fill = p.field;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
    v.widgets.active.bg_fill = ACCENT;
    v.window_corner_radius = CornerRadius::same(12);
    ctx.set_visuals(v);

    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
        s.spacing.interact_size.y = 30.0;
        s.spacing.window_margin = Margin::same(16);
        s.text_styles = [
            (TextStyle::Heading, FontId::new(24.0, FontFamily::Proportional)),
            (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(14.0, FontFamily::Proportional)),
            (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
        ]
        .into();
    });
}
