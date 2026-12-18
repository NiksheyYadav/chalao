#![allow(non_upper_case_globals)]
//! Screen reading through Windows UI Automation: the foreground window's
//! interactive elements as a compact list (no screenshots, a few ms to
//! ~1 s depending on the app).

use chalao_core::{Rect, Snapshot, UiElement};
use std::time::{Duration, Instant};
use windows::core::Interface;
use windows::Win32::Foundation::{CloseHandle, HWND, MAX_PATH};
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Uia {
    auto: IUIAutomation,
    /// id -> live element handle from the most recent snapshot
    pub elements: Vec<(String, IUIAutomationElement)>,
}

const MAX_ELEMENTS: usize = 250;
const MAX_NODES: usize = 4000;
const MAX_DEPTH: usize = 40;
const BUDGET: Duration = Duration::from_millis(1500);

fn role_of(ct: UIA_CONTROLTYPE_ID) -> Option<&'static str> {
    Some(match ct {
        UIA_ButtonControlTypeId => "button",
        UIA_EditControlTypeId => "edit",
        UIA_HyperlinkControlTypeId => "link",
        UIA_MenuItemControlTypeId => "menuitem",
        UIA_CheckBoxControlTypeId => "checkbox",
        UIA_RadioButtonControlTypeId => "radio",
        UIA_ComboBoxControlTypeId => "combobox",
        UIA_ListItemControlTypeId => "listitem",
        UIA_TabItemControlTypeId => "tab",
        UIA_TreeItemControlTypeId => "treeitem",
        UIA_DocumentControlTypeId => "document",
        UIA_SliderControlTypeId => "slider",
        UIA_SplitButtonControlTypeId => "button",
        UIA_TextControlTypeId => "text",
        UIA_CustomControlTypeId => "custom",
        _ => return None,
    })
}

pub fn foreground_info() -> (HWND, String, String) {
    unsafe {
        let hwnd = GetForegroundWindow();
        let mut buf = [0u16; 512];
        let n = GetWindowTextW(hwnd, &mut buf) as usize;
        let title = String::from_utf16_lossy(&buf[..n]);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let mut app = String::new();
        if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut path = [0u16; MAX_PATH as usize];
            let mut len = path.len() as u32;
            if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(path.as_mut_ptr()), &mut len).is_ok() {
                let full = String::from_utf16_lossy(&path[..len as usize]);
                app = full.rsplit(['\\', '/']).next().unwrap_or("").trim_end_matches(".exe").to_string();
            }
            let _ = CloseHandle(h);
        }
        (hwnd, app, title)
    }
}

impl Uia {
    pub fn new() -> Result<Self, String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let auto: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).map_err(|e| format!("UI Automation unavailable: {e}"))?;
            Ok(Self { auto, elements: vec![] })
        }
    }

    pub fn snapshot(&mut self) -> Result<Snapshot, String> {
        let (hwnd, app, window) = foreground_info();
        self.elements.clear();
        let mut snap = Snapshot { app, window, focused: None, elements: vec![] };
        if hwnd.0.is_null() {
            return Ok(snap);
        }
        unsafe {
            let root = self.auto.ElementFromHandle(hwnd).map_err(|e| format!("cannot read window: {e}"))?;
            let focused = self.auto.GetFocusedElement().ok();
            let walker = self.auto.ControlViewWalker().map_err(|e| e.to_string())?;
            let start = Instant::now();
            let mut nodes = 0usize;
            // iterative DFS: (element, depth)
            let mut stack: Vec<(IUIAutomationElement, usize)> = vec![(root, 0)];
            while let Some((el, depth)) = stack.pop() {
                nodes += 1;
                if nodes > MAX_NODES || snap.elements.len() >= MAX_ELEMENTS || start.elapsed() > BUDGET {
                    break;
                }
                if depth > 0 {
                    if let Some(ue) = self.describe(&el, snap.elements.len() + 1) {
                        if let Some(f) = &focused {
                            if self.auto.CompareElements(&el, f).map(|b| b.as_bool()).unwrap_or(false) {
                                snap.focused = Some(ue.id.clone());
                            }
                        }
                        self.elements.push((ue.id.clone(), el.clone()));
                        snap.elements.push(ue);
                    }
                }
                if depth >= MAX_DEPTH {
                    continue;
                }
                // push children in reverse so they pop in document order
                let mut kids = vec![];
                let mut child = walker.GetFirstChildElement(&el).ok();
                while let Some(c) = child {
                    kids.push(c.clone());
                    if kids.len() > 400 {
                        break;
                    }
                    child = walker.GetNextSiblingElement(&c).ok();
                }
                for k in kids.into_iter().rev() {
                    stack.push((k, depth + 1));
                }
            }
        }
        Ok(snap)
    }

    unsafe fn describe(&self, el: &IUIAutomationElement, n: usize) -> Option<UiElement> {
        if el.CurrentIsOffscreen().map(|b| b.as_bool()).unwrap_or(true) {
            return None;
        }
        let role = role_of(el.CurrentControlType().ok()?)?;
        let r = el.CurrentBoundingRectangle().ok()?;
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if w <= 1 || h <= 1 {
            return None;
        }
        let name = el.CurrentName().map(|b| String::from_utf16_lossy(&b)).unwrap_or_default();
        let password = el.CurrentIsPassword().map(|b| b.as_bool()).unwrap_or(false);
        // Plain text nodes without a name add noise only.
        if role == "text" && name.trim().is_empty() {
            return None;
        }
        let mut value = None;
        if !password && (role == "edit" || role == "combobox" || role == "document") {
            if let Ok(vp) = el.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) {
                value = vp.CurrentValue().ok().map(|b| String::from_utf16_lossy(&b));
            }
        }
        Some(UiElement {
            id: format!("e{n}"),
            role: role.to_string(),
            name,
            rect: Rect { x: r.left, y: r.top, w, h },
            enabled: el.CurrentIsEnabled().map(|b| b.as_bool()).unwrap_or(true),
            password,
            value,
        })
    }

    pub fn handle(&self, id: &str) -> Option<&IUIAutomationElement> {
        self.elements.iter().find(|(i, _)| i == id).map(|(_, e)| e)
    }

    /// Prefer the app's own Invoke action (no mouse needed); None if unsupported.
    pub fn invoke(&self, id: &str) -> Option<Result<(), String>> {
        let el = self.handle(id)?;
        unsafe {
            let p = el.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).ok()?;
            Some(p.Invoke().map_err(|e| format!("invoke failed: {e}")))
        }
    }

    pub fn focus(&self, id: &str) -> Result<(), String> {
        let el = self.handle(id).ok_or_else(|| format!("element {id} not in the last snapshot"))?;
        unsafe { el.SetFocus().map_err(|e| format!("cannot focus {id}: {e}")) }
    }
}

#[allow(dead_code)]
fn _assert_interface<T: Interface>() {}
