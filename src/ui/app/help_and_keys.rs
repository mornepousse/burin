//! `HelpAndKeys`: keys, preferences and help.

use crate::ui::crash::CrashState;
use crate::ui::feedback::ReportState;
use crate::ui::keys::{Keys, PrefsState};
use crate::ui::palette::PaletteState;

/// What is about Burin itself rather than a project: keyboard shortcuts, preferences, the command
/// search, help, and the reports sent to its author.
pub(in crate::ui) struct HelpAndKeys {
    /// The keyboard shortcuts in use, and the window that changes them.
    pub keys: Keys,
    /// The preferences window, and changing a shortcut in it.
    pub prefs: PrefsState,
    /// The command search (Ctrl+K).
    pub palette: PaletteState,
    /// The window about supporting Burin is open.
    pub support_open: bool,
    /// The help window is open.
    pub open: bool,
    /// The page of the help showing.
    pub page: usize,
    /// The window about this version is open.
    pub about_open: bool,
    /// Telling the author something: the form, and where what it makes goes.
    pub report: ReportState,
    /// The reports of Burin stopping by itself, and the window that lists them.
    pub crashes: CrashState,
}

impl Default for HelpAndKeys {
    fn default() -> Self {
        HelpAndKeys {
            keys: crate::ui::keys::load(),
            prefs: Default::default(),
            palette: Default::default(),
            support_open: false,
            open: false,
            page: 0,
            about_open: false,
            report: Default::default(),
            crashes: Default::default(),
        }
    }
}
