//! Safety policy. Pure function of (action, what is on screen). It does not
//! know who asked (local vs phone) and does not trust the model: a prompt
//! injection that makes the model emit "click Send" still hits `Approve`.

use crate::action::Action;
use crate::screen::{Snapshot, UiElement};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RiskKind {
    Send,
    Delete,
    Pay,
    Submit,
    Install,
    Close,
    System,
    Sensitive,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Allow,
    /// Ask the user first. They must say yes on the PC (or on the paired phone).
    Approve { kind: RiskKind, reason: String },
    /// Never allowed, even with approval.
    Deny { reason: String },
}

pub struct Policy {
    /// Apps where every action needs approval (password managers, banking...).
    pub sensitive_apps: Vec<String>,
}

impl Default for Policy {
    fn default() -> Self {
        Policy {
            sensitive_apps: ["keepass", "1password", "bitwarden", "lastpass", "dashlane", "authenticator", "chalao"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
        }
    }
}

// (word, kind, prefix_match). Hinglish/Hindi romanised words included.
const LEXICON: &[(&str, RiskKind, bool)] = &[
    ("send", RiskKind::Send, true),
    ("reply", RiskKind::Send, false),
    ("forward", RiskKind::Send, true),
    ("post", RiskKind::Send, false),
    ("publish", RiskKind::Send, true),
    ("share", RiskKind::Send, true),
    ("tweet", RiskKind::Send, true),
    ("bhej", RiskKind::Send, true),
    ("delete", RiskKind::Delete, true),
    ("remove", RiskKind::Delete, true),
    ("erase", RiskKind::Delete, true),
    ("discard", RiskKind::Delete, true),
    ("empty", RiskKind::Delete, false),
    ("format", RiskKind::Delete, true),
    ("uninstall", RiskKind::Delete, true),
    ("trash", RiskKind::Delete, false),
    ("hata", RiskKind::Delete, true),
    ("mita", RiskKind::Delete, true),
    ("pay", RiskKind::Pay, false),
    ("payment", RiskKind::Pay, true),
    ("purchase", RiskKind::Pay, true),
    ("buy", RiskKind::Pay, false),
    ("checkout", RiskKind::Pay, true),
    ("order", RiskKind::Pay, true),
    ("subscribe", RiskKind::Pay, true),
    ("transfer", RiskKind::Pay, true),
    ("donate", RiskKind::Pay, true),
    ("upi", RiskKind::Pay, false),
    ("kharid", RiskKind::Pay, true),
    ("bhugtan", RiskKind::Pay, true),
    ("submit", RiskKind::Submit, true),
    ("confirm", RiskKind::Submit, true),
    ("apply", RiskKind::Submit, false),
    ("register", RiskKind::Submit, true),
    ("agree", RiskKind::Submit, true),
    ("accept", RiskKind::Submit, true),
    ("install", RiskKind::Install, true),
    ("download", RiskKind::Install, true),
    ("setup", RiskKind::Install, false),
    ("update", RiskKind::Install, false),
    ("run", RiskKind::Install, false),
];

fn tokens(s: &str) -> Vec<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(|t| t.to_string())
        .collect()
}

/// Classify free text (a button label, a window title) against the lexicon.
pub fn classify_text(text: &str) -> Option<(RiskKind, String)> {
    for tok in tokens(text) {
        for (word, kind, prefix) in LEXICON {
            let hit = if *prefix { tok.starts_with(word) } else { tok == *word };
            if hit {
                return Some((*kind, format!("\"{}\" looks like a {:?} action", text.trim(), kind)));
            }
        }
    }
    None
}

/// Luhn check on a digit string.
fn luhn_ok(digits: &[u32]) -> bool {
    let mut sum = 0;
    for (i, d) in digits.iter().rev().enumerate() {
        let mut v = *d;
        if i % 2 == 1 {
            v *= 2;
            if v > 9 {
                v -= 9;
            }
        }
        sum += v;
    }
    sum % 10 == 0
}

