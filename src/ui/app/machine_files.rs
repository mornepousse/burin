//! `MachineFiles`: how toolpaths are written as machine files.

use super::{Notices, OptimizedOrder, OutputState, PostsState};
use crate::ui::toolpaths::checks::ResumeState;
use crate::ui::toolpaths::machines::MachinesState;

/// How toolpaths are written as machine files: the machines kept on this computer, the formats they
/// read, what is chosen about the files, and the sheet that goes with them. Part of `Machining`.
#[derive(Default)]
pub(in crate::ui) struct MachineFiles {
    /// The post processors: the formats machine files are written in.
    pub posts: PostsState,
    /// The CNC machines kept on this computer.
    pub machines: MachinesState,
    /// How machine files are written.
    pub output: OutputState,
    /// Writing the machine file from a toolpath's cut on, after a stop.
    pub resume: ResumeState,
    /// The one piece the save form is for, if not all of them.
    pub save_piece: Option<u64>,
    /// The optimised groups' order last worked out, by what it was worked out from.
    pub optimized: std::cell::RefCell<Option<OptimizedOrder>>,
}

impl MachineFiles {
    /// Brings back the post processors of last time, and whether the one in use writes arcs.
    pub(in crate::ui) fn restore_posts(&mut self) {
        if self.posts.restore() {
            self.output.arcs = self.posts.prefers_arcs();
        }
    }

    /// Brings back the machines of last time. The machine in use writes with its own post processor,
    /// whatever was chosen last.
    pub(in crate::ui) fn restore_machines(&mut self) {
        if !self.machines.restore() {
            return;
        }
        if let Some(m) = self.machines.in_use() {
            let post = m.post.clone();
            if let Some(k) = (0..self.posts.count()).find(|k| self.posts.name(*k) == post) {
                self.posts.index = k;
            }
        }
    }

    /// Puts machine `i` in use: its post processor is chosen for the machine files.
    pub(in crate::ui) fn use_machine(&mut self, notices: &mut Notices, i: usize) {
        let Some(m) = self.machines.list.get(i) else { return };
        let post = m.post.clone();
        self.machines.chosen = Some(i);
        self.machines.picking = true;
        self.posts.never_chosen = false;
        if let Some(k) = (0..self.posts.count()).find(|k| self.posts.name(*k) == post) {
            self.posts.index = k;
            self.posts.remember();
            if self.posts.prefers_arcs() {
                self.output.arcs = true;
            }
            notices.status = tf!("Machine in use: {}.", self.machines.list[i].name);
        } else {
            // A post processor file that isn't loaded any more: say so rather than write with another.
            notices.status =
                tf!("Machine in use: {}. Its post processor {} isn't loaded: load it in Machine files.", self.machines.list[i].name, post);
        }
        self.machines.remember();
    }
}
