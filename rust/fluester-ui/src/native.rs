//! Systemnahes Aussehen: Systemschrift und Fensterrahmen passend zum Betriebssystem.
//!
//! Windows 11: Segoe UI Variable (bzw. Segoe UI), Titelleiste in der Fensterfarbe (nahtlos), runde Ecken,
//! dunkle Titelleiste im Dunkelmodus. Auf anderen Systemen bleibt die eingebaute Schrift.

use crate::platform::Os;
use crate::theme::Palette;

/// Name der Schriftfamilie für Überschriften (halbfett), falls die Systemschrift geladen wurde.
pub const SEMIBOLD: &str = "semibold";

/// Systemschrift in die Schriftliste einhängen. Gibt zurück, ob eine halbfette Variante da ist.
pub fn add_system_fonts(fonts: &mut egui::FontDefinitions, os: Os) -> bool {
    let candidates: &[(&str, &[&str])] = match os {
        // Windows: statische Segoe-UI-Dateien (variable Schriften kann egui nicht in allen Stärken)
        Os::Windows => &[("regular", &["segoeui.ttf"]), (SEMIBOLD, &["seguisb.ttf", "segoeuib.ttf"])],
        _ => &[],
    };
    let dir = match os {
        Os::Windows => std::env::var("WINDIR").map(|w| std::path::PathBuf::from(w).join("Fonts")).unwrap_or_else(|_| "C:\\Windows\\Fonts".into()),
        _ => return false,
    };
    let mut semibold = false;
    for (name, files) in candidates {
        let Some(bytes) = files.iter().find_map(|f| std::fs::read(dir.join(f)).ok()) else { continue };
        let key = format!("system-{name}");
        fonts.font_data.insert(key.clone(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
        if *name == SEMIBOLD {
            // Eigene Familie: Systemschrift halbfett, dahinter die normalen Rückfälle (Symbole, Emoji)
            let mut list = vec![key];
            list.extend(fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default());
            fonts.families.insert(egui::FontFamily::Name(SEMIBOLD.into()), list);
            semibold = true;
        } else {
            fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, key);
        }
    }
    semibold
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
