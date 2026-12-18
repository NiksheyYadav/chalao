use crate::{agent, redact};
use serde_json::Value;
pub use chalao_core::audio::{wav_from_pcm16, Vad};

/// Speech to text. Input is a 16-bit mono PCM WAV file's bytes.
pub trait Transcriber: Send + Sync {
    fn transcribe(&self, wav: &[u8]) -> Result<String, String>;
}

/// Minimal multipart/form-data body builder.
pub(crate) fn multipart(boundary: &str, fields: &[(&str, &str)], file_field: &str, file_name: &str, file: &[u8]) -> Vec<u8> {
    let mut b = Vec::new();
    for (k, v) in fields {
        b.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n").as_bytes());
    }
    b.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{file_field}\"; filename=\"{file_name}\"\r\nContent-Type: audio/wav\r\n\r\n").as_bytes());
    b.extend_from_slice(file);
    b.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    b
}

const HINGLISH_HINT: &str = "Hinglish: Hindi and English mixed, written in Roman script. Example: notepad kholo aur meeting notes likho.";

/// Local whisper.cpp `whisper-server` (fully offline). Start it with e.g.
/// `whisper-server -m ggml-small.bin --port 8178`.
pub struct WhisperCppServer {
    pub base: String,
    pub language: String,
}

impl Default for WhisperCppServer {
    fn default() -> Self {
        Self { base: "http://127.0.0.1:8178".into(), language: "auto".into() }
    }
}

impl Transcriber for WhisperCppServer {
    fn transcribe(&self, wav: &[u8]) -> Result<String, String> {
        let boundary = "----chalao7MA4YWxkTrZu0gW";
        let body = multipart(boundary, &[("response_format", "json"), ("temperature", "0.0"), ("language", &self.language), ("prompt", HINGLISH_HINT)], "file", "audio.wav", wav);
        let mut resp = agent(60)
            .post(&format!("{}/inference", self.base.trim_end_matches('/')))
            .header("Content-Type", &format!("multipart/form-data; boundary={boundary}"))
            .send(&body[..])
            .map_err(|e| format!("whisper server not reachable at {}: {e}", self.base))?;
        let v: Value = resp.body_mut().read_json().map_err(|e| format!("bad whisper response: {e}"))?;
        v["text"].as_str().map(|s| s.trim().to_string()).ok_or_else(|| "whisper response had no text".into())
    }
}

/// OpenAI-compatible `/audio/transcriptions` (OpenAI, Groq, ...).
pub struct OpenAiStt {
    pub base: String,
    pub key: String,
    pub model: String,
}

impl Transcriber for OpenAiStt {
    fn transcribe(&self, wav: &[u8]) -> Result<String, String> {
        let boundary = "----chalao7MA4YWxkTrZu0gW";
        let body = multipart(boundary, &[("model", &self.model), ("response_format", "json"), ("prompt", HINGLISH_HINT)], "file", "audio.wav", wav);
        let mut resp = agent(60)
            .post(&format!("{}/audio/transcriptions", self.base.trim_end_matches('/')))
            .header("Authorization", &format!("Bearer {}", self.key))
            .header("Content-Type", &format!("multipart/form-data; boundary={boundary}"))
            .send(&body[..])
            .map_err(|e| redact(format!("transcription failed: {e}"), Some(&self.key)))?;
        let status = resp.status().as_u16();
        let v: Value = resp.body_mut().read_json().map_err(|e| format!("bad response (HTTP {status}): {e}"))?;
        if status >= 400 {
            return Err(redact(format!("HTTP {status}: {}", v["error"]["message"].as_str().unwrap_or("error")), Some(&self.key)));
        }
        v["text"].as_str().map(|s| s.trim().to_string()).ok_or_else(|| "no text in response".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::testserver;
    use chalao_core::audio::wav_from_pcm16;

    #[test]
    fn whisper_server_roundtrip() {
        let (base, rx) = testserver::serve_once(200, r#"{"text":" notepad kholo "}"#);
        let t = WhisperCppServer { base, language: "auto".into() };
        assert_eq!(t.transcribe(&wav_from_pcm16(&[1, 2, 3], 16000)).unwrap(), "notepad kholo");
        let req = rx.recv().unwrap();
        assert!(req.starts_with("POST /inference"));
        assert!(req.contains("multipart/form-data; boundary="));
        assert!(req.contains("name=\"file\"") && req.contains("Hinglish"));
    }

    #[test]
    fn openai_stt_roundtrip_and_no_key_leak() {
        let (base, rx) = testserver::serve_once(200, r#"{"text":"hello"}"#);
        let t = OpenAiStt { base, key: "sk-secret-123456".into(), model: "whisper-1".into() };
        assert_eq!(t.transcribe(&wav_from_pcm16(&[1], 16000)).unwrap(), "hello");
        assert!(rx.recv().unwrap().starts_with("POST /audio/transcriptions"));
        let (base2, _r) = testserver::serve_once(401, r#"{"error":{"message":"nope sk-secret-123456"}}"#);
        let e = OpenAiStt { base: base2, key: "sk-secret-123456".into(), model: "m".into() }.transcribe(&[0]).unwrap_err();
        assert!(!e.contains("sk-secret-123456"));
    }
}
