//! Anbieter-Vorlagen für OpenAI-kompatible Schnittstellen – dieselbe Liste wie in
//! dotnet/Fluester.Core/Settings.cs und macos/Sources/FluesterCore/Settings.swift.

pub struct Provider {
    pub id: &'static str,
    pub name: &'static str,
    pub base_url: &'static str,
    pub transcription_model: &'static str,
    pub chat_model: &'static str,
    pub needs_key: bool,
    pub key_url: &'static str,
    /// Bietet /audio/transcriptions an (für die Erkennung wählbar)
    pub transcription: bool,
    pub chat_models: &'static [&'static str],
    pub transcription_models: &'static [&'static str],
}

pub const ALL: &[Provider] = &[
    Provider {
        id: "groq", name: "Groq (Gratis-Kontingent)", base_url: "https://api.groq.com/openai/v1",
        transcription_model: "whisper-large-v3-turbo", chat_model: "llama-3.3-70b-versatile", needs_key: true,
        key_url: "https://console.groq.com/keys", transcription: true,
        chat_models: &["llama-3.3-70b-versatile", "openai/gpt-oss-120b", "openai/gpt-oss-20b", "llama-3.1-8b-instant"],
        transcription_models: &["whisper-large-v3-turbo", "whisper-large-v3"],
    },
    Provider {
        id: "openai", name: "OpenAI (GPT)", base_url: "https://api.openai.com/v1",
        transcription_model: "gpt-4o-mini-transcribe", chat_model: "gpt-4o-mini", needs_key: true,
        key_url: "https://platform.openai.com/api-keys", transcription: true,
        chat_models: &["gpt-4o-mini", "gpt-4.1-mini", "gpt-4.1", "gpt-4o", "gpt-5-mini", "gpt-5"],
        transcription_models: &["gpt-4o-mini-transcribe", "gpt-4o-transcribe", "whisper-1"],
    },
    Provider {
        id: "anthropic", name: "Anthropic (Claude)", base_url: "https://api.anthropic.com/v1",
        transcription_model: "", chat_model: "claude-haiku-5-5", needs_key: true,
        key_url: "https://console.anthropic.com/settings/keys", transcription: false,
        chat_models: &["claude-haiku-5-5", "claude-sonnet-5-5", "claude-opus-5-5"], transcription_models: &[],
    },
    Provider {
        id: "gemini", name: "Google Gemini", base_url: "https://generativelanguage.googleapis.com/v1beta/openai",
        transcription_model: "", chat_model: "gemini-2.5-flash", needs_key: true,
        key_url: "https://aistudio.google.com/apikey", transcription: false,
        chat_models: &["gemini-2.5-flash", "gemini-2.5-flash-lite", "gemini-2.5-pro"], transcription_models: &[],
    },
    Provider {
        id: "mistral", name: "Mistral AI", base_url: "https://api.mistral.ai/v1",
        transcription_model: "", chat_model: "mistral-small-latest", needs_key: true,
        key_url: "https://console.mistral.ai/api-keys", transcription: false,
        chat_models: &["mistral-small-latest", "mistral-medium-latest", "mistral-large-latest", "ministral-8b-latest"],
        transcription_models: &[],
    },
    Provider {
        id: "deepseek", name: "DeepSeek", base_url: "https://api.deepseek.com/v1",
        transcription_model: "", chat_model: "deepseek-chat", needs_key: true,
        key_url: "https://platform.deepseek.com/api_keys", transcription: false,
        chat_models: &["deepseek-chat", "deepseek-reasoner"], transcription_models: &[],
    },
    Provider {
        id: "xai", name: "xAI (Grok)", base_url: "https://api.x.ai/v1",
        transcription_model: "", chat_model: "grok-3-mini", needs_key: true, key_url: "https://console.x.ai",
        transcription: false, chat_models: &["grok-3-mini", "grok-3", "grok-4"], transcription_models: &[],
    },
    Provider {
        id: "openrouter", name: "OpenRouter (hunderte Modelle)", base_url: "https://openrouter.ai/api/v1",
        transcription_model: "", chat_model: "openai/gpt-4o-mini", needs_key: true, key_url: "https://openrouter.ai/keys",
        transcription: false,
        chat_models: &["openai/gpt-4o-mini", "google/gemini-2.5-flash", "meta-llama/llama-3.3-70b-instruct", "mistralai/mistral-small-3.2-24b-instruct"],
        transcription_models: &[],
    },
    Provider {
        id: "ollama", name: "Ollama (lokal)", base_url: "http://localhost:11434/v1",
        transcription_model: "", chat_model: "qwen2.5:7b", needs_key: false, key_url: "https://ollama.com/download",
        transcription: false, chat_models: &["qwen2.5:7b", "llama3.1:8b", "gemma3:4b", "mistral:7b"], transcription_models: &[],
    },
    Provider {
        id: "lmstudio", name: "LM Studio (lokal)", base_url: "http://localhost:1234/v1",
        transcription_model: "", chat_model: "qwen2.5-7b-instruct", needs_key: false, key_url: "https://lmstudio.ai",
        transcription: false, chat_models: &["qwen2.5-7b-instruct", "llama-3.1-8b-instruct", "gemma-3-4b-it"],
        transcription_models: &[],
    },
    Provider {
        id: "custom", name: "Eigener Server", base_url: "", transcription_model: "", chat_model: "", needs_key: false,
        key_url: "", transcription: true, chat_models: &[], transcription_models: &[],
    },
];

