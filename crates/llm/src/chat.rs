use crate::{agent, redact};
use chalao_core::secrets::SecretStore;
use serde_json::{json, Value};

/// One-shot text chat. Implementations are stateless.
pub trait Chat: Send + Sync {
    fn chat(&self, system: &str, user: &str) -> Result<String, String>;
    fn name(&self) -> String;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderKind {
    OpenAi,
    Gemini,
    Anthropic,
    Ollama,
    LmStudio,
    OpenRouter,
    Groq,
}

impl ProviderKind {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s.to_lowercase().as_str() {
            "openai" => Self::OpenAi,
            "gemini" | "google" => Self::Gemini,
            "anthropic" | "claude" => Self::Anthropic,
            "ollama" => Self::Ollama,
            "lmstudio" | "lm-studio" => Self::LmStudio,
            "openrouter" => Self::OpenRouter,
            "groq" => Self::Groq,
            _ => return None,
        })
    }
    pub fn key_name(&self) -> &'static str {
        match self {
            Self::OpenAi => "openai",
            Self::Gemini => "gemini",
            Self::Anthropic => "anthropic",
            Self::Ollama => "ollama",
            Self::LmStudio => "lmstudio",
            Self::OpenRouter => "openrouter",
            Self::Groq => "groq",
        }
    }
    pub fn needs_key(&self) -> bool {
        !matches!(self, Self::Ollama | Self::LmStudio)
    }
    pub fn default_base(&self) -> &'static str {
        match self {
            Self::OpenAi => "https://api.openai.com/v1",
            Self::Gemini => "https://generativelanguage.googleapis.com/v1beta/openai",
            Self::Anthropic => "https://api.anthropic.com",
            Self::Ollama => "http://localhost:11434/v1",
            Self::LmStudio => "http://localhost:1234/v1",
            Self::OpenRouter => "https://openrouter.ai/api/v1",
            Self::Groq => "https://api.groq.com/openai/v1",
        }
    }
    /// Starting points only; the user can override in config.
    pub fn default_model(&self) -> &'static str {
        match self {
            Self::OpenAi => "gpt-4.1-mini",
            Self::Gemini => "gemini-2.5-flash",
            Self::Anthropic => "claude-sonnet-5-5",
            Self::Ollama => "qwen2.5:7b-instruct",
            Self::LmStudio => "local-model",
            Self::OpenRouter => "openai/gpt-4.1-mini",
            Self::Groq => "llama-3.3-70b-versatile",
        }
    }

    /// Build a client. Keys come from the SecretStore (Credential Manager on Windows).
    pub fn build(&self, base: Option<&str>, model: Option<&str>, secrets: &dyn SecretStore) -> Result<Box<dyn Chat>, String> {
        let key = secrets.get(self.key_name());
        if self.needs_key() && key.is_none() {
            return Err(format!("no API key for {}. Run: chalao key set {}", self.key_name(), self.key_name()));
        }
        let base = base.unwrap_or(self.default_base()).to_string();
        // Never send an API key over cleartext HTTP to a non-local host.
        if key.is_some() && base.starts_with("http://") {
            let host = base.trim_start_matches("http://").split(['/', ':']).next().unwrap_or("");
            if !matches!(host, "localhost" | "127.0.0.1" | "[::1]") {
                return Err(format!("refusing to send an API key over plain http:// to {host}; use https://"));
            }
        }
        let model = model.unwrap_or(self.default_model()).to_string();
        Ok(if *self == Self::Anthropic {
            Box::new(Anthropic { base, model, key: key.unwrap(), timeout: 60 })
        } else {
            Box::new(OpenAiCompat { base, model, key, timeout: 120, label: self.key_name().into() })
        })
    }
}

pub struct OpenAiCompat {
    pub base: String,
    pub model: String,
    pub key: Option<String>,
    pub timeout: u64,
    pub label: String,
}

impl Chat for OpenAiCompat {
    fn name(&self) -> String {
        format!("{}:{}", self.label, self.model)
    }
    fn chat(&self, system: &str, user: &str) -> Result<String, String> {
        let url = format!("{}/chat/completions", self.base.trim_end_matches('/'));
        let body = json!({
            "model": self.model,
            "temperature": 0.1,
            "messages": [
                {"role": "system", "content": system},
                {"role": "user", "content": user}
            ]
        });
        let mut req = agent(self.timeout).post(&url);
        if let Some(k) = &self.key {
            req = req.header("Authorization", &format!("Bearer {k}"));
        }
        let mut resp = req.send_json(&body).map_err(|e| redact(format!("request failed: {e}"), self.key.as_deref()))?;
        let status = resp.status().as_u16();
        let v: Value = resp.body_mut().read_json().map_err(|e| format!("bad response (HTTP {status}): {e}"))?;
        if status >= 400 {
            let msg = v["error"]["message"].as_str().unwrap_or("unknown error");
            return Err(redact(format!("{} HTTP {status}: {msg}", self.label), self.key.as_deref()));
        }
        v["choices"][0]["message"]["content"].as_str().map(|s| s.to_string()).ok_or_else(|| "response had no message content".to_string())
    }
}

