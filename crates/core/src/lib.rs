//! chalao-core: platform-neutral brain of Chalao.
//!
//! Everything that decides *whether* an action may run lives here, so the
//! safety rules are identical for every backend (Windows, test mocks, and later
//! the phone link). Backends only implement `Desktop`.

pub mod action;
pub mod agent;
pub mod approval;
pub mod audio;
pub mod audit;
pub mod fastpath;
pub mod keys;
pub mod protocol;
pub mod secrets;
pub mod safety;
pub mod screen;
pub mod stop;

pub use action::{Action, Origin, ScrollDir};
pub use agent::{Agent, AgentConfig, Desktop, Model, Outcome, Report};
pub use approval::{ApprovalRequest, Approver, Decision};
pub use safety::{Policy, RiskKind, Verdict};
pub use screen::{Rect, Snapshot, UiElement};
pub use stop::StopFlag;
