//! chalao-win: Windows backend (UI Automation, SendInput, hooks, overlay,
//! Credential Manager, microphone). Only compiled on Windows; on other
//! platforms this crate is empty so the workspace still builds and tests.
#![cfg(windows)]

pub mod creds;