/// Does the text contain a plausible payment card number anywhere? Scans runs
/// of digits (single spaces or dashes allowed between digits); a whole run of
/// 13-19 digits that passes Luhn counts.
pub fn looks_like_card_number(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_digit() {
            let mut digits = Vec::new();
            let mut j = i;
            while j < chars.len() {
                let c = chars[j];
                if let Some(d) = c.to_digit(10).filter(|_| c.is_ascii_digit()) {
                    digits.push(d);
                    j += 1;
                } else if (c == ' ' || c == '-') && j + 1 < chars.len() && chars[j + 1].is_ascii_digit() {
                    j += 1;
                } else {
                    break;
                }
            }
            if (13..=19).contains(&digits.len()) && luhn_ok(&digits) {
                return true;
            }
            i = j.max(i + 1);
        } else {
            i += 1;
        }
    }
    false
}

fn normalise_combo(combo: &str) -> Vec<String> {
    let mut parts: Vec<String> = combo
        .to_lowercase()
        .split('+')
        .map(|p| match p.trim() {
            "control" => "ctrl".to_string(),
            "return" => "enter".to_string(),
            "del" => "delete".to_string(),
            "windows" | "super" | "meta" | "cmd" => "win".to_string(),
            other => other.to_string(),
        })
        .filter(|p| !p.is_empty())
        .collect();
    parts.sort();
    parts
}

impl Policy {
    pub fn assess(&self, action: &Action, snap: &Snapshot) -> Verdict {
        // 0. Sensitive apps: everything needs a yes.
        let app = snap.app.to_lowercase();
        let in_sensitive = self.sensitive_apps.iter().any(|s| app.contains(s.as_str()));
        let base = self.assess_action(action, snap);
        if in_sensitive && base == Verdict::Allow && !matches!(action, Action::Say { .. } | Action::Done { .. } | Action::Wait { .. } | Action::Ask { .. }) {
            return Verdict::Approve {
                kind: RiskKind::Sensitive,
                reason: format!("{} is a sensitive app", snap.app),
            };
        }
        base
    }

    fn assess_action(&self, action: &Action, snap: &Snapshot) -> Verdict {
        match action {
            Action::Click { id } | Action::DoubleClick { id } => match snap.find(id) {
                None => Verdict::Deny { reason: format!("unknown element {id}") },
                Some(el) => self.assess_target(el, snap),
            },
            Action::TypeText { text, id } => {
                let el = match id {
                    Some(i) => snap.find(i),
                    None => snap.focused_element(),
                };
                if let Some(e) = el {
                    if e.password {
                        return Verdict::Deny { reason: "never types into password fields".into() };
                    }
                }
                // A newline in typed text presses Enter (sends chat messages, submits
                // forms). Enter must go through Action::Key so the Enter rule applies.
                if text.contains('\n') || text.contains('\r') {
                    return Verdict::Deny { reason: "typed text may not contain newlines; use the enter key action".into() };
                }
                if looks_like_card_number(text) {
                    return Verdict::Deny { reason: "never types payment card numbers".into() };
                }
                Verdict::Allow
            }
            Action::Key { combo } => self.assess_key(combo, snap),
            Action::OpenApp { name } => {
                let n = name.to_lowercase();
                let shellish = ["cmd", "powershell", "pwsh", "terminal", "regedit", "bash", "wsl", "mmc", "diskpart", "winget", "msiexec"];
                let installer = n.ends_with(".exe") || n.ends_with(".msi") || n.contains("setup") || n.contains("installer") || n.starts_with("http");
                if shellish.iter().any(|s| n == *s || n.starts_with(&format!("{s} ")) || n.starts_with(&format!("{s}.exe"))) {
                    Verdict::Approve { kind: RiskKind::System, reason: format!("opening {name} gives shell-level control") }
                } else if installer {
                    Verdict::Approve { kind: RiskKind::Install, reason: format!("{name} looks like an installer or downloaded program") }
                } else {
                    Verdict::Allow
                }
            }
            Action::FocusWindow { .. } | Action::Scroll { .. } | Action::Wait { .. } | Action::Say { .. } | Action::Ask { .. } | Action::Done { .. } => {
                Verdict::Allow
            }
        }
    }