pub fn by_id(id: &str) -> &'static Provider {
    ALL.iter().find(|p| p.id == id).unwrap_or(&ALL[0])
}

pub fn for_kind(transcription: bool) -> impl Iterator<Item = &'static Provider> {
    ALL.iter().filter(move |p| !transcription || p.transcription)
}

impl Provider {
    /// Modell-Vorschläge; das aktuelle Modell steht immer mit drin.
    pub fn suggestions(&self, transcription: bool, current: &str) -> Vec<String> {
        let list = if transcription { self.transcription_models } else { self.chat_models };
        let mut v: Vec<String> = list.iter().map(|s| s.to_string()).collect();
        let c = current.trim();
        if !c.is_empty() && !v.iter().any(|m| m == c) {
            v.insert(0, c.to_string());
        }
        v
    }
}

/// Lokale Whisper-Modelle (ggml) – wie WhisperModel.All in den Apps.
pub struct WhisperModel {
    pub id: &'static str,
    pub name: &'static str,
    pub file: &'static str,
    pub size_mb: u64,
    pub note: &'static str,
}

pub const WHISPER: &[WhisperModel] = &[
    WhisperModel { id: "turbo-q5", name: "Large v3 Turbo (empfohlen)", file: "ggml-large-v3-turbo-q5_0.bin", size_mb: 547, note: "Beste Qualität für Deutsch und Englisch" },
    WhisperModel { id: "turbo", name: "Large v3 Turbo (voll)", file: "ggml-large-v3-turbo.bin", size_mb: 1620, note: "Minimal genauer, braucht mehr Speicher" },
    WhisperModel { id: "small", name: "Small", file: "ggml-small.bin", size_mb: 466, note: "Für Rechner ohne starke Grafikkarte" },
    WhisperModel { id: "base", name: "Base", file: "ggml-base.bin", size_mb: 142, note: "Sehr schnell, deutlich ungenauer" },
];

impl WhisperModel {
    /// Download-Adresse; `FLUESTER_MODEL_MIRROR` ersetzt Hugging Face wie in den Apps.
    pub fn url(&self) -> String {
        let base = std::env::var("FLUESTER_MODEL_MIRROR")
            .ok()
            .filter(|m| !m.is_empty())
            .unwrap_or_else(|| "https://huggingface.co/ggerganov/whisper.cpp/resolve/main".into());
        format!("{}/{}", base.trim_end_matches('/'), self.file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_consistent() {
        let mut ids: Vec<_> = ALL.iter().map(|p| p.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), ALL.len());
        for p in ALL.iter().filter(|p| p.id != "custom") {
            assert!(p.base_url.starts_with("http"), "{}", p.id);
            assert!(p.suggestions(false, "").contains(&p.chat_model.to_string()), "{}", p.id);
            if p.transcription {
                assert!(p.suggestions(true, "").contains(&p.transcription_model.to_string()), "{}", p.id);
            }
            if p.needs_key {
                assert!(p.key_url.starts_with("https://"), "{}", p.id);
            }
        }
        let speech: Vec<_> = for_kind(true).map(|p| p.id).collect();
        assert_eq!(speech, ["groq", "openai", "custom"]);
        assert_eq!(by_id("gibts-nicht").id, "groq");
        assert_eq!(by_id("mistral").suggestions(false, "mein-modell")[0], "mein-modell");
    }

    #[test]
    fn whisper_urls() {
        assert!(WHISPER[0].url().ends_with("/ggml-large-v3-turbo-q5_0.bin"));
    }
}
