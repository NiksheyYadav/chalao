use serde::{Deserialize, Serialize};

/// Where a command came from. The safety policy deliberately does NOT take
/// this as input: a phone command gets exactly the same verdict as a local one.
/// It is only carried along so the approval prompt and audit log can show it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    Local,
    Phone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScrollDir {
    Up,
    Down,
    Left,
    Right,
}

fn default_scroll() -> i32 {
    3
}

/// The only things the agent can ask the PC to do.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    Click { id: String },
    DoubleClick { id: String },
    /// Type into element `id`, or into the focused element when `id` is None.
    TypeText {
        text: String,
        #[serde(default)]
        id: Option<String>,
    },
    /// A key or chord such as "enter", "ctrl+s", "alt+tab", "volume_up".
    Key { combo: String },
    Scroll {
        dir: ScrollDir,
        #[serde(default = "default_scroll")]
        amount: i32,
    },
    OpenApp { name: String },
    FocusWindow { title: String },
    Wait { ms: u64 },
    /// Speak/show something to the user (answers, progress).
    Say { text: String },
    /// Need the user to answer before continuing.
    Ask { question: String },
    /// Task finished.
    Done { summary: String },
}

impl Action {
    /// Element id this action targets, if any.
    pub fn target_id(&self) -> Option<&str> {
        match self {
            Action::Click { id } | Action::DoubleClick { id } => Some(id),
            Action::TypeText { id: Some(id), .. } => Some(id),
            _ => None,
        }
    }

    /// Short human label used for the on-screen highlight and approvals.
    pub fn label(&self) -> String {
        match self {
            Action::Click { id } => format!("Click {id}"),
            Action::DoubleClick { id } => format!("Double-click {id}"),
            Action::TypeText { text, .. } => format!("Type ({} chars)", text.chars().count()),
            Action::Key { combo } => format!("Press {combo}"),
            Action::Scroll { dir, amount } => format!("Scroll {dir:?} {amount}"),
            Action::OpenApp { name } => format!("Open {name}"),
            Action::FocusWindow { title } => format!("Focus {title}"),
            Action::Wait { ms } => format!("Wait {ms}ms"),
            Action::Say { .. } => "Say".into(),
            Action::Ask { .. } => "Ask".into(),
            Action::Done { .. } => "Done".into(),
        }
    }
}
