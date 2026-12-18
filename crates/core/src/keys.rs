//! Parse "ctrl+shift+s", "alt+tab", "volume_up" into a backend-neutral combo.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mod {
    Ctrl,
    Alt,
    Shift,
    Win,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// a-z, 0-9 (always stored lowercase)
    Char(char),
    F(u8),
    Enter,
    Tab,
    Esc,
    Space,
    Backspace,
    Delete,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    VolumeUp,
    VolumeDown,
    VolumeMute,
    PlayPause,
    NextTrack,
    PrevTrack,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Combo {
    pub mods: Vec<Mod>,
    pub key: Key,
}

pub fn parse_combo(s: &str) -> Result<Combo, String> {
    let mut mods = vec![];
    let mut key: Option<Key> = None;
    for raw in s.split('+') {
        let p = raw.trim().to_lowercase();
        if p.is_empty() {
            return Err(format!("empty part in key combo \"{s}\""));
        }
        let m = match p.as_str() {
            "ctrl" | "control" => Some(Mod::Ctrl),
            "alt" => Some(Mod::Alt),
            "shift" => Some(Mod::Shift),
            "win" | "windows" | "super" | "meta" | "cmd" => Some(Mod::Win),
            _ => None,
        };
        if let Some(m) = m {
            if !mods.contains(&m) {
                mods.push(m);
            }
            continue;
        }
        let k = match p.as_str() {
            "enter" | "return" => Key::Enter,
            "tab" => Key::Tab,
            "esc" | "escape" => Key::Esc,
            "space" | "spacebar" => Key::Space,
            "backspace" => Key::Backspace,
            "delete" | "del" => Key::Delete,
            "up" => Key::Up,
            "down" => Key::Down,
            "left" => Key::Left,
            "right" => Key::Right,
            "home" => Key::Home,
            "end" => Key::End,
            "pageup" | "pgup" => Key::PageUp,
            "pagedown" | "pgdn" => Key::PageDown,
            "volume_up" => Key::VolumeUp,
            "volume_down" => Key::VolumeDown,
            "volume_mute" => Key::VolumeMute,
            "play_pause" => Key::PlayPause,
            "next_track" => Key::NextTrack,
            "prev_track" => Key::PrevTrack,
            f if f.len() >= 2 && f.starts_with('f') && f[1..].parse::<u8>().map(|n| (1..=12).contains(&n)).unwrap_or(false) => Key::F(f[1..].parse().unwrap()),
            c if c.chars().count() == 1 && c.chars().next().unwrap().is_ascii_alphanumeric() => Key::Char(c.chars().next().unwrap()),
            other => return Err(format!("unknown key \"{other}\"")),
        };
        if key.replace(k).is_some() {
            return Err(format!("more than one non-modifier key in \"{s}\""));
        }
    }
    key.map(|key| Combo { mods, key }).ok_or_else(|| format!("no key in combo \"{s}\" (modifiers only)"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_combos() {
        assert_eq!(parse_combo("ctrl+s").unwrap(), Combo { mods: vec![Mod::Ctrl], key: Key::Char('s') });
        assert_eq!(parse_combo("Alt+Tab").unwrap(), Combo { mods: vec![Mod::Alt], key: Key::Tab });
        assert_eq!(parse_combo("win+shift+s").unwrap().mods, vec![Mod::Win, Mod::Shift]);
        assert_eq!(parse_combo("volume_up").unwrap().key, Key::VolumeUp);
        assert_eq!(parse_combo("F5").unwrap().key, Key::F(5));
        assert_eq!(parse_combo("Enter").unwrap().key, Key::Enter);
    }

    #[test]
    fn rejects_bad_combos() {
        assert!(parse_combo("ctrl+").is_err());
        assert!(parse_combo("ctrl").is_err());
        assert!(parse_combo("a+b").is_err());
        assert!(parse_combo("f13").is_err());
        assert!(parse_combo("hyper+x").is_err());
    }
}
