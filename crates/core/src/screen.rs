use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn center(&self) -> (i32, i32) {
        (self.x + self.w / 2, self.y + self.h / 2)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UiElement {
    pub id: String,
    /// Normalised role: button, edit, link, menuitem, checkbox, ...
    pub role: String,
    pub name: String,
    pub rect: Rect,
    pub enabled: bool,
    /// True for password fields. Typing into these is always refused.
    pub password: bool,
    pub value: Option<String>,
}

/// What the agent "sees": the foreground window as compact text.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub app: String,
    pub window: String,
    pub focused: Option<String>,
    pub elements: Vec<UiElement>,
}

impl Snapshot {
    pub fn find(&self, id: &str) -> Option<&UiElement> {
        self.elements.iter().find(|e| e.id == id)
    }

    pub fn focused_element(&self) -> Option<&UiElement> {
        self.focused.as_deref().and_then(|id| self.find(id))
    }

    /// Compact, token-cheap text for the model, e.g.
    /// `e12 button "Send" @640,512`. Password values are never included.
    pub fn render(&self, max_elements: usize) -> String {
        let mut out = format!("app: {}\nwindow: {}\n", self.app, self.window);
        for e in self.elements.iter().take(max_elements) {
            let (cx, cy) = e.rect.center();
            let mut line = format!("{} {} \"{}\" @{},{}", e.id, e.role, e.name.replace('"', "'"), cx, cy);
            if !e.enabled {
                line.push_str(" disabled");
            }
            if e.password {
                line.push_str(" password");
            } else if let Some(v) = &e.value {
                if !v.is_empty() {
                    let v: String = v.chars().take(60).collect();
                    line.push_str(&format!(" value=\"{}\"", v.replace('"', "'")));
                }
            }
            if self.focused.as_deref() == Some(e.id.as_str()) {
                line.push_str(" focused");
            }
            line.push('\n');
            out.push_str(&line);
        }
        if self.elements.len() > max_elements {
            out.push_str(&format!("... {} more elements\n", self.elements.len() - max_elements));
        }
        out
    }
}
