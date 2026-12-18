use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Cloneable kill switch. Set by: Esc-Esc, any real mouse/keyboard input while
/// the agent acts, the tray "Stop" button, or a phone "stop" message. The agent
/// checks it before every action and during waits.
#[derive(Clone, Default, Debug)]
pub struct StopFlag(Arc<AtomicBool>);

impl StopFlag {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn trigger(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
    pub fn is_set(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
    /// Clear before starting a new task.
    pub fn reset(&self) {
        self.0.store(false, Ordering::SeqCst);
    }
}
