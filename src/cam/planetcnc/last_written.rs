//! What the machine already knows, so that only what changes is written.

use super::mm;

/// Keeps what the machine already knows, so that only what changes is written.
#[derive(Default)]
pub(super) struct LastWritten {
    pub(super) axis: [Option<String>; 3],
    pub(super) feed: Option<String>,
}

impl LastWritten {
    /// " X1.000" when that axis changes, nothing otherwise.
    pub(super) fn axis(&mut self, index: usize, value: f64) -> String {
        let text = mm(value);
        if self.axis[index].as_deref() == Some(text.as_str()) {
            return String::new();
        }
        let word = format!(" {}{text}", ['X', 'Y', 'Z'][index]);
        self.axis[index] = Some(text);
        word
    }

    pub(super) fn feed(&mut self, value: f64) -> String {
        let text = format!("{value:.1}");
        if self.feed.as_deref() == Some(text.as_str()) {
            return String::new();
        }
        let word = format!(" F{text}");
        self.feed = Some(text);
        word
    }
}
