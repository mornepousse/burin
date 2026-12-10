//! The sculpting tools, and the mode two of them work in.

use crate::i18n::tr;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum SculptTool {
    Smooth,
    Smudge,
    Deposit,
    Remove,
    Undo,
    Twiddle,
}

impl SculptTool {
    pub const ALL: [SculptTool; 6] =
        [SculptTool::Smooth, SculptTool::Smudge, SculptTool::Deposit, SculptTool::Remove, SculptTool::Undo, SculptTool::Twiddle];

    pub fn name(self) -> &'static str {
        match self {
            SculptTool::Smooth => tr("Smoothing"),
            SculptTool::Smudge => tr("Smudge"),
            SculptTool::Deposit => tr("Deposit"),
            SculptTool::Remove => tr("Remove"),
            SculptTool::Undo => tr("Undo Brush"),
            SculptTool::Twiddle => tr("Swirl"),
        }
    }
}

/// For smoothing and smudging: either way, only up, or only down.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(super) enum SculptMode {
    Normal,
    Raise,
    Lower,
}
