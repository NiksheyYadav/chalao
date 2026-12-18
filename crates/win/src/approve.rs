//! Approval dialog: topmost Yes/No box, default button = No (so a stray Enter
//! denies). Closes itself and denies on timeout or when the stop flag fires.

use chalao_core::{ApprovalRequest, Approver, Decision, StopFlag};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct MsgBoxApprover {
    pub stop: StopFlag,
    pub timeout: Duration,
}

const TITLE: &str = "Chalao needs your approval";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

impl Approver for MsgBoxApprover {
    fn ask(&self, req: &ApprovalRequest) -> Decision {
        let text = format!(
            "Chalao wants to do this:\n\n    {}\n\nWhy it asks: {}\nRequested from: {:?}\n\nAllow? (Enter = No)\nPress Esc twice to stop everything.",
            req.label, req.reason, req.origin
        );
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let (t, c) = (wide(&text), wide(TITLE));
            let r = unsafe { MessageBoxW(None, PCWSTR(t.as_ptr()), PCWSTR(c.as_ptr()), MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING | MB_TOPMOST | MB_SETFOREGROUND) };
            let _ = tx.send(r == IDYES);
        });
        let start = Instant::now();
        loop {
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(yes) => return if yes { Decision::Allow } else { Decision::Deny },
                Err(_) => {
                    if self.stop.is_set() || start.elapsed() > self.timeout {
                        unsafe {
                            let c = wide(TITLE);
                            if let Ok(h) = FindWindowW(PCWSTR::null(), PCWSTR(c.as_ptr())) {
                                let _ = PostMessageW(Some(h), WM_CLOSE, Default::default(), Default::default());
                            }
                        }
                        return Decision::Deny;
                    }
                }
            }
        }
    }
}
