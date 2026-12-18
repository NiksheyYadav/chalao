//! A desktop that touches nothing. Used for `--dry-run` and for tests on
//! non-Windows machines: reads a fake screen from JSON and prints what the
//! agent WOULD do after the safety policy has said yes.

use chalao_core::{Action, Desktop, Rect, Snapshot};

pub struct Headless {
    pub snap: Snapshot,
}

impl Headless {
    pub fn load(path: Option<&str>) -> Result<Self, String> {
        let snap = match path {
            Some(p) => serde_json::from_str(&std::fs::read_to_string(p).map_err(|e| format!("{p}: {e}"))?).map_err(|e| format!("{p}: {e}"))?,
            None => Snapshot { app: "dry-run".into(), window: "no real screen".into(), focused: None, elements: vec![] },
        };
        Ok(Self { snap })
    }
}

impl Desktop for Headless {
    fn snapshot(&mut self) -> Result<Snapshot, String> {
        Ok(self.snap.clone())
    }
    fn execute(&mut self, action: &Action, _: &Snapshot) -> Result<(), String> {
        println!("[dry-run] would execute: {}", action.label());
        Ok(())
    }
    fn highlight(&mut self, rect: Option<Rect>, label: &str) {
        if let Some(r) = rect {
            println!("[dry-run] highlight {}x{} at {},{}: {label}", r.w, r.h, r.x, r.y);
        }
    }
}
