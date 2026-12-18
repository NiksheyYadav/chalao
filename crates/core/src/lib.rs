//! chalao-core: platform-neutral brain of Chalao.
//!
//! Everything that decides *whether* an action may run lives here, so the
//! safety rules are identical for every backend (Windows, test mocks, and later
//! the phone link). Backends only implement `Desktop`.

pub mod action;
pub mod safety;
pub mod screen;
pub mod stop;

pub use action::{Action, Origin, ScrollDir};
pub use safety::{Policy, RiskKind, Verdict};
pub use screen::{Rect, Snapshot, UiElement};
pub use stop::StopFlag;
