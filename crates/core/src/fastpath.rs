//! Offline fast path: simple English/Hinglish commands -> actions, no model, no
//! network. Still goes through the safety policy like everything else.

use crate::action::{Action, ScrollDir};

fn strip(s: &str, suffixes: &[&str]) -> Option<String> {
    for suf in suffixes {
        if let Some(rest) = s.strip_suffix(suf) {
            let r = rest.trim();
            if !r.is_empty() {
                return Some(r.to_string());
            }
        }
    }
    None
}

pub fn parse(input: &str) -> Option<Vec<Action>> {
    let s = input.trim().trim_end_matches(['.', '!', '?']).to_lowercase();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");

    // volume / media (English + Hinglish)
    let has = |w: &[&str]| w.iter().any(|x| s.contains(x));
    if has(&["volume"]) || has(&["awaaz", "awaz", "awaj"]) {
        if has(&["badha", "badhao", "up", "increase", "zyada", "jyada", "louder"]) {
            return Some(vec![Action::Key { combo: "volume_up".into() }]);
        }
        if has(&["kam", "ghata", "ghatao", "down", "decrease", "lower", "quieter"]) {
            return Some(vec![Action::Key { combo: "volume_down".into() }]);
        }
        if has(&["mute", "band", "chup"]) {
            return Some(vec![Action::Key { combo: "volume_mute".into() }]);
        }
    }
    if has(&["screenshot"]) {
        return Some(vec![Action::Key { combo: "win+shift+s".into() }]);
    }
    if s == "scroll down" || s == "neeche scroll karo" || s == "neeche karo" {
        return Some(vec![Action::Scroll { dir: ScrollDir::Down, amount: 5 }]);
    }
    if s == "scroll up" || s == "upar scroll karo" || s == "upar karo" {
        return Some(vec![Action::Scroll { dir: ScrollDir::Up, amount: 5 }]);
    }
    if s == "save" || s == "save karo" || s == "save kar do" {
        return Some(vec![Action::Key { combo: "ctrl+s".into() }]);
    }
    // open app: "open notepad", "notepad kholo", "notepad khol do", "chrome open karo"
    if let Some(app) = s.strip_prefix("open ").or_else(|| s.strip_prefix("launch ")).or_else(|| s.strip_prefix("start ")) {
        if !app.is_empty() {
            return Some(vec![Action::OpenApp { name: app.to_string() }]);
        }
    }
    if let Some(app) = strip(&s, &[" kholo", " khol do", " khol de", " open karo", " open kar do", " chalao", " chalu karo", " start karo"]) {
        return Some(vec![Action::OpenApp { name: app }]);
    }
    // typing: "type hello", "likho hello"
    for p in ["type ", "likho "] {
        if let Some(t) = input.trim().to_lowercase().strip_prefix(p).map(|_| input.trim()[p.len()..].to_string()) {
            if !t.is_empty() {
                return Some(vec![Action::TypeText { text: t, id: None }]);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hinglish_open() {
        for (i, app) in [("notepad kholo", "notepad"), ("Chrome khol do", "chrome"), ("open Calculator", "calculator"), ("calculator chalao", "calculator")] {
            assert_eq!(parse(i), Some(vec![Action::OpenApp { name: app.into() }]), "{i}");
        }
    }

    #[test]
    fn hinglish_volume_and_misc() {
        assert_eq!(parse("volume badhao"), Some(vec![Action::Key { combo: "volume_up".into() }]));
        assert_eq!(parse("awaaz kam karo"), Some(vec![Action::Key { combo: "volume_down".into() }]));
        assert_eq!(parse("screenshot lo"), Some(vec![Action::Key { combo: "win+shift+s".into() }]));
        assert_eq!(parse("save karo"), Some(vec![Action::Key { combo: "ctrl+s".into() }]));
    }

    #[test]
    fn typing_keeps_original_case() {
        assert_eq!(parse("likho Hello Duniya"), Some(vec![Action::TypeText { text: "Hello Duniya".into(), id: None }]));
    }

    #[test]
    fn complex_goes_to_model() {
        assert_eq!(parse("email bhejo Rahul ko meeting ke baare mein"), None);
    }
}
