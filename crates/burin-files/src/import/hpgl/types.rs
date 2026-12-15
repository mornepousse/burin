//! One command of a plotter file.

/// Two letters, in capitals, and the numbers after them.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Command {
    pub(super) name: [u8; 2],
    pub(super) numbers: Vec<f64>,
}
