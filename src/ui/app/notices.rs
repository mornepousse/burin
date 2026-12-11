//! `Notices`: what Burin has to say to the person.

/// What Burin has to say to the person about what was just done. Any part of the program may write
/// here; the status bar and the message window show it.
pub(in crate::ui) struct Notices {
    /// The line at the foot of the window.
    pub status: String,
    /// A message in a window of its own, until it is closed.
    pub message: Option<String>,
}

impl Default for Notices {
    fn default() -> Self {
        Notices { status: crate::i18n::tr("Ready").into(), message: None }
    }
}
