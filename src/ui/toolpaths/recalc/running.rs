//! The toolpaths being worked out away from the window.

use super::Finish;
use super::Message;
use super::Outcome;
use crate::platform::Instant;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::Arc;

pub(crate) struct Running {
    pub total: usize,
    pub results: Vec<Outcome>,
    pub current: String,
    pub messages: Receiver<Message>,
    pub stop: Arc<AtomicBool>,
    pub started: Instant,
    pub finish: Option<Finish>,
    /// In a browser, where there is one thread: the work left, one toolpath a call, run only
    /// once the bar has been shown, so the page never just freezes. None on a computer.
    pub step: Option<Box<dyn FnMut() -> bool>>,
    /// How many frames the bar has been drawn: a window shows on its second.
    pub shown: u8,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
