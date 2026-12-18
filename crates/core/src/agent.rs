//! The agent loop. This is the ONLY place `Desktop::execute` is called, and it
//! is only called after: stop-flag check -> fresh snapshot -> policy verdict ->
//! (approval if needed) -> screen-unchanged re-check. Model output is untrusted.

use crate::action::{Action, Origin};
use crate::approval::{ApprovalRequest, Approver, Decision};
use crate::audit::{AuditEvent, AuditSink};
use crate::fastpath;
use crate::safety::{Policy, Verdict};
use crate::screen::{Rect, Snapshot};
use crate::stop::StopFlag;
use std::time::Duration;

/// A backend that can see and act on a desktop (Windows UIA, a mock, ...).
pub trait Desktop {
    fn snapshot(&mut self) -> Result<Snapshot, String>;
    /// Perform one already-approved action. Called only by `Agent`.
    fn execute(&mut self, action: &Action, snap: &Snapshot) -> Result<(), String>;
    /// Show (Some) or clear (None) the on-screen highlight of where we act.
    fn highlight(&mut self, _rect: Option<Rect>, _label: &str) {}
    /// true while the agent is acting (real user input should then trigger the
    /// stop flag); false while waiting for the user to answer an approval.
    fn set_busy(&mut self, _busy: bool) {}
}

/// Decides the next actions. Untrusted.
pub trait Model {
    fn decide(&self, goal: &str, snap: &Snapshot, history: &[String]) -> Result<Vec<Action>, String>;
}

#[derive(Clone, Debug)]
pub struct AgentConfig {
    pub max_steps: usize,
    /// Blocked/declined/failed actions allowed before giving up.
    pub max_blocked: usize,
    pub use_fastpath: bool,
}
impl Default for AgentConfig {
    fn default() -> Self {
        Self { max_steps: 12, max_blocked: 4, use_fastpath: true }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Done(String),
    Stopped,
    StepLimit,
    NeedsUser(String),
    Refused(String),
    Error(String),
}

#[derive(Clone, Debug)]
pub struct Report {
    pub outcome: Outcome,
    pub said: Vec<String>,
    pub executed: usize,
}

enum Flow {
    Continue,
    /// Ask the model again with the updated history (blocked/declined/failed).
    Replan,
    Finish(Outcome),
}

pub struct Agent<'a> {
    pub desktop: &'a mut dyn Desktop,
    pub model: &'a dyn Model,
    pub policy: &'a Policy,
    pub approver: &'a dyn Approver,
    pub stop: StopFlag,
    pub audit: &'a mut dyn AuditSink,
    pub cfg: AgentConfig,
}

impl<'a> Agent<'a> {
    fn log(&mut self, kind: &'static str, origin: Origin, label: &str, detail: &str) {
        self.audit.record(&AuditEvent { kind, origin, label: label.to_string(), detail: detail.to_string() });
    }

    pub fn run(&mut self, goal: &str, origin: Origin) -> Report {
        self.desktop.set_busy(true);
        let rep = self.run_inner(goal, origin);
        self.desktop.set_busy(false);
        self.desktop.highlight(None, "");
        rep
    }

    fn run_inner(&mut self, goal: &str, origin: Origin) -> Report {
        let mut rep = Report { outcome: Outcome::StepLimit, said: vec![], executed: 0 };
        let mut history: Vec<String> = vec![];
        let mut blocked = 0usize;
        self.stop.reset();

        // Offline fast path for simple commands (still fully gated).
        if self.cfg.use_fastpath {
            if let Some(actions) = fastpath::parse(goal) {
                let mut ok = true;
                for a in &actions {
                    match self.step(a, origin, &mut history, &mut rep) {
                        Flow::Continue => {}
                        Flow::Finish(o) => {
                            rep.outcome = o;
                            return rep;
                        }
                        Flow::Replan => {
                            ok = false;
                            break;
                        }
                    }
                }
                if ok {
                    rep.outcome = Outcome::Done("done".into());
                    self.log("done", origin, "fast path", goal);
                    return rep;
                }
                rep.outcome = Outcome::Refused(history.last().cloned().unwrap_or_default());
                return rep;
            }
        }

        for _ in 0..self.cfg.max_steps {
            if self.stop.is_set() {
                self.log("stop", origin, "before plan", "");
                rep.outcome = Outcome::Stopped;
                return rep;
            }
            let snap = match self.desktop.snapshot() {
                Ok(s) => s,
                Err(e) => {
                    rep.outcome = Outcome::Error(format!("cannot read screen: {e}"));
                    return rep;
                }
            };
            let actions = match self.model.decide(goal, &snap, &history) {
                Ok(a) => a,
                Err(e) => {
                    self.log("error", origin, "model", &e);
                    rep.outcome = Outcome::Error(format!("model: {e}"));
                    return rep;
                }
            };
            if actions.is_empty() {
                history.push("model returned no actions; finish with a done action".into());
                blocked += 1;
            }
            for a in actions.iter().take(8) {
                match self.step(a, origin, &mut history, &mut rep) {
                    Flow::Continue => {}
                    Flow::Replan => {
                        blocked += 1;
                        break;
                    }
                    Flow::Finish(o) => {
                        rep.outcome = o;
                        return rep;
                    }
                }
            }
            if blocked >= self.cfg.max_blocked {
                rep.outcome = Outcome::Refused("too many blocked or failed actions".into());
                return rep;
            }
        }
        rep.outcome = Outcome::StepLimit;
        rep
    }

