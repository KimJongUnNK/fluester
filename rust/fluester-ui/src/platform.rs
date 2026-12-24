//! Plattform-Unterschiede: Pfade, Feldnamen und erlaubte Werte in settings.json.
//!
//! Swift (macOS) und C# (Windows, Linux) speichern dieselben Einstellungen mit leicht anderen Namen und Werten.
//! Die UI kennt beide und schreibt immer das, was die jeweilige Diktier-App liest.

use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Os {
    Mac,
    Windows,
    Linux,
}

impl Os {
    /// Das System, für das die Oberfläche gerade läuft. `FLUESTER_UI_OS=mac|windows|linux` überschreibt das –
    /// für Bildschirmfotos aller Varianten aus der Linux-CI.
    pub fn current() -> Os {
        match std::env::var("FLUESTER_UI_OS").ok().as_deref() {
            Some("mac") => return Os::Mac,
            Some("windows") => return Os::Windows,
            Some("linux") => return Os::Linux,
            _ => {}
        }
        if cfg!(target_os = "macos") {
            Os::Mac
        } else if cfg!(target_os = "windows") {
            Os::Windows
        } else {
            Os::Linux
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Os::Mac => "macOS",
            Os::Windows => "Windows",
            Os::Linux => "Linux",
        }
    }
}

/// `FLUESTER_HOME` legt Einstellungen, Verlauf und Schlüssel in einen Ordner – wie bei den Diktier-Apps (Tests).
fn home_override() -> Option<PathBuf> {
    std::env::var_os("FLUESTER_HOME").filter(|v| !v.is_empty()).map(PathBuf::from)
}

pub struct Paths {
    pub settings: PathBuf,
    pub history: PathBuf,
    /// Schlüsseldatei (Windows DPAPI, Linux 600). macOS: Schlüsselbund, kein Dateipfad.
    pub keys: Option<PathBuf>,
    pub models: PathBuf,
}

impl Paths {
    pub fn for_os(os: Os) -> Paths {
        if let Some(h) = home_override() {
            return Paths {
                settings: h.join("settings.json"),
                history: h.join("history.json"),
                keys: (os != Os::Mac).then(|| h.join(if os == Os::Windows { "keys.dat" } else { "keys.json" })),
                models: h.join("models"),
            };
        }
        match os {
            Os::Mac => {
                let support = dirs::home_dir().unwrap_or_default().join("Library/Application Support/Fluester");
                Paths {
                    settings: support.join("settings.json"),
                    history: support.join("history.json"),
                    keys: None,
                    models: support.join("models"),
                }
            }
            Os::Windows => {
                let roaming = dirs::config_dir().unwrap_or_default().join("Fluester");
                let local = dirs::data_local_dir().unwrap_or_default().join("Fluester");
                Paths {
                    settings: roaming.join("settings.json"),
                    history: local.join("history.json"),
                    keys: Some(roaming.join("keys.dat")),
                    models: local.join("models"),
                }
            }
            Os::Linux => {
                let config = std::env::var_os("XDG_CONFIG_HOME")
                    .filter(|v| !v.is_empty())
                    .map(PathBuf::from)
                    .unwrap_or_else(|| dirs::home_dir().unwrap_or_default().join(".config"))
                    .join("fluester");
                let data = std::env::var_os("XDG_DATA_HOME")
                    .filter(|v| !v.is_empty())
                    .map(PathBuf::from)
                    .unwrap_or_else(|| dirs::home_dir().unwrap_or_default().join(".local/share"))
                    .join("fluester");
                Paths {
                    settings: config.join("settings.json"),
                    history: data.join("history.json"),
                    keys: Some(config.join("keys.json")),
                    models: data.join("models"),
                }
            }
        }
    }
}

/// Eine wählbare Option: Wert in der JSON-Datei und Anzeigename.
#[derive(Clone, Copy)]
pub struct Choice {
    pub value: &'static str,
    pub label: &'static str,
}

const fn c(value: &'static str, label: &'static str) -> Choice {
    Choice { value, label }
}

/// Feldnamen, die sich zwischen Swift und C# unterscheiden.
pub struct Fields {
    pub microphone_id: &'static str,
    pub whisper_model: &'static str,
}

impl Os {
    pub fn fields(self) -> Fields {
        match self {
            Os::Mac => Fields { microphone_id: "microphoneUID", whisper_model: "whisperModelID" },
            _ => Fields { microphone_id: "microphoneId", whisper_model: "whisperModelId" },
        }
    }

