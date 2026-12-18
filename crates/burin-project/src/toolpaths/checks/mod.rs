//! Looking over toolpaths before they're cut: what could break a tool, mark the work or hit the
//! machine.

mod codes;
mod left_out;
mod one_toolpath;
mod pieces;
mod strays;

pub use codes::check_codes;
pub use left_out::{check_left_out, left_out_note};
pub use one_toolpath::check_toolpath;
pub use pieces::check_pieces;
pub use strays::strays;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// Likely to break a tool, ruin the work or hit something.
    Danger,
    /// Often meant, but worth a look.
    Check,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub level: Level,
    pub toolpath: String,
    pub text: String,
}