pub struct Anthropic {
    pub base: String,
    pub model: String,
    pub key: String,
    pub timeout: u64,
}

impl Chat for Anthropic {
    fn name(&self) -> String {
        format!("anthropic:{}", self.model)
    }
    fn chat(&self, system: &str, user: &str) -> Result<String, String> {
        let url = format!("{}/v1/messages", self.base.trim_end_matches('/'));
        let body = json!({
            "model": self.model,
            "max_tokens": 1024,
            "system": system,
            "messages": [{"role": "user", "content": user}]
        });
        let mut resp = agent(self.timeout)
            .post(&url)
            .header("x-api-key", &self.key)
            .header("anthropic-version", "2023-06-01")
            .send_json(&body)
            .map_err(|e| redact(format!("request failed: {e}"), Some(&self.key)))?;
        let status = resp.status().as_u16();
        let v: Value = resp.body_mut().read_json().map_err(|e| format!("bad response (HTTP {status}): {e}"))?;
        if status >= 400 {
            let msg = v["error"]["message"].as_str().unwrap_or("unknown error");
            return Err(redact(format!("anthropic HTTP {status}: {msg}"), Some(&self.key)));
        }
        v["content"][0]["text"].as_str().map(|s| s.to_string()).ok_or_else(|| "response had no text".to_string())
    }
}

#[cfg(test)]
pub(crate) mod testserver {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc::{channel, Receiver};

    /// One-shot HTTP server: returns the raw request it got via the channel.
    pub fn serve_once(status: u16, body: &'static str) -> (String, Receiver<String>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let mut buf = Vec::new();
            let mut chunk = [0u8; 4096];
            // read headers then body by content-length
            loop {
                let n = s.read(&mut chunk).unwrap();
                buf.extend_from_slice(&chunk[..n]);
                let text = String::from_utf8_lossy(&buf).to_string();
                if let Some(h) = text.find("\r\n\r\n") {
                    let cl = text[..h].to_lowercase().lines().find_map(|l| l.strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0))).unwrap_or(0);
                    if buf.len() >= h + 4 + cl {
                        break;
                    }
                }
                if n == 0 {
                    break;
                }
            }
            let resp = format!("HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            s.write_all(resp.as_bytes()).unwrap();
            let _ = tx.send(String::from_utf8_lossy(&buf).to_string());
        });
        (format!("http://{addr}"), rx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chalao_core::secrets::MemStore;

    #[test]
    fn openai_compat_request_and_parse() {
        let (base, rx) = testserver::serve_once(200, r#"{"choices":[{"message":{"content":"hello"}}]}"#);
        let c = OpenAiCompat { base: format!("{base}/v1"), model: "m".into(), key: Some("sk-secret-123456".into()), timeout: 5, label: "t".into() };
        assert_eq!(c.chat("sys", "usr").unwrap(), "hello");
        let req = rx.recv().unwrap();
        assert!(req.starts_with("POST /v1/chat/completions"));
        assert!(req.to_lowercase().contains("authorization: bearer sk-secret-123456"));
        assert!(req.contains("\"system\"") && req.contains("usr"));
    }

    #[test]
    fn anthropic_request_and_parse() {
        let (base, rx) = testserver::serve_once(200, r#"{"content":[{"type":"text","text":"hi"}]}"#);
        let c = Anthropic { base, model: "claude-x".into(), key: "ak-secret-123456".into(), timeout: 5 };
        assert_eq!(c.chat("sys", "usr").unwrap(), "hi");
        let req = rx.recv().unwrap().to_lowercase();
        assert!(req.starts_with("post /v1/messages"));
        assert!(req.contains("x-api-key: ak-secret-123456") && req.contains("anthropic-version: 2023-06-01"));
    }

    #[test]
    fn http_error_is_reported_without_leaking_key() {
        let (base, _rx) = testserver::serve_once(401, r#"{"error":{"message":"bad key sk-secret-123456"}}"#);
        let c = OpenAiCompat { base, model: "m".into(), key: Some("sk-secret-123456".into()), timeout: 5, label: "t".into() };
        let e = c.chat("s", "u").unwrap_err();
        assert!(e.contains("401"));
        assert!(!e.contains("sk-secret-123456"), "{e}");
    }

    #[test]
    fn refuses_key_over_cleartext_remote_http() {
        let store = MemStore::default();
        store.set("openai", "sk-secret-123456").unwrap();
        let e = ProviderKind::OpenAi.build(Some("http://example.com/v1"), None, &store).err().unwrap();
        assert!(e.contains("plain http"));
        assert!(ProviderKind::OpenAi.build(Some("https://example.com/v1"), None, &store).is_ok());
        assert!(ProviderKind::OpenAi.build(Some("http://localhost:8000/v1"), None, &store).is_ok());
    }

    #[test]
    fn missing_key_is_a_clear_error_and_local_needs_none() {
        let store = MemStore::default();
        let e = ProviderKind::OpenAi.build(None, None, &store).err().unwrap();
        assert!(e.contains("chalao key set openai"));
        assert!(ProviderKind::Ollama.build(None, None, &store).is_ok());
        assert_eq!(ProviderKind::parse("Claude"), Some(ProviderKind::Anthropic));
    }
}
