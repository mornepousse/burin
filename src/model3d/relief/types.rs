//! The small choices of the 3D model: a component's profile, how it combines, the kinds of tool.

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
