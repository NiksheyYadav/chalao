use crate::hooks::Hooks;
use crate::input;
use crate::overlay::Overlay;
use crate::uia::{foreground_info, Uia};
use chalao_core::keys::parse_combo;
use chalao_core::{Action, Desktop, Rect, ScrollDir, Snapshot};
use std::time::Duration;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, TRUE};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct WinDesktop {
    uia: Uia,
    overlay: Option<Overlay>,
}

impl WinDesktop {
    pub fn new() -> Result<Self, String> {
        unsafe {
            // Physical pixels everywhere so UIA rects, the overlay and the mouse agree.
            let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
        let overlay = Overlay::start().map_err(|e| eprintln!("warning: {e} (no on-screen highlight)")).ok();
        Ok(Self { uia: Uia::new()?, overlay })
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

struct Find<'a> {
    needle: &'a str,
    found: Option<HWND>,
}

unsafe extern "system" fn enum_cb(hwnd: HWND, lp: LPARAM) -> windows::core::BOOL {
    let f = &mut *(lp.0 as *mut Find);
    if IsWindowVisible(hwnd).as_bool() {
        let mut buf = [0u16; 256];
        let n = GetWindowTextW(hwnd, &mut buf) as usize;
        if n > 0 && String::from_utf16_lossy(&buf[..n]).to_lowercase().contains(f.needle) {
            f.found = Some(hwnd);
            return windows::core::BOOL(0);
        }
    }
    TRUE
}

impl Desktop for WinDesktop {
    fn snapshot(&mut self) -> Result<Snapshot, String> {
        self.uia.snapshot()
    }

    fn highlight(&mut self, rect: Option<Rect>, _label: &str) {
        if let Some(o) = &self.overlay {
            o.show(rect);
        }
    }

    fn set_busy(&mut self, busy: bool) {
        Hooks::set_busy(busy);
    }

    fn execute(&mut self, action: &Action, snap: &Snapshot) -> Result<(), String> {
        match action {
            Action::Click { id } | Action::DoubleClick { id } => {
                let double = matches!(action, Action::DoubleClick { .. });
                let el = snap.find(id).ok_or_else(|| format!("element {id} not found"))?;
                if !el.enabled {
                    return Err(format!("{id} is disabled"));
                }
                if !double {
                    if let Some(r) = self.uia.invoke(id) {
                        return r;
                    }
                }
                let (x, y) = el.rect.center();
                input::click_at(x, y, double)
            }
            Action::TypeText { text, id } => {
                if let Some(id) = id {
                    self.uia.focus(id)?;
                    std::thread::sleep(Duration::from_millis(60));
                }
                input::type_text(text)
            }
            Action::Key { combo } => input::press_combo(&parse_combo(combo)?),
            Action::Scroll { dir, amount } => {
                let (hwnd, _, _) = foreground_info();
                let mut r = windows::Win32::Foundation::RECT::default();
                unsafe {
                    if GetWindowRect(hwnd, &mut r).is_ok() {
                        input::move_mouse((r.left + r.right) / 2, (r.top + r.bottom) / 2)?;
                    }
                }
                let n = (*amount).clamp(1, 20);
                match dir {
                    ScrollDir::Up => input::wheel(n, false),
                    ScrollDir::Down => input::wheel(-n, false),
                    ScrollDir::Right => input::wheel(n, true),
                    ScrollDir::Left => input::wheel(-n, true),
                }
            }
            Action::OpenApp { name } => {
                // ShellExecute with the "open" verb: no shell parsing, so no command injection.
                let (op, file) = (wide("open"), wide(name));
                let r = unsafe { ShellExecuteW(None, PCWSTR(op.as_ptr()), PCWSTR(file.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
                if r.0 as isize <= 32 {
                    return Err(format!("could not open \"{name}\""));
                }
                std::thread::sleep(Duration::from_millis(900));
                Ok(())
            }
            Action::FocusWindow { title } => {
                let needle = title.to_lowercase();
                let mut f = Find { needle: &needle, found: None };
                unsafe {
                    let _ = EnumWindows(Some(enum_cb), LPARAM(&mut f as *mut Find as isize));
                    match f.found {
                        Some(h) => {
                            if !SetForegroundWindow(h).as_bool() {
                                return Err("Windows refused to bring that window forward".into());
                            }
                            Ok(())
                        }
                        None => Err(format!("no window titled like \"{title}\"")),
                    }
                }
            }
            Action::Wait { .. } | Action::Say { .. } | Action::Ask { .. } | Action::Done { .. } => Ok(()),
        }
    }
}
