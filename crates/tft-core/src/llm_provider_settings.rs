//! The owner's own LLM provider for the AI chat, OpenAI-compatible (`POST {base_url}/chat/completions`):
//! OpenAI, OpenRouter, DeepSeek, Groq, a local Ollama / LM Studio, ... Entered in the chat sidebar
//! and kept in `%APPDATA%\TftCoaching\llm-settings.json` (plain JSON in the user's own profile
//! folder, never sent anywhere except to that provider). `TFT_LLM_API_KEY` overrides the stored key.

use crate::meta_cache_store::cache_dir;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

/// `Debug` is written by hand so the key can never end up in a log line.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LlmSettings {
    /// API root up to the version, e.g. `https://api.openai.com/v1` or `http://localhost:11434/v1`.
    pub base_url: String,
    /// Model name as the provider spells it (`gpt-4.1-mini`, `deepseek-chat`, `llama3.1`, ...).
    pub model: String,
    /// Bearer key; empty for local servers that need none.
    pub api_key: String,
    /// The owner's own Riot ID (`Tên#TAG`): who "tôi / anh" is in the chat and whose history the comp
    /// detail shows. Empty = unknown (the chat then falls back to the last searched player).
    pub owner_riot_id: String,
    /// Server of `owner_riot_id` ("VN2"); empty = guessed from earlier lookups.
    pub owner_region: String,
}

impl std::fmt::Debug for LlmSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LlmSettings")
            .field("base_url", &self.base_url)
            .field("model", &self.model)
            .field("owner_riot_id", &self.owner_riot_id)
            .field("owner_region", &self.owner_region)
            .field("api_key", &if self.api_key.is_empty() { "" } else { "<redacted>" })
            .finish()
    }
}

impl LlmSettings {
    /// A key may only travel over HTTPS, or plain HTTP to this machine (local LLM servers).
    /// Judged on the endpoint as reqwest parses it, so lax spellings (`http:/host`, `http:\\host`)
    /// that still mean plain HTTP are caught; anything unparseable is refused.
    pub fn key_transport_is_safe(&self) -> bool {
        let Ok(url) = reqwest::Url::parse(&self.endpoint()) else { return false };
        match url.scheme() {
            "https" => true,
            "http" => matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")),
            _ => false,
        }
    }

    /// The AI can be used: a model name and an http(s) Base URL with a host (the key may be empty
    /// for local servers). Gates the chat panel and every "Hỏi AI" button.
    pub fn is_configured(&self) -> bool {
        let url_ok = reqwest::Url::parse(self.base_url.trim()).is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.host_str().is_some_and(|h| !h.is_empty()));
        url_ok && !self.model.trim().is_empty()
    }

    /// `{base_url}/chat/completions`, tolerating a trailing slash or a pasted full endpoint.
    pub fn endpoint(&self) -> String {
        let base = self.base_url.trim().trim_end_matches('/');
        if base.ends_with("/chat/completions") { base.to_string() } else { format!("{base}/chat/completions") }
    }

    /// The key to send: `TFT_LLM_API_KEY` when set, else the stored one.
    pub fn effective_api_key(&self) -> String {
        std::env::var("TFT_LLM_API_KEY").ok().filter(|k| !k.trim().is_empty()).unwrap_or_else(|| self.api_key.clone()).trim().to_string()
    }
}

fn settings_file() -> std::path::PathBuf {
    cache_dir().join("llm-settings.json")
}

/// Saved settings, or empty ones when missing/corrupt.
pub fn load_llm_settings() -> LlmSettings {
    std::fs::read(settings_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn save_llm_settings(settings: &LlmSettings) -> Result<()> {
    let dir = cache_dir();
    std::fs::create_dir_all(&dir).with_context(|| format!("không tạo được {}", dir.display()))?;
    let trimmed = LlmSettings {
        base_url: settings.base_url.trim().into(),
        model: settings.model.trim().into(),
        api_key: settings.api_key.trim().into(),
        owner_riot_id: settings.owner_riot_id.trim().into(),
        owner_region: settings.owner_region.trim().to_uppercase(),
    };
    std::fs::write(settings_file(), serde_json::to_vec_pretty(&trimmed)?).context("không ghi được llm-settings.json")
}

#[cfg(test)]
mod tests {
    use super::LlmSettings;

    fn settings(base_url: &str, model: &str, api_key: &str) -> LlmSettings {
        LlmSettings { base_url: base_url.into(), model: model.into(), api_key: api_key.into(), ..Default::default() }
    }

    #[test]
    fn configured_needs_an_http_url_and_a_model() {
        assert!(settings("https://api.openai.com/v1", "gpt-4.1-mini", "k").is_configured());
        // Local servers need no key.
        assert!(settings("http://localhost:11434/v1", "llama3.1", "").is_configured());
        assert!(settings("  https://openrouter.ai/api/v1  ", " m ", "").is_configured());
        assert!(!LlmSettings::default().is_configured());
        assert!(!settings("https://api.openai.com/v1", "   ", "k").is_configured());
        assert!(!settings("   ", "m", "k").is_configured());
        // Not a URL the chat could call.
        assert!(!settings("api.openai.com/v1", "m", "k").is_configured());
        assert!(!settings("ftp://example.com/v1", "m", "k").is_configured());
        assert!(!settings("https://", "m", "k").is_configured());
    }
}
