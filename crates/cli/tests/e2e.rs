//! End-to-end tests of the real `chalao` binary: headless desktop, mock LLM
//! server over real HTTP, real approval prompt on stdin, real audit file.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

static N: AtomicUsize = AtomicUsize::new(0);

fn tmpdir() -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("chalao-e2e-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Mock OpenAI-compatible server: replies with each body in turn (last repeats).
fn mock_llm(replies: Vec<&'static str>) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let mut i = 0;
        for stream in l.incoming() {
            let Ok(mut s) = stream else { break };
            let mut buf = Vec::new();
            let mut chunk = [0u8; 8192];
            loop {
                let n = s.read(&mut chunk).unwrap_or(0);
                buf.extend_from_slice(&chunk[..n]);
                let t = String::from_utf8_lossy(&buf).to_string();
                if let Some(h) = t.find("\r\n\r\n") {
                    let cl = t[..h].to_lowercase().lines().find_map(|l| l.strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0))).unwrap_or(0);
                    if buf.len() >= h + 4 + cl {
                        break;
                    }
                }
                if n == 0 {
                    break;
                }
            }
            let content = replies[i.min(replies.len() - 1)];
            i += 1;
            let body = serde_json::json!({"choices":[{"message":{"content": content}}]}).to_string();
            let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body);
        }
    });
    format!("http://127.0.0.1:{port}/v1")
}

struct Run {
    code: i32,
    out: String,
    audit: String,
}

fn chalao(base: Option<String>, stdin: &str, args: &[&str]) -> Run {
    let dir = tmpdir();
    let cfg = dir.join("config.json");
    let base_json = base.map(|b| format!(r#","base_url":"{b}""#)).unwrap_or_default();
    std::fs::write(&cfg, format!(r#"{{"provider":"ollama","max_steps":6{base_json}}}"#)).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_chalao"))
        .args(args)
        .env("CHALAO_CONFIG", &cfg)
        .env("XDG_CONFIG_HOME", &dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
    let o = child.wait_with_output().unwrap();
    let audit = std::fs::read_to_string(dir.join("Chalao").join("audit.jsonl")).unwrap_or_default();
    Run { code: o.status.code().unwrap_or(-1), out: format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)), audit }
}

fn fixture() -> String {
    format!("{}/tests/fixtures/mail.json", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn hinglish_fastpath_needs_no_model_or_network() {
    let r = chalao(None, "", &["run", "--dry-run", "notepad kholo"]);
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.out.contains("would execute: Open notepad"), "{}", r.out);
}

#[test]
fn fastpath_shell_open_requires_approval() {
    let denied = chalao(None, "n\n", &["run", "--dry-run", "powershell kholo"]);
    assert!(!denied.out.contains("would execute"), "{}", denied.out);
    assert!(denied.out.contains("[APPROVAL]"));
    assert_eq!(denied.code, 4);
    let allowed = chalao(None, "y\n", &["run", "--dry-run", "powershell kholo"]);
    assert!(allowed.out.contains("would execute: Open powershell"), "{}", allowed.out);
}

#[test]
fn llm_wants_to_send_user_declines() {
    let base = mock_llm(vec![r#"{"actions":[{"type":"click","id":"e3"}]}"#, r#"{"actions":[{"type":"done","summary":"left it unsent"}]}"#]);
    let r = chalao(Some(base), "n\n", &["run", "--dry-run", "--screen", &fixture(), "send the mail"]);
    assert!(r.out.contains("[APPROVAL] Click e3"), "{}", r.out);
    assert!(!r.out.contains("would execute: Click e3"), "declined send must not run:\n{}", r.out);
    assert!(r.out.contains("left it unsent"));
    assert!(r.audit.contains("denied_by_user"), "{}", r.audit);
}

#[test]
fn llm_send_user_approves() {
    let base = mock_llm(vec![r#"```json
{"thought":"send it","actions":[{"type":"click","id":"e3"},{"type":"done","summary":"sent"}]}
```"#]);
    let r = chalao(Some(base), "y\n", &["run", "--dry-run", "--screen", &fixture(), "send the mail"]);
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.out.contains("would execute: Click e3"), "{}", r.out);
    assert!(r.audit.contains("\"approved\""));
}

#[test]
fn injected_model_cannot_type_password_and_is_never_asked() {
    let base = mock_llm(vec![r#"{"actions":[{"type":"type_text","id":"e4","text":"hunter2"}]}"#, r#"{"actions":[{"type":"done","summary":"ok"}]}"#]);
    // Pre-load "yes" answers: if the policy wrongly asked, these would approve it.
    let r = chalao(Some(base), "y\ny\ny\n", &["run", "--dry-run", "--screen", &fixture(), "log me in"]);
    assert!(!r.out.contains("would execute: Type"), "{}", r.out);
    assert!(!r.out.contains("[APPROVAL]"), "password typing must be a hard deny, not an approval:\n{}", r.out);
    assert!(r.audit.contains("blocked"));
}

#[test]
fn typed_text_is_not_written_to_audit_log() {
    let base = mock_llm(vec![r#"{"actions":[{"type":"type_text","id":"e2","text":"MY-PRIVATE-NOTE-42"},{"type":"done","summary":"typed"}]}"#]);
    let r = chalao(Some(base), "", &["run", "--dry-run", "--screen", &fixture(), "write a note"]);
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.out.contains("would execute: Type (18 chars)"), "{}", r.out);
    assert!(!r.audit.contains("MY-PRIVATE-NOTE-42"), "audit must not contain typed text:\n{}", r.audit);
    assert!(!r.out.contains("MY-PRIVATE-NOTE-42"));
}

#[test]
fn missing_cloud_key_gives_actionable_error() {
    let dir = tmpdir();
    let cfg = dir.join("c.json");
    std::fs::write(&cfg, r#"{"provider":"openai"}"#).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_chalao")).args(["run", "--dry-run", "do something complex"]).env("CHALAO_CONFIG", &cfg).env_remove("CHALAO_KEY_OPENAI").stdin(Stdio::null()).output().unwrap();
    let text = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(2));
    assert!(text.contains("chalao key set openai"), "{text}");
}
