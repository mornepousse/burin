//! `HelpAndKeys`: keys, preferences and help.

/// What is about Burin itself rather than a project: keyboard shortcuts, preferences, the command
/// search, help, and the reports sent to its author.
pub(in crate::ui) struct HelpAndKeys {
    /// The keyboard shortcuts in use, and the window that changes them.
    pub keys: crate::ui::keys::Keys,
    /// The preferences window, and changing a shortcut in it.
    pub prefs: crate::ui::keys::PrefsState,
    /// The command search (Ctrl+K).
    pub palette: crate::ui::palette::PaletteState,
    /// The window about supporting Burin is open.
    pub support_open: bool,
    /// The help window is open.
    pub open: bool,
    /// The page of the help showing.
    pub page: usize,
    /// The window about this version is open.
    pub about_open: bool,
    /// Telling the author something: the form, and where what it makes goes.
    pub report: crate::ui::feedback::ReportState,
    /// The reports of Burin stopping by itself, and the window that lists them.
    pub crashes: crate::ui::crash::CrashState,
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
