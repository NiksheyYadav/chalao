use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// openai | gemini | anthropic | ollama | lmstudio | openrouter | groq
    pub provider: String,
    pub model: Option<String>,
    pub base_url: Option<String>,
    /// none | whisper_cpp | openai
    pub stt: String,
    pub stt_base_url: Option<String>,
    pub stt_model: String,
    pub speak: bool,
    pub max_steps: usize,
}

impl Default for Config {
    fn default() -> Self {
        // Default = free, offline, no key: Ollama on this PC.
        Self { provider: "ollama".into(), model: None, base_url: None, stt: "none".into(), stt_base_url: None, stt_model: "whisper-1".into(), speak: false, max_steps: 12 }
    }
}

pub fn data_dir() -> PathBuf {
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config"))).unwrap_or_else(|| PathBuf::from("."));
    base.join("Chalao")
}

pub fn config_path() -> PathBuf {
    std::env::var_os("CHALAO_CONFIG").map(PathBuf::from).unwrap_or_else(|| data_dir().join("config.json"))
}

pub fn audit_path() -> PathBuf {
    data_dir().join("audit.jsonl")
}

pub fn load(path: &PathBuf) -> Result<Config, String> {
    match std::fs::read_to_string(path) {
        Ok(s) => serde_json::from_str(&s).map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}