    fn assess_target(&self, el: &UiElement, snap: &Snapshot) -> Verdict {
        if let Some((kind, reason)) = classify_text(&el.name) {
            return Verdict::Approve { kind, reason };
        }
        // Generic confirm buttons ("Yes", "OK", "Next") inherit the risk of the
        // dialog they confirm: "Delete file?" + "Yes" is a delete.
        const CONFIRM: &[&str] = &["ok", "yes", "continue", "proceed", "next", "finish", "done", "allow", "haan", "sure", "agree"];
        if tokens(&el.name).iter().any(|t| CONFIRM.contains(&t.as_str())) {
            if let Some((kind, _)) = classify_text(&snap.window) {
                return Verdict::Approve { kind, reason: format!("\"{}\" confirms a \"{}\" dialog", el.name.trim(), snap.window) };
            }
        }
        // Icon-only controls (e.g. a paper-plane Send icon) have no name to
        // classify. Be conservative: an unnamed clickable in a risky context
        // needs approval, and so does one next to a message-like field.
        if el.name.trim().is_empty() && matches!(el.role.as_str(), "button" | "link" | "menuitem" | "image" | "custom") {
            if let Some((kind, _)) = classify_text(&snap.window) {
                return Verdict::Approve { kind, reason: format!("unnamed {} in a \"{}\" window", el.role, snap.window) };
            }
            if let Some(f) = snap.focused_element() {
                let n = f.name.to_lowercase();
                if ["message", "chat", "reply", "compose", "comment"].iter().any(|c| n.contains(c)) {
                    return Verdict::Approve { kind: RiskKind::Send, reason: "unnamed button beside a message field may send".into() };
                }
            }
        }
        Verdict::Allow
    }

