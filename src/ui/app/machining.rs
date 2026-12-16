//! `Machining`: everything about cutting.

use super::{MachineFiles, RightMode, ToolListState, ToolpathListState};
use crate::platform::WEB;
use crate::ui::toolpaths::checks::ChecksState;
use crate::ui::toolpaths::recalc::{Running, StaleState};
use crate::ui::toolpaths::templates::ToolpathToolsState;

/// The setting that keeps whether calculating a toolpath opens the 3D view and its simulation:
/// "yes" when the person ticked it.
pub(in crate::ui) const OPEN_3D_AFTER_CALCULATING: &str = "open-3d-after-calculating.txt";

/// Everything about cutting: the panel on the right, the tools, working toolpaths out away from the
/// window, checking them. Writing them as machine files is `machine_files`. The toolpaths themselves are
/// in the project (`Work`).
pub(in crate::ui) struct Machining {
    /// What the right panel shows: the list, a toolpath's form, the preview...
    pub right: RightMode,
    /// The right panel is open.
    pub right_open: bool,
    /// The tool list's window, and choosing a tool in it.
    pub tool_list: ToolListState,
    /// How machine files are written: the machines, their formats, what goes in the file.
    pub machine_files: MachineFiles,
    /// The toolpath list: groups folded away, names being typed, a toolpath being dropped.
    pub tp_list: ToolpathListState,
    /// The windows that work on toolpaths already made: merging, copying, templates.
    pub tp_tools: ToolpathToolsState,
    /// The look over the toolpaths before cutting.
    pub checks: ChecksState,
    /// The toolpaths being worked out, while the progress bar is up.
    pub recalc: Option<Running>,
    /// The toolpaths whose shapes or material have changed since they were calculated.
    pub stale: StaleState,
    /// Work toolpaths out away from the window. The tests want each result at once.
    pub background_recalc: bool,
    /// Working on one thread, as in a browser: long work waits until its progress is on screen.
    pub one_thread: bool,
    /// Whether calculating a toolpath opens the 3D view and its simulation. Off unless the person
    /// ticks it in the Toolpaths menu; kept from one session to the next.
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
            machine_files: Default::default(),
            tp_list: Default::default(),
            tp_tools: Default::default(),
            checks: Default::default(),
            recalc: None,
            stale: Default::default(),
            background_recalc: true,
            one_thread: WEB,
            auto_open_3d: crate::ui::settings::read(OPEN_3D_AFTER_CALCULATING).is_some_and(|t| t.trim() == "yes"),
            no_go_open: false,
            time_open: false,
            show_advanced: true,
        }
    }
}
