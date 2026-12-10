//! How a code is drawn: its size and what is cut.

use serde::{Deserialize, Serialize};

/// A code's size, in the job's unit.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum CodeSize {
    /// The whole width, quiet zone and border included.
    Width(f64),
    /// The side of one small square, or the width of the thinnest bar.
    Module(f64),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CodeLook {
    pub size: CodeSize,
    /// How tall the bars of a bar code are.
    pub bar_height: f64,
    /// The empty room a reader needs is counted in the size.
    pub quiet_zone: bool,
    /// The light parts are cut, with a border round them: for dark material that shows light
    /// where it is cut.
    pub inverted: bool,
}