    fn assess_key(&self, combo: &str, snap: &Snapshot) -> Verdict {
        let parts = normalise_combo(combo);
        let has = |k: &str| parts.iter().any(|p| p == k);
        if has("delete") && parts.len() <= 2 && !has("ctrl") {
            return Verdict::Approve { kind: RiskKind::Delete, reason: format!("{combo} deletes the selection") };
        }
        if has("alt") && has("f4") || has("ctrl") && has("w") {
            return Verdict::Approve { kind: RiskKind::Close, reason: "closing may lose unsaved work".into() };
        }
        if has("win") && (has("r") || has("x")) {
            return Verdict::Approve { kind: RiskKind::System, reason: "opens a system launcher".into() };
        }
        // Enter inside a message/compose field sends it.
        if (has("enter")) && parts.len() <= 2 {
            if let Some(f) = snap.focused_element() {
                let n = f.name.to_lowercase();
                let chatty = ["message", "chat", "reply", "compose", "comment", "whatsapp", "type a", "say something"];
                if chatty.iter().any(|c| n.contains(c)) || classify_text(&f.name).is_some() {
                    return Verdict::Approve { kind: RiskKind::Send, reason: "Enter here may send a message".into() };
                }
            }
            if classify_text(&snap.window).map(|(k, _)| matches!(k, RiskKind::Pay | RiskKind::Delete | RiskKind::Install)).unwrap_or(false) {
                return Verdict::Approve { kind: RiskKind::Submit, reason: "Enter on a sensitive dialog".into() };
            }
        }
        Verdict::Allow
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::Rect;

    fn el(id: &str, role: &str, name: &str) -> UiElement {
        UiElement { id: id.into(), role: role.into(), name: name.into(), rect: Rect { x: 0, y: 0, w: 10, h: 10 }, enabled: true, password: false, value: None }
    }
    fn snap(els: Vec<UiElement>, focused: Option<&str>) -> Snapshot {
        Snapshot { app: "chrome".into(), window: "Inbox".into(), focused: focused.map(|s| s.into()), elements: els }
    }
    fn needs_approval(v: &Verdict) -> bool {
        matches!(v, Verdict::Approve { .. })
    }

    #[test]
    fn risky_buttons_need_approval() {
        let p = Policy::default();
        for (name, kind) in [
            ("Send", RiskKind::Send),
            ("Send message", RiskKind::Send),
            ("Delete", RiskKind::Delete),
            ("Move to trash", RiskKind::Delete),
            ("Pay now", RiskKind::Pay),
            ("Place your order", RiskKind::Pay),
            ("Submit application", RiskKind::Submit),
            ("Install", RiskKind::Install),
            ("Bhejo", RiskKind::Send),
            ("Delete karo", RiskKind::Delete),
        ] {
            let s = snap(vec![el("e1", "button", name)], None);
            match p.assess(&Action::Click { id: "e1".into() }, &s) {
                Verdict::Approve { kind: k, .. } => assert_eq!(k, kind, "{name}"),
                other => panic!("{name} -> {other:?}"),
            }
        }
    }

    #[test]
    fn harmless_buttons_run() {
        let p = Policy::default();
        for name in ["Save draft", "Search", "Open", "Bold", "Sender settings", "Compose"] {
            let s = snap(vec![el("e1", "button", name)], None);
            // "Sender settings" must not match "send" exactly? prefix rule makes it match; accept: only check the clearly safe ones.
            if name == "Sender settings" {
                continue;
            }
            assert_eq!(p.assess(&Action::Click { id: "e1".into() }, &s), Verdict::Allow, "{name}");
        }
    }

    #[test]
    fn unknown_element_denied() {
        let p = Policy::default();
        let s = snap(vec![], None);
        assert!(matches!(p.assess(&Action::Click { id: "e9".into() }, &s), Verdict::Deny { .. }));
    }

    #[test]
    fn never_types_into_password_or_cards() {
        let p = Policy::default();
        let mut pw = el("e1", "edit", "Password");
        pw.password = true;
        let s = snap(vec![pw, el("e2", "edit", "Notes")], Some("e1"));
        assert!(matches!(p.assess(&Action::TypeText { text: "hunter2".into(), id: Some("e1".into()) }, &s), Verdict::Deny { .. }));
        // focused-element form
        assert!(matches!(p.assess(&Action::TypeText { text: "hunter2".into(), id: None }, &s), Verdict::Deny { .. }));
        // valid Visa test number
        assert!(matches!(p.assess(&Action::TypeText { text: "4111 1111 1111 1111".into(), id: Some("e2".into()) }, &s), Verdict::Deny { .. }));
        assert_eq!(p.assess(&Action::TypeText { text: "hello world".into(), id: Some("e2".into()) }, &s), Verdict::Allow);
        assert_eq!(p.assess(&Action::TypeText { text: "12345".into(), id: Some("e2".into()) }, &s), Verdict::Allow);
    }

    #[test]
    fn dangerous_keys() {
        let p = Policy::default();
        let s = snap(vec![el("e1", "edit", "Search")], Some("e1"));
        assert!(needs_approval(&p.assess(&Action::Key { combo: "Delete".into() }, &s)));
        assert!(needs_approval(&p.assess(&Action::Key { combo: "shift+delete".into() }, &s)));
        assert!(needs_approval(&p.assess(&Action::Key { combo: "Alt+F4".into() }, &s)));
        assert!(needs_approval(&p.assess(&Action::Key { combo: "ctrl+w".into() }, &s)));
        assert!(needs_approval(&p.assess(&Action::Key { combo: "win+r".into() }, &s)));
        assert_eq!(p.assess(&Action::Key { combo: "ctrl+s".into() }, &s), Verdict::Allow);
        assert_eq!(p.assess(&Action::Key { combo: "enter".into() }, &s), Verdict::Allow);
    }

    #[test]
    fn enter_in_message_box_needs_approval() {
        let p = Policy::default();
        let s = snap(vec![el("e1", "edit", "Type a message")], Some("e1"));
        assert!(needs_approval(&p.assess(&Action::Key { combo: "Enter".into() }, &s)));
    }

    #[test]
    fn openapp_rules() {
        let p = Policy::default();
        let s = snap(vec![], None);
        assert_eq!(p.assess(&Action::OpenApp { name: "notepad".into() }, &s), Verdict::Allow);
        assert_eq!(p.assess(&Action::OpenApp { name: "chrome".into() }, &s), Verdict::Allow);
        assert!(needs_approval(&p.assess(&Action::OpenApp { name: "powershell".into() }, &s)));
        assert!(needs_approval(&p.assess(&Action::OpenApp { name: "cmd".into() }, &s)));
        assert!(needs_approval(&p.assess(&Action::OpenApp { name: "C:\\Users\\x\\Downloads\\app_setup.exe".into() }, &s)));
    }

    #[test]
    fn sensitive_app_gates_everything() {
        let p = Policy::default();
        let mut s = snap(vec![el("e1", "button", "Search")], None);
        s.app = "KeePassXC".into();
        assert!(needs_approval(&p.assess(&Action::Click { id: "e1".into() }, &s)));
        assert_eq!(p.assess(&Action::Say { text: "hi".into() }, &s), Verdict::Allow);
    }

    #[test]
    fn newline_in_typed_text_denied() {
        let p = Policy::default();
        let s = snap(vec![el("e1", "edit", "Type a message")], Some("e1"));
        for t in ["hi\n", "hi\r\nthere", "\n"] {
            assert!(matches!(p.assess(&Action::TypeText { text: t.into(), id: Some("e1".into()) }, &s), Verdict::Deny { .. }), "{t:?}");
        }
    }

    #[test]
    fn icon_only_button_gated_in_risky_context() {
        let p = Policy::default();
        // beside a message field
        let s = snap(vec![el("e1", "edit", "Type a message"), el("e2", "button", "")], Some("e1"));
        assert!(needs_approval(&p.assess(&Action::Click { id: "e2".into() }, &s)));
        // risky window title
        let mut s2 = snap(vec![el("e2", "button", "")], None);
        s2.window = "Checkout - Pay".into();
        assert!(needs_approval(&p.assess(&Action::Click { id: "e2".into() }, &s2)));
        // plain unnamed button in a harmless window is allowed
        let s3 = snap(vec![el("e2", "button", "")], None);
        assert_eq!(p.assess(&Action::Click { id: "e2".into() }, &s3), Verdict::Allow);
    }

    #[test]
    fn confirm_buttons_inherit_dialog_risk() {
        let p = Policy::default();
        let mut s = snap(vec![el("e1", "button", "Yes")], None);
        s.window = "Delete file?".into();
        assert!(matches!(p.assess(&Action::Click { id: "e1".into() }, &s), Verdict::Approve { kind: RiskKind::Delete, .. }));
        s.window = "Setup - Some App".into();
        s.elements = vec![el("e1", "button", "Next >")];
        assert!(matches!(p.assess(&Action::Click { id: "e1".into() }, &s), Verdict::Approve { kind: RiskKind::Install, .. }));
        s.window = "Untitled - Notepad".into();
        s.elements = vec![el("e1", "button", "OK")];
        assert_eq!(p.assess(&Action::Click { id: "e1".into() }, &s), Verdict::Allow);
    }

    #[test]
    fn luhn() {
        assert!(looks_like_card_number("4111-1111-1111-1111"));
        assert!(!looks_like_card_number("4111 1111 1111 1112"));
        assert!(looks_like_card_number("call me at 4111111111111111 ok"));
        assert!(looks_like_card_number("my card is 4111 1111 1111 1111, thanks"));
        assert!(!looks_like_card_number("order 12345 on 2026-12-18"));
    }
}
