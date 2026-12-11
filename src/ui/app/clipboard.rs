//! `Clipboard`: copy and paste.

use crate::project::Vector;

/// Copy and paste: the shapes copied, and what goes to the computer's own clipboard so that other
/// programs can paste them too.
#[derive(Default)]
pub(in crate::ui) struct Clipboard {
    /// The shapes last copied or cut.
    pub shapes: Vec<Vector>,
    /// Text for the computer's clipboard, put there at the end of the frame (`ui/mod.rs`): the copied
    /// shapes as an SVG drawing. Without text there, the window library drops Ctrl+V altogether.
    pub text_out: Option<String>,
    /// What Burin last put on the computer's clipboard, to tell its own copy from another program's.
    pub text_sent: Option<String>,
}
