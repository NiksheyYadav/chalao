//! chalao-win: Windows backend (UI Automation, SendInput, hooks, overlay,
//! Credential Manager, microphone). Only compiled on Windows; on other
//! platforms this crate is empty so the workspace still builds and tests.
#![cfg(windows)]

pub mod approve;
pub mod console;
pub mod creds;
pub mod desktop;
pub mod hooks;
pub mod input;
pub mod mic;
pub mod overlay;
pub mod uia;

pub use approve::MsgBoxApprover;
pub use creds::CredStore;
pub use desktop::WinDesktop;
pub use hooks::Hooks;
