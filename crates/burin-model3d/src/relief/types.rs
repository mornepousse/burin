//! The small choices of the 3D model: a component's profile, how it combines, the kinds of tool.

use burin_base::i18n::{tr, tr_in};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Profile {
    Round,
    Angular,
    Flat,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Combine {
    Add,
    Subtract,
    Merge,
    Low,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ToolKind {
    EndMill,
    BallNose,
    VBit,
    Drill,
    Engraving,
}

impl ToolKind {
    pub fn name(self) -> &'static str {
        match self {
            ToolKind::EndMill => tr("End Mill"),
            ToolKind::BallNose => tr("Ball Nose"),
            ToolKind::VBit => tr("V-Bit"),
            ToolKind::Drill => tr_in("tool", "Drill"),
            ToolKind::Engraving => tr("Engraving"),
        }
    }
}
