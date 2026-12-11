//! `Toolpath`: a toolpath of the project, with its moves.

use super::is_zero;

use crate::cam::toolpath::{Move, Op};

use serde::{Deserialize, Serialize};

use std::sync::Arc;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(in crate::ui) struct Toolpath {
    pub op: Op,
    pub visible: bool,
    pub color: [u8; 3],
    #[serde(skip)]
    pub moves: Arc<Vec<Move>>,
    /// Moves that came from another program's file: kept in the project, not worked out again,
    /// until the toolpath is calculated here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept_moves: Option<Arc<Vec<Move>>>,
    /// The same moves with their exact arcs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept_steps: Option<Arc<Vec<crate::cam::arcs::Step>>>,
    /// The side of a two-sided job it cuts: 0 the top, 1 the bottom.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub face: u8,
    /// The sheet that was showing when it was calculated (0 in every toolpath of the user's files).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub sheet: u8,
    /// The group it's listed in, by name: a group's toolpaths stay together in the list and can be
    /// shown, hidden or folded away together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
}
