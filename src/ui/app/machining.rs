//! `Machining`: everything about cutting.

use super::{Notices, OutputState, PostsState, RightMode, ToolListState, ToolpathListState};

/// Everything about cutting: the panel on the right, the tools, the machines and their file formats,
/// working toolpaths out away from the window, checking them, saving them. The toolpaths themselves are
/// in the project (`Work`).
pub(in crate::ui) struct Machining {
    /// What the right panel shows: the list, a toolpath's form, the preview...
    pub right: RightMode,
    /// The right panel is open.
    pub right_open: bool,
    /// The tool list's window, and choosing a tool in it.
    pub tool_list: ToolListState,
    /// The post processors: the formats machine files are written in.
    pub posts: PostsState,
    /// The CNC machines kept on this computer.
    pub machines: crate::ui::toolpaths::machines::MachinesState,
    /// How machine files are written.
    pub output: OutputState,
    /// The toolpath list: groups folded away, names being typed, a toolpath being dropped.
    pub tp_list: ToolpathListState,
    /// The windows that work on toolpaths already made: merging, copying, templates.
    pub tp_tools: crate::ui::toolpaths::templates::ToolpathToolsState,
    /// The look over the toolpaths before cutting.
    pub checks: crate::ui::toolpaths::checks::ChecksState,
    /// Writing the machine file from a toolpath's cut on, after a stop.
    pub resume: crate::ui::toolpaths::checks::ResumeState,
    /// The toolpaths being worked out, while the progress bar is up.
    pub recalc: Option<crate::ui::toolpaths::recalc::Running>,
    /// The toolpaths whose shapes or material have changed since they were calculated.
    pub stale: crate::ui::toolpaths::recalc::StaleState,
    /// Work toolpaths out away from the window. The tests want each result at once.
    pub background_recalc: bool,
    /// Working on one thread, as in a browser: long work waits until its progress is on screen.
    pub one_thread: bool,
    /// The one piece the save form is for, if not all of them.
    pub save_piece: Option<u64>,
    /// Whether calculating a toolpath shows it in the 3D view at once.
    pub auto_open_3d: bool,
    /// The no-go zones' window.
    pub no_go_open: bool,
    /// The cutting times' window is open.
    pub time_open: bool,
    /// The forms show their less used settings too.
    pub show_advanced: bool,
}

impl Default for Machining {
    fn default() -> Self {
        Machining {
            right: RightMode::List,
            right_open: false,
            tool_list: Default::default(),
            posts: Default::default(),
            machines: Default::default(),
            output: Default::default(),
            tp_list: Default::default(),
            tp_tools: Default::default(),
            checks: Default::default(),
            resume: Default::default(),
            recalc: None,
            stale: Default::default(),
            background_recalc: !cfg!(test),
            one_thread: crate::platform::WEB,
            save_piece: None,
            auto_open_3d: true,
            no_go_open: false,
            time_open: false,
            show_advanced: true,
        }
    }
}

impl Machining {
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
