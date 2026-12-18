//! chalao-llm: model + speech-to-text clients. Blocking HTTP (ureq), no async
//! runtime, so the exe stays small. Works with OpenAI, Gemini (OpenAI-compat
//! endpoint), Ollama, LM Studio, OpenRouter, Groq via one client, plus Anthropic.

pub mod chat;
pub mod model;
pub mod stt;

pub use chat::{Anthropic, Chat, OpenAiCompat, ProviderKind};
pub use model::LlmModel;
pub use stt::{wav_from_pcm16, OpenAiStt, Transcriber, Vad, WhisperCppServer};

/// Remove a secret from an error string before it can reach logs/UI.
pub(crate) fn redact(msg: String, secret: Option<&str>) -> String {
    match secret {
        Some(s) if s.len() >= 6 => msg.replace(s, "***"),
        _ => msg,
    }
}

pub(crate) fn agent(timeout_secs: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(timeout_secs)))
        .http_status_as_error(false)
        .build()
        .into()
}