    /// Feste Diktat-Tasten (ohne „eigene Taste“), erste = Standard.
    pub fn hotkeys(self) -> &'static [Choice] {
        match self {
            Os::Mac => { const L1: &[Choice] = &[c("fn", "Fn (Globus-Taste)"),
                c("rightOption", "Rechte Option-Taste"),
                c("rightCommand", "Rechte Command-Taste"),
                c("rightControl", "Rechte Control-Taste"),
            ]; L1 },
            Os::Windows => { const L2: &[Choice] = &[c("rightCtrl", "Strg rechts (empfohlen)"),
                c("ctrlWin", "Strg + Win"),
                c("capsLock", "Feststelltaste"),
                c("rightAlt", "Alt rechts / AltGr"),
                c("f8", "F8"),
            ]; L2 },
            Os::Linux => { const L3: &[Choice] = &[c("rightCtrl", "Strg rechts"),
                c("ctrlWin", "Strg + Super"),
                c("capsLock", "Feststelltaste"),
                c("rightAlt", "Alt rechts / AltGr"),
                c("f8", "F8"),
            ]; L3 },
        }
    }

    /// Spracherkennung, erste = Standard.
    pub fn engines(self) -> &'static [Choice] {
        match self {
            Os::Mac => { const L4: &[Choice] = &[c("apple", "Apple (auf dem Mac)"),
                c("whisperLocal", "Whisper lokal (whisper.cpp)"),
                c("cloud", "Cloud (Groq / OpenAI …)"),
            ]; L4 },
            _ => { const L5: &[Choice] = &[c("whisperLocal", "Whisper lokal (offline, kostenlos)"), c("cloud", "Cloud (Groq / OpenAI / Mistral …)")]; L5 },
        }
    }

    /// KI-Bereinigung, erste = Standard.
    pub fn cleanups(self) -> &'static [Choice] {
        match self {
            Os::Mac => { const L6: &[Choice] = &[c("appleIntelligence", "Apple Intelligence (auf dem Mac)"),
                c("rules", "Nur Regeln (sofort, offline)"),
                c("llm", "Sprachmodell (Claude, GPT, Gemini, Llama …)"),
            ]; L6 },
            _ => { const L7: &[Choice] = &[c("rules", "Nur Regeln (sofort, offline)"), c("llm", "Sprachmodell (Claude, GPT, Gemini, Llama …)")]; L7 },
        }
    }

    pub fn insert_methods(self) -> &'static [Choice] {
        { const L8: &[Choice] = &[c("paste", "Einfügen (schnell, Zwischenablage bleibt erhalten)"), c("type", "Tippen (langsamer, ohne Zwischenablage)")]; L8 }
    }

    /// Name der Zusatztaste für den Command Mode, wie in den Hinweisen der Apps.
    pub fn command_modifier(self) -> &'static str {
        match self {
            Os::Mac => "Control",
            _ => "Umschalt",
        }
    }
}

pub const LANGUAGES: &[Choice] = { const L9: &[Choice] = &[c("auto", "Automatisch"),
    c("de-DE", "Deutsch (Deutschland)"),
    c("de-AT", "Deutsch (Österreich)"),
    c("de-CH", "Deutsch (Schweiz)"),
    c("en-US", "Englisch (USA)"),
    c("en-GB", "Englisch (UK)"),
    c("fr-FR", "Französisch"),
    c("es-ES", "Spanisch"),
    c("it-IT", "Italienisch"),
    c("nl-NL", "Niederländisch"),
    c("pt-BR", "Portugiesisch"),
    c("pl-PL", "Polnisch"),
    c("tr-TR", "Türkisch"),
]; L9 };

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_os_has_defaults_and_distinct_values() {
        for os in [Os::Mac, Os::Windows, Os::Linux] {
            for list in [os.hotkeys(), os.engines(), os.cleanups(), os.insert_methods()] {
                assert!(!list.is_empty());
                let mut values: Vec<_> = list.iter().map(|c| c.value).collect();
                values.sort();
                values.dedup();
                assert_eq!(values.len(), list.len(), "{os:?}");
            }
        }
        assert_eq!(Os::Mac.fields().microphone_id, "microphoneUID");
        assert_eq!(Os::Linux.fields().microphone_id, "microphoneId");
    }

    #[test]
    fn home_override_keeps_everything_in_one_folder() {
        // SAFETY: Tests in diesem Modul laufen nicht parallel zu anderen, die FLUESTER_HOME lesen.
        unsafe { std::env::set_var("FLUESTER_HOME", "/tmp/fluester-test") };
        let p = Paths::for_os(Os::Windows);
        assert_eq!(p.settings, PathBuf::from("/tmp/fluester-test/settings.json"));
        assert_eq!(p.keys, Some(PathBuf::from("/tmp/fluester-test/keys.dat")));
        assert_eq!(Paths::for_os(Os::Mac).keys, None);
        unsafe { std::env::remove_var("FLUESTER_HOME") };
    }
}
