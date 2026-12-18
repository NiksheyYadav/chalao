//! Visible highlight of where the agent is about to act: a red frame window
//! that is always on top, click-through and never takes focus.

use chalao_core::Rect;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Mutex, OnceLock};
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

static HWND_RAW: AtomicIsize = AtomicIsize::new(0);
static TARGET: OnceLock<Mutex<Option<Rect>>> = OnceLock::new();
const THICK: i32 = 4;

fn target() -> &'static Mutex<Option<Rect>> {
    TARGET.get_or_init(|| Mutex::new(None))
}

pub struct Overlay;

impl Overlay {
    pub fn start() -> Result<Overlay, String> {
        let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
        std::thread::spawn(move || unsafe {
            let hinst = GetModuleHandleW(None).unwrap_or_default();
            let class = w!("ChalaoOverlay");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: hinst.into(),
                lpszClassName: class,
                hbrBackground: CreateSolidBrush(COLORREF(0x003C3CFF)), // BGR: red
                ..Default::default()
            };
            RegisterClassW(&wc);
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class,
                w!("Chalao"),
                WS_POPUP,
                0,
                0,
                10,
                10,
                None,
                None,
                Some(hinst.into()),
                None,
            );
            match hwnd {
                Ok(h) => {
                    let _ = SetLayeredWindowAttributes(h, COLORREF(0), 215, LWA_ALPHA);
                    HWND_RAW.store(h.0 as isize, Ordering::SeqCst);
                    let _ = tx.send(Ok(()));
                }
                Err(e) => {
                    let _ = tx.send(Err(format!("overlay window failed: {e}")));
                    return;
                }
            }
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });
        rx.recv().map_err(|_| "overlay thread died".to_string())??;
        Ok(Overlay)
    }

    /// Show a frame around `r` (screen pixels), or hide with None.
    pub fn show(&self, r: Option<Rect>) {
        *target().lock().unwrap() = r;
        let h = HWND_RAW.load(Ordering::SeqCst);
        if h != 0 {
            // Marshal to the overlay thread (window ops must happen there).
            unsafe {
                let _ = PostMessageW(Some(HWND(h as *mut _)), WM_APP, WPARAM(0), LPARAM(0));
            }
        }
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_APP {
        let t = *target().lock().unwrap();
        match t {
            Some(r) => {
                let (x, y, w, h) = (r.x - THICK, r.y - THICK, r.w + 2 * THICK, r.h + 2 * THICK);
                let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE);
                let outer = CreateRectRgn(0, 0, w, h);
                let inner = CreateRectRgn(THICK, THICK, w - THICK, h - THICK);
                CombineRgn(Some(outer), Some(outer), Some(inner), RGN_DIFF);
                let _ = DeleteObject(inner.into());
                SetWindowRgn(hwnd, Some(outer), true); // system owns `outer` now
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
            None => {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}