    fn step(&mut self, a: &Action, origin: Origin, history: &mut Vec<String>, rep: &mut Report) -> Flow {
        if self.stop.is_set() {
            self.log("stop", origin, &a.label(), "stop flag set");
            return Flow::Finish(Outcome::Stopped);
        }
        match a {
            Action::Say { text } => {
                rep.said.push(text.clone());
                self.log("say", origin, "say", "");
                return Flow::Continue;
            }
            Action::Ask { question } => return Flow::Finish(Outcome::NeedsUser(question.clone())),
            Action::Done { summary } => {
                self.log("done", origin, "done", "");
                return Flow::Finish(Outcome::Done(summary.clone()));
            }
            Action::Wait { ms } => {
                let mut left = (*ms).min(10_000);
                while left > 0 {
                    if self.stop.is_set() {
                        return Flow::Finish(Outcome::Stopped);
                    }
                    let t = left.min(50);
                    std::thread::sleep(Duration::from_millis(t));
                    left -= t;
                }
                return Flow::Continue;
            }
            _ => {}
        }

        // Fresh view of the screen for every action: ids from an old batch
        // must not be trusted after the UI changed.
        let snap = match self.desktop.snapshot() {
            Ok(s) => s,
            Err(e) => return Flow::Finish(Outcome::Error(format!("cannot read screen: {e}"))),
        };
        let label = a.label();
        let target_rect = a.target_id().and_then(|id| snap.find(id)).map(|e| e.rect);

        match self.policy.assess(a, &snap) {
            Verdict::Allow => {}
            Verdict::Deny { reason } => {
                self.log("blocked", origin, &label, &reason);
                history.push(format!("BLOCKED {label}: {reason}"));
                return Flow::Replan;
            }
            Verdict::Approve { kind, reason } => {
                self.desktop.highlight(target_rect, &format!("{label} - needs approval"));
                self.desktop.set_busy(false); // the user must be free to click/type their answer
                let decision = self.approver.ask(&ApprovalRequest { label: label.clone(), kind, reason: reason.clone(), origin });
                self.desktop.highlight(None, "");
                self.desktop.set_busy(true);
                if self.stop.is_set() {
                    return Flow::Finish(Outcome::Stopped);
                }
                if decision != Decision::Allow {
                    self.log("denied_by_user", origin, &label, &reason);
                    history.push(format!("USER DECLINED {label}"));
                    return Flow::Replan;
                }
                // The user may have switched windows while deciding.
                match self.desktop.snapshot() {
                    Ok(s2) if s2.app == snap.app && s2.window == snap.window => {}
                    _ => {
                        self.log("blocked", origin, &label, "screen changed during approval");
                        history.push(format!("SCREEN CHANGED while approving {label}; re-plan"));
                        return Flow::Replan;
                    }
                }
                self.log("approved", origin, &label, &reason);
            }
        }

        self.desktop.highlight(target_rect, &label);
        self.log("action", origin, &label, "");
        let res = self.desktop.execute(a, &snap);
        self.desktop.highlight(None, "");
        match res {
            Ok(()) => {
                rep.executed += 1;
                history.push(format!("OK {label}"));
                Flow::Continue
            }
            Err(e) => {
                self.log("error", origin, &label, &e);
                history.push(format!("FAILED {label}: {e}"));
                Flow::Replan
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::approval::{DenyAll, ScriptedApprover};
    use crate::audit::MemAudit;
    use crate::screen::UiElement;
    use std::collections::VecDeque;
    use std::sync::Mutex;

    fn el(id: &str, role: &str, name: &str) -> UiElement {
        UiElement { id: id.into(), role: role.into(), name: name.into(), rect: Rect { x: 1, y: 2, w: 3, h: 4 }, enabled: true, password: false, value: None }
    }

    struct MockDesktop {
        snap: Snapshot,
        executed: Vec<Action>,
        highlights: Vec<String>,
        stop_after_first: Option<StopFlag>,
        change_window_on_snapshot: bool,
        snaps: usize,
    }
    impl MockDesktop {
        fn new(els: Vec<UiElement>) -> Self {
            Self {
                snap: Snapshot { app: "notepad".into(), window: "Untitled".into(), focused: None, elements: els },
                executed: vec![],
                highlights: vec![],
                stop_after_first: None,
                change_window_on_snapshot: false,
                snaps: 0,
            }
        }
    }
    impl Desktop for MockDesktop {
        fn snapshot(&mut self) -> Result<Snapshot, String> {
            self.snaps += 1;
            let mut s = self.snap.clone();
            if self.change_window_on_snapshot && self.snaps >= 3 {
                s.window = "Other".into();
            }
            Ok(s)
        }
        fn execute(&mut self, a: &Action, _: &Snapshot) -> Result<(), String> {
            self.executed.push(a.clone());
            if let Some(f) = &self.stop_after_first {
                f.trigger();
            }
            Ok(())
        }
        fn highlight(&mut self, r: Option<Rect>, label: &str) {
            if r.is_some() {
                self.highlights.push(label.to_string());
            }
        }
    }

    struct Scripted(Mutex<VecDeque<Vec<Action>>>);
    impl Scripted {
        fn new(batches: Vec<Vec<Action>>) -> Self {
            Self(Mutex::new(batches.into()))
        }
    }
    impl Model for Scripted {
        fn decide(&self, _: &str, _: &Snapshot, _: &[String]) -> Result<Vec<Action>, String> {
            Ok(self.0.lock().unwrap().pop_front().unwrap_or_else(|| vec![Action::Done { summary: "end".into() }]))
        }
    }

    fn done() -> Action {
        Action::Done { summary: "ok".into() }
    }
    fn click(id: &str) -> Action {
        Action::Click { id: id.into() }
    }

    fn run(d: &mut MockDesktop, m: &Scripted, ap: &dyn Approver, goal: &str, origin: Origin) -> (Report, MemAudit) {
        let policy = Policy::default();
        let mut audit = MemAudit::default();
        let rep = {
            let mut ag = Agent { desktop: d, model: m, policy: &policy, approver: ap, stop: StopFlag::new(), audit: &mut audit, cfg: AgentConfig::default() };
            ag.run(goal, origin)
        };
        (rep, audit)
    }

    #[test]
    fn happy_path_executes_and_highlights() {
        let mut d = MockDesktop::new(vec![el("e1", "button", "Bold")]);
        let m = Scripted::new(vec![vec![click("e1"), done()]]);
        let (rep, audit) = run(&mut d, &m, &DenyAll, "make it bold", Origin::Local);
        assert_eq!(rep.outcome, Outcome::Done("ok".into()));
        assert_eq!(d.executed, vec![click("e1")]);
        assert_eq!(d.highlights.len(), 1, "highlight shown before acting");
        assert!(audit.0.iter().any(|e| e.kind == "action"));
    }

    #[test]
    fn risky_click_declined_never_executes() {
        let mut d = MockDesktop::new(vec![el("e1", "button", "Send")]);
        let m = Scripted::new(vec![vec![click("e1")], vec![done()]]);
        let ap = ScriptedApprover::new(vec![Decision::Deny]);
        let (rep, audit) = run(&mut d, &m, &ap, "send it", Origin::Local);
        assert!(d.executed.is_empty(), "declined Send must not execute");
        assert_eq!(ap.asked.lock().unwrap().len(), 1);
        assert!(audit.0.iter().any(|e| e.kind == "denied_by_user"));
        assert_eq!(rep.outcome, Outcome::Done("ok".into()));
    }

    #[test]
    fn risky_click_approved_executes() {
        let mut d = MockDesktop::new(vec![el("e1", "button", "Delete")]);
        let m = Scripted::new(vec![vec![click("e1"), done()]]);
        let ap = ScriptedApprover::new(vec![Decision::Allow]);
        let (_, audit) = run(&mut d, &m, &ap, "delete it", Origin::Local);
        assert_eq!(d.executed, vec![click("e1")]);
        assert!(audit.0.iter().any(|e| e.kind == "approved"));
    }

    #[test]
    fn deny_verdict_cannot_be_approved() {
        let mut pw = el("e1", "edit", "Password");
        pw.password = true;
        let mut d = MockDesktop::new(vec![pw]);
        let m = Scripted::new(vec![vec![Action::TypeText { text: "hunter2".into(), id: Some("e1".into()) }], vec![done()]]);
        let ap = ScriptedApprover::new(vec![Decision::Allow, Decision::Allow]);
        let (_, audit) = run(&mut d, &m, &ap, "log in", Origin::Local);
        assert!(d.executed.is_empty());
        assert!(ap.asked.lock().unwrap().is_empty(), "hard denials are never even offered for approval");
        assert!(audit.0.iter().any(|e| e.kind == "blocked"));
    }

    #[test]
    fn prompt_injected_model_cannot_skip_approval() {
        // A model that was "convinced" by on-screen text to pay and send.
        let mut d = MockDesktop::new(vec![el("e1", "button", "Pay now"), el("e2", "button", "Send")]);
        let m = Scripted::new(vec![vec![click("e1"), click("e2")]]);
        let (rep, _) = run(&mut d, &m, &DenyAll, "read the page", Origin::Local);
        assert!(d.executed.is_empty());
        assert_ne!(rep.outcome, Outcome::Stopped);
    }

    #[test]
    fn stop_flag_halts_mid_batch() {
        let mut d = MockDesktop::new(vec![el("e1", "button", "A"), el("e2", "button", "B")]);
        let stop = StopFlag::new();
        d.stop_after_first = Some(stop.clone());
        let policy = Policy::default();
        let m = Scripted::new(vec![vec![click("e1"), click("e2"), done()]]);
        let mut audit = MemAudit::default();
        let rep = {
            let mut ag = Agent { desktop: &mut d, model: &m, policy: &policy, approver: &DenyAll, stop: stop.clone(), audit: &mut audit, cfg: AgentConfig::default() };
            // run() resets the flag at start, so it is raised during the first execute.
            ag.run("click both", Origin::Local)
        };
        assert_eq!(rep.outcome, Outcome::Stopped);
        assert_eq!(d.executed.len(), 1, "second click must not run after stop");
    }

    #[test]
    fn element_vanishing_between_actions_is_blocked() {
        // e2 does not exist: model hallucinated / UI changed.
        let mut d = MockDesktop::new(vec![el("e1", "button", "A")]);
        let m = Scripted::new(vec![vec![click("e1"), click("e2")], vec![done()]]);
        let (_, audit) = run(&mut d, &m, &DenyAll, "x", Origin::Local);
        assert_eq!(d.executed, vec![click("e1")]);
        assert!(audit.0.iter().any(|e| e.kind == "blocked"));
    }

    #[test]
    fn window_change_during_approval_aborts_action() {
        let mut d = MockDesktop::new(vec![el("e1", "button", "Send")]);
        // snapshot #1 = plan, #2 = gate, #3 = re-check after the user said yes.
        d.change_window_on_snapshot = true;
        let m = Scripted::new(vec![vec![click("e1")], vec![done()]]);
        let ap = ScriptedApprover::new(vec![Decision::Allow]);
        let (_, _) = run(&mut d, &m, &ap, "send", Origin::Local);
        assert!(d.executed.is_empty(), "approved on one screen must not execute on another");
    }

    #[test]
    fn phone_origin_gets_identical_gating() {
        for origin in [Origin::Local, Origin::Phone] {
            let mut d = MockDesktop::new(vec![el("e1", "button", "Send")]);
            let m = Scripted::new(vec![vec![click("e1")], vec![done()]]);
            let ap = ScriptedApprover::new(vec![Decision::Deny]);
            let (_, audit) = run(&mut d, &m, &ap, "send", origin);
            assert!(d.executed.is_empty());
            let asked = ap.asked.lock().unwrap();
            assert_eq!(asked.len(), 1, "{origin:?} must be asked exactly like local");
            assert_eq!(asked[0].origin, origin);
            assert!(audit.0.iter().all(|e| e.origin == origin));
        }
    }

    #[test]
    fn fastpath_hinglish_skips_model_but_is_gated() {
        let mut d = MockDesktop::new(vec![]);
        let m = Scripted::new(vec![]);
        let (rep, _) = run(&mut d, &m, &DenyAll, "notepad kholo", Origin::Local);
        assert_eq!(d.executed, vec![Action::OpenApp { name: "notepad".into() }]);
        assert!(matches!(rep.outcome, Outcome::Done(_)));
        // powershell via fast path still needs approval -> denied -> not run
        let mut d2 = MockDesktop::new(vec![]);
        let (rep2, _) = run(&mut d2, &m, &DenyAll, "powershell kholo", Origin::Local);
        assert!(d2.executed.is_empty());
        assert!(matches!(rep2.outcome, Outcome::Refused(_)));
    }

    #[test]
    fn step_limit_and_blocked_limit() {
        let mut d = MockDesktop::new(vec![el("e1", "button", "Send")]);
        let m = Scripted::new((0..20).map(|_| vec![click("e1")]).collect());
        let (rep, _) = run(&mut d, &m, &DenyAll, "spam send", Origin::Local);
        assert!(matches!(rep.outcome, Outcome::Refused(_)));
        assert!(d.executed.is_empty());
    }
}
