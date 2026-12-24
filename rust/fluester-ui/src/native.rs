//! Systemnahes Aussehen: Systemschrift und Fensterrahmen passend zum Betriebssystem.
//!
//! Windows 11: Segoe UI Variable (bzw. Segoe UI), Titelleiste in der Fensterfarbe (nahtlos), runde Ecken,
//! dunkle Titelleiste im Dunkelmodus. Mac/Linux: mitgelieferte Inter (Regular + SemiBold).

use crate::platform::Os;
use crate::theme::Palette;

/// Name der Schriftfamilie für Überschriften (halbfett), falls die Systemschrift geladen wurde.
pub const SEMIBOLD: &str = "semibold";

// Inter ohne Private-Use-Bereich (U+E000–F8FF), damit dort die Phosphor-Symbole greifen:
// pyftsubset --unicodes="U+0000-DFFF,U+F900-FFFF" --layout-features='*'
static INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
static INTER_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");

/// Schriften einhängen: Windows nimmt Segoe UI (Systemschrift), sonst bzw. als Rückfall Inter (mitgeliefert).
/// Liefert immer true – eine halbfette Familie `semibold` ist danach vorhanden.
pub fn add_system_fonts(fonts: &mut egui::FontDefinitions, os: Os) -> bool {
    let mut regular: Option<Vec<u8>> = None;
    let mut semibold: Option<Vec<u8>> = None;
    if os == Os::Windows {
        let dir = std::env::var("WINDIR")
            .map(|w| std::path::PathBuf::from(w).join("Fonts"))
            .unwrap_or_else(|_| "C:\\Windows\\Fonts".into());
        regular = std::fs::read(dir.join("segoeui.ttf")).ok();
        semibold = ["seguisb.ttf", "segoeuib.ttf"].iter().find_map(|f| std::fs::read(dir.join(f)).ok());
        if regular.is_none() || semibold.is_none() {
            regular = None;
            semibold = None;
        }
    }
    let regular = regular.unwrap_or_else(|| INTER_REGULAR.to_vec());
    let semibold = semibold.unwrap_or_else(|| INTER_SEMIBOLD.to_vec());
    fonts.font_data.insert("ui-regular".into(), std::sync::Arc::new(egui::FontData::from_owned(regular)));
    fonts.font_data.insert("ui-semibold".into(), std::sync::Arc::new(egui::FontData::from_owned(semibold)));
    let fallbacks = fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
    fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "ui-regular".into());
    let mut list = vec!["ui-semibold".to_string()];
    list.extend(fallbacks);
    fonts.families.insert(egui::FontFamily::Name(SEMIBOLD.into()), list);
    true
}

/// Fensterrahmen an das Aussehen anpassen (nur Windows; sonst nichts).
pub fn style_window(handle: &impl raw_window_handle::HasWindowHandle, os: Os, p: &Palette) {
    if os != Os::Windows {
        return;
    }
    #[cfg(windows)]
    if let Ok(h) = handle.window_handle()
        && let raw_window_handle::RawWindowHandle::Win32(w) = h.as_raw()
    {
        win::style(w.hwnd.get() as _, p);
    }
    #[cfg(not(windows))]
    let _ = (handle, p);
}

#[cfg(windows)]
mod win {
    use crate::theme::Palette;
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;

    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWA_BORDER_COLOR: u32 = 34;
    const DWMWA_CAPTION_COLOR: u32 = 35;
    const DWMWA_TEXT_COLOR: u32 = 36;
    const DWMWCP_ROUND: u32 = 2;

    fn colorref(c: egui::Color32) -> u32 {
        // COLORREF = 0x00BBGGRR
        (c.r() as u32) | ((c.g() as u32) << 8) | ((c.b() as u32) << 16)
    }

    fn set(hwnd: windows_sys::Win32::Foundation::HWND, attr: u32, value: u32) {
        // SAFETY: gültiges Fenster-Handle von winit, Wert lebt für die Dauer des Aufrufs.
        // Ältere Windows-Versionen kennen manche Attribute nicht → Fehler wird ignoriert.
        unsafe {
            DwmSetWindowAttribute(hwnd, attr, &value as *const u32 as _, std::mem::size_of::<u32>() as u32);
        }
    }

    pub fn style(hwnd: windows_sys::Win32::Foundation::HWND, p: &Palette) {
        set(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, p.dark as u32);
        set(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND);
        // Titelleiste wie die Seitenleiste → ein Stück, wie moderne Windows-11-Apps (ab Windows 11 22000)
        set(hwnd, DWMWA_CAPTION_COLOR, colorref(p.sidebar));
        set(hwnd, DWMWA_BORDER_COLOR, colorref(p.border));
        set(hwnd, DWMWA_TEXT_COLOR, colorref(p.text));
    }
}
