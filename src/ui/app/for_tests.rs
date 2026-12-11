//! What tests call on `App` itself. A test reaches `App` through its harness, one part at a time, so
//! it can't hand one part to another: each of these does it, in one line, and nothing more. The
//! program calls the parts.

use super::*;

impl App {
    pub(in crate::ui) fn use_machine(&mut self, i: usize) {
        self.machining.use_machine(&mut self.work.notices, i);
    }
}
