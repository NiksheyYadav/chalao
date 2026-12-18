use crate::action::Origin;
use std::io::Write;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct AuditEvent {
    pub kind: &'static str, // action | approved | denied_by_user | blocked | stop | say | done | error
    pub origin: Origin,
    pub label: String,
    pub detail: String,
}

pub trait AuditSink {
    fn record(&mut self, ev: &AuditEvent);
}

/// Keeps events in memory (tests).
#[derive(Default)]
pub struct MemAudit(pub Vec<AuditEvent>);
impl AuditSink for MemAudit {
    fn record(&mut self, ev: &AuditEvent) {
        self.0.push(ev.clone());
    }
}

/// Append-only JSON lines. Never logs typed text or screen contents, only
/// action labels (typed text is reduced to a length by `Action::label`).
pub struct JsonlAudit {
    pub path: PathBuf,
}
impl AuditSink for JsonlAudit {
    fn record(&mut self, ev: &AuditEvent) {
        let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        let line = serde_json::json!({
            "ts_ms": ts, "kind": ev.kind, "origin": ev.origin, "label": ev.label, "detail": ev.detail
        });
        if let Some(dir) = self.path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&self.path) {
            let _ = writeln!(f, "{line}");
        }
    }
}
