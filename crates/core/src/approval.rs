use crate::action::Origin;
use crate::safety::RiskKind;
use std::collections::VecDeque;
use std::sync::Mutex;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApprovalRequest {
    pub label: String,
    pub kind: RiskKind,
    pub reason: String,
    /// Shown to the user ("from your phone"); never changes the verdict.
    pub origin: Origin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Deny,
}

/// Asks a human. Must block until answered. Implementations must default to
/// Deny on timeout/error.
pub trait Approver: Send + Sync {
    fn ask(&self, req: &ApprovalRequest) -> Decision;
}

/// Denies everything. Default for unattended/headless runs.
pub struct DenyAll;
impl Approver for DenyAll {
    fn ask(&self, _: &ApprovalRequest) -> Decision {
        Decision::Deny
    }
}

/// Terminal prompt. Anything but an explicit "y"/"yes"/"haan"/"ha" is Deny.
pub struct StdinApprover;
impl Approver for StdinApprover {
    fn ask(&self, req: &ApprovalRequest) -> Decision {
        use std::io::{BufRead, Write};
        eprint!("\n[APPROVAL] {} ({:?}: {}) from {:?}. Allow? [y/N] ", req.label, req.kind, req.reason, req.origin);
        let _ = std::io::stderr().flush();
        let mut line = String::new();
        if std::io::stdin().lock().read_line(&mut line).is_err() {
            return Decision::Deny;
        }
        match line.trim().to_lowercase().as_str() {
            "y" | "yes" | "haan" | "ha" | "han" => Decision::Allow,
            _ => Decision::Deny,
        }
    }
}

/// Test helper: answers from a queue, then Deny. Records what it was asked.
pub struct ScriptedApprover {
    answers: Mutex<VecDeque<Decision>>,
    pub asked: Mutex<Vec<ApprovalRequest>>,
}
impl ScriptedApprover {
    pub fn new(answers: Vec<Decision>) -> Self {
        Self { answers: Mutex::new(answers.into()), asked: Mutex::new(vec![]) }
    }
}
impl Approver for ScriptedApprover {
    fn ask(&self, req: &ApprovalRequest) -> Decision {
        self.asked.lock().unwrap().push(req.clone());
        self.answers.lock().unwrap().pop_front().unwrap_or(Decision::Deny)
    }
}
