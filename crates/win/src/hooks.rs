//! Global low-level hooks (own thread + message loop):
//!  * Esc, Esc (within 700 ms) -> stop, always.
//!  * any REAL keyboard/mouse input while the agent is "busy" -> stop.
//!    Our own synthetic input is tagged with `input::MAGIC` and ignored.
//!  * Ctrl+Alt+Space -> push-to-talk / start-task event.
//! The hook callbacks do almost nothing (atomics only) to stay under the
//! system's hook timeout.

use crate::input::MAGIC;
use chalao_core::StopFlag;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

struct State {
    stop: StopFlag,
    busy: AtomicBool,
    last_esc_ms: AtomicU64,
    last_x: AtomicI32,
    last_y: AtomicI32,
    hotkey_tx: Mutex<Sender<()>>,
}

static STATE: OnceLock<State> = OnceLock::new();

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

pub struct Hooks;

impl Hooks {
    /// Install hooks. Returns the "hotkey pressed" receiver. Call once.
    pub fn install(stop: StopFlag) -> Result<Receiver<()>, String> {
        let (tx, rx) = channel();
        STATE
            .set(State { stop, busy: AtomicBool::new(false), last_esc_ms: AtomicU64::new(0), last_x: AtomicI32::new(i32::MIN), last_y: AtomicI32::new(i32::MIN), hotkey_tx: Mutex::new(tx) })
            .map_err(|_| "hooks already installed".to_string())?;
        let (ready_tx, ready_rx) = channel::<Result<(), String>>();
        std::thread::spawn(move || unsafe {
            let kb = SetWindowsHookExW(WH_KEYBOARD_LL, Some(kbd_proc), Some(HINSTANCE::default()), 0);
            let ms = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), Some(HINSTANCE::default()), 0);
            if kb.is_err() || ms.is_err() {
                let _ = ready_tx.send(Err("could not install input hooks".into()));
                return;
            }
            // Hotkey failure is not fatal (another app may own Ctrl+Alt+Space).
            let hk = RegisterHotKey(None, 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_SPACE.0 as u32);
            let _ = ready_tx.send(if hk.is_ok() { Ok(()) } else { Err("hotkey Ctrl+Alt+Space is taken; hooks still active".into()) });
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                if msg.message == WM_HOTKEY {
                    if let Some(s) = STATE.get() {
                        let _ = s.hotkey_tx.lock().map(|t| t.send(()));
                    }
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });
        // A taken hotkey is reported as an Err string but the hooks work; callers print it.
        match ready_rx.recv() {
            Ok(Ok(())) => Ok(rx),
            Ok(Err(e)) if e.starts_with("hotkey") => {
                eprintln!("warning: {e}");
                Ok(rx)
            }
            Ok(Err(e)) => Err(e),
            Err(_) => Err("hook thread died".into()),
        }
    }

    pub fn set_busy(busy: bool) {
        if let Some(s) = STATE.get() {
            if busy {
                // forget stale mouse position so the first real move is not a "jump"
                s.last_x.store(i32::MIN, Ordering::Relaxed);
            }
            s.busy.store(busy, Ordering::SeqCst);
        }
    }
}

unsafe extern "system" fn kbd_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        if let Some(s) = STATE.get() {
            let k = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
            let down = wparam.0 as u32 == WM_KEYDOWN || wparam.0 as u32 == WM_SYSKEYDOWN;
            if k.dwExtraInfo != MAGIC && down {
                if k.vkCode == VK_ESCAPE.0 as u32 {
                    let now = now_ms();
                    let prev = s.last_esc_ms.swap(now, Ordering::SeqCst);
                    if now.saturating_sub(prev) < 700 {
                        s.stop.trigger();
                    }
                }
                if s.busy.load(Ordering::SeqCst) {
                    s.stop.trigger();
                }
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        if let Some(s) = STATE.get() {
            let m = &*(lparam.0 as *const MSLLHOOKSTRUCT);
            if m.dwExtraInfo != MAGIC && s.busy.load(Ordering::SeqCst) {
                if wparam.0 as u32 == WM_MOUSEMOVE {
                    let (lx, ly) = (s.last_x.load(Ordering::Relaxed), s.last_y.load(Ordering::Relaxed));
                    if lx != i32::MIN && ((m.pt.x - lx).abs() > 8 || (m.pt.y - ly).abs() > 8) {
                        s.stop.trigger();
                    }
                    s.last_x.store(m.pt.x, Ordering::Relaxed);
                    s.last_y.store(m.pt.y, Ordering::Relaxed);
                } else {
                    s.stop.trigger(); // click, wheel...
                }
            } else if m.dwExtraInfo == MAGIC {
                // our own move: remember where it landed so it is not mistaken for a jump
                s.last_x.store(m.pt.x, Ordering::Relaxed);
                s.last_y.store(m.pt.y, Ordering::Relaxed);
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}
