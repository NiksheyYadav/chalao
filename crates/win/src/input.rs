//! Synthetic input via SendInput. Every event carries `MAGIC` in dwExtraInfo
//! so our own stop-hooks can tell agent input from real user input.

use chalao_core::keys::{Combo, Key, Mod};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const MAGIC: usize = 0x4348_414C; // "CHAL"

fn send(inputs: &[INPUT]) -> Result<(), String> {
    let n = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
    if n as usize != inputs.len() {
        return Err("SendInput was blocked (is the target app running as administrator?)".into());
    }
    Ok(())
}

fn kbd(vk: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: MAGIC } },
    }
}

fn mouse(dx: i32, dy: i32, data: i32, flags: MOUSE_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dy, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: MAGIC } },
    }
}

/// Type text as Unicode keystrokes (works for Hindi/emoji; layout independent).
/// Newlines are rejected by the safety policy before this is reached; we also
/// refuse them here as defence in depth.
pub fn type_text(text: &str) -> Result<(), String> {
    if text.contains('\n') || text.contains('\r') {
        return Err("newline in typed text".into());
    }
    let mut inputs = Vec::new();
    for unit in text.encode_utf16() {
        inputs.push(kbd(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE));
        inputs.push(kbd(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
    }
    for chunk in inputs.chunks(64) {
        send(chunk)?;
        std::thread::sleep(std::time::Duration::from_millis(4));
    }
    Ok(())
}

fn vk_of(k: Key) -> VIRTUAL_KEY {
    match k {
        Key::Char(c) => VIRTUAL_KEY(c.to_ascii_uppercase() as u16), // 'A'..'Z', '0'..'9' map to themselves
        Key::F(n) => VIRTUAL_KEY(VK_F1.0 + (n as u16 - 1)),
        Key::Enter => VK_RETURN,
        Key::Tab => VK_TAB,
        Key::Esc => VK_ESCAPE,
        Key::Space => VK_SPACE,
        Key::Backspace => VK_BACK,
        Key::Delete => VK_DELETE,
        Key::Up => VK_UP,
        Key::Down => VK_DOWN,
        Key::Left => VK_LEFT,
        Key::Right => VK_RIGHT,
        Key::Home => VK_HOME,
        Key::End => VK_END,
        Key::PageUp => VK_PRIOR,
        Key::PageDown => VK_NEXT,
        Key::VolumeUp => VK_VOLUME_UP,
        Key::VolumeDown => VK_VOLUME_DOWN,
        Key::VolumeMute => VK_VOLUME_MUTE,
        Key::PlayPause => VK_MEDIA_PLAY_PAUSE,
        Key::NextTrack => VK_MEDIA_NEXT_TRACK,
        Key::PrevTrack => VK_MEDIA_PREV_TRACK,
    }
}

fn is_extended(k: Key) -> bool {
    matches!(k, Key::Up | Key::Down | Key::Left | Key::Right | Key::Home | Key::End | Key::PageUp | Key::PageDown | Key::Delete)
}

pub fn press_combo(c: &Combo) -> Result<(), String> {
    let mod_vk = |m: &Mod| match m {
        Mod::Ctrl => VK_CONTROL,
        Mod::Alt => VK_MENU,
        Mod::Shift => VK_SHIFT,
        Mod::Win => VK_LWIN,
    };
    let mut seq = Vec::new();
    for m in &c.mods {
        seq.push(kbd(mod_vk(m), 0, KEYBD_EVENT_FLAGS(0)));
    }
    let ext = if is_extended(c.key) { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) };
    seq.push(kbd(vk_of(c.key), 0, ext));
    seq.push(kbd(vk_of(c.key), 0, ext | KEYEVENTF_KEYUP));
    for m in c.mods.iter().rev() {
        seq.push(kbd(mod_vk(m), 0, KEYEVENTF_KEYUP));
    }
    send(&seq)
}

fn abs_coords(x: i32, y: i32) -> (i32, i32) {
    unsafe {
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(2);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(2);
        (((x - vx) as i64 * 65535 / (vw as i64 - 1)) as i32, ((y - vy) as i64 * 65535 / (vh as i64 - 1)) as i32)
    }
}

pub fn move_mouse(x: i32, y: i32) -> Result<(), String> {
    let (ax, ay) = abs_coords(x, y);
    send(&[mouse(ax, ay, 0, MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK)])
}

pub fn click_at(x: i32, y: i32, double: bool) -> Result<(), String> {
    move_mouse(x, y)?;
    std::thread::sleep(std::time::Duration::from_millis(30));
    let n = if double { 2 } else { 1 };
    for _ in 0..n {
        send(&[mouse(0, 0, 0, MOUSEEVENTF_LEFTDOWN), mouse(0, 0, 0, MOUSEEVENTF_LEFTUP)])?;
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    Ok(())
}

/// Positive `notches` = up. Horizontal when `horizontal`.
pub fn wheel(notches: i32, horizontal: bool) -> Result<(), String> {
    let flag = if horizontal { MOUSEEVENTF_HWHEEL } else { MOUSEEVENTF_WHEEL };
    send(&[mouse(0, 0, notches * 120, flag)])
}
