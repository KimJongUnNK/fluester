//! Flüster – Einstellungen und Einrichtung als eine Oberfläche für macOS, Windows und Linux.
//!
//! Aufruf: `fluester-ui [--page <seite>]` (Einstellungen) bzw. `fluester-ui --onboarding` (Einrichtung).
//! Bauplan und Stand: rust/PLAN.md.

mod app;
mod history;
mod net;
mod pages;
mod platform;
mod providers;
mod secrets;
mod store;
mod theme;
mod widgets;

use app::{App, Page};

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let page = args
        .iter()
        .position(|a| a == "--page")
        .and_then(|i| args.get(i + 1))
        .and_then(|p| Page::from_id(p))
        .unwrap_or(Page::General);

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Flüster – Einstellungen")
            .with_inner_size([980.0, 700.0])
            .with_min_inner_size([760.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native("Flüster", options, Box::new(move |cc| Ok(Box::new(App::new(cc, page)))))
}
