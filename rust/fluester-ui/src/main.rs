//! Flüster – Einstellungen und Einrichtung als eine Oberfläche für macOS, Windows und Linux.
//!
//! Aufruf: `fluester-ui [--page <seite>]` (Einstellungen) bzw. `fluester-ui --onboarding` (Einrichtung).
//! Bauplan und Stand: rust/PLAN.md.

// Windows: ohne das öffnet sich neben dem Fenster eine Konsole. Debug und Tests behalten sie für ihre Ausgaben.
#![cfg_attr(not(any(debug_assertions, test)), windows_subsystem = "windows")]

mod app;
mod history;
mod ipc;
mod native;
mod net;
mod onboarding;
mod pages;
mod platform;
mod providers;
mod secrets;
mod store;
mod theme;
mod widgets;

use app::{App, Mode, Page};

fn arg_value<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(String::as_str)
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // `--onboarding-step N` (1–7): Einrichtung direkt bei Schritt N öffnen – für Bildschirmfotos und Tests
    let step = arg_value(&args, "--onboarding-step").and_then(|n| n.parse::<usize>().ok()).and_then(|n| onboarding::Step::from_index(n.saturating_sub(1)));
    let onboarding = args.iter().any(|a| a == "--onboarding") || step.is_some();

    let (title, size, min) = if onboarding {
        ("Willkommen bei Flüster", [720.0, 560.0], [600.0, 480.0])
    } else {
        ("Flüster – Einstellungen", [980.0, 700.0], [760.0, 520.0])
    };
    let mut viewport = egui::ViewportBuilder::default().with_title(title).with_inner_size(size).with_min_inner_size(min);
    // Auf dem Mac kommt das Symbol aus dem App-Paket
    if !cfg!(target_os = "macos")
        && let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
    {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    let mode = if onboarding {
        Mode::Onboarding(onboarding::Onboarding::new(step.unwrap_or(onboarding::Step::Welcome)))
    } else {
        Mode::Settings(arg_value(&args, "--page").and_then(Page::from_id).unwrap_or(Page::General))
    };
    eframe::run_native("Flüster", options, Box::new(move |cc| Ok(Box::new(App::new(cc, mode)))))
}
