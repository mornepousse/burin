//! `Toolpath`: a toolpath of the project, with its moves.
//!
//! The moves are private, for one rule: moves that came from another program's file are kept as
//! they came, and shown as the toolpath's moves, until the toolpath is worked out here; then
//! both they and their exact arcs go.

use super::is_zero;

use crate::Job;
use burin_cam::arcs::Step;
use burin_cam::toolpath::{self, JobSize, Move, Op};

use serde::{Deserialize, Serialize};

use std::sync::Arc;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Toolpath {
    pub op: Op,
    pub visible: bool,
    pub color: [u8; 3],
    #[serde(skip)]
    moves: Arc<Vec<Move>>,
    /// Moves that came from another program's file: kept in the project, not worked out again,
    /// until the toolpath is calculated here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kept_moves: Option<Arc<Vec<Move>>>,
    /// The same moves with their exact arcs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kept_steps: Option<Arc<Vec<Step>>>,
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

impl Toolpath {
    /// A toolpath shown, in no group, with no moves yet.
    pub fn new(op: Op, color: [u8; 3], face: u8, sheet: u8) -> Toolpath {
        Toolpath { op, visible: true, color, moves: Arc::default(), kept_moves: None, kept_steps: None, face, sheet, group: None }
    }

    /// The same, with these moves worked out here.
    pub fn with_moves(mut self, moves: impl Into<Arc<Vec<Move>>>) -> Toolpath {
        self.set_calculated(moves);
        self
    }

    /// The same, with these moves kept as they came.
    pub fn with_kept_moves(mut self, moves: Arc<Vec<Move>>) -> Toolpath {
        self.keep_moves(moves, None);
        self
    }

    /// The moves the tool makes.
    pub fn moves(&self) -> &Arc<Vec<Move>> {
        &self.moves
    }

    /// The moves that came from another program's file, or were joined as made, if any.
    pub fn kept_moves(&self) -> Option<&Arc<Vec<Move>>> {
        self.kept_moves.as_ref()
    }

    /// The kept moves with their exact arcs, when the file gave them.
    pub fn kept_steps(&self) -> Option<&Arc<Vec<Step>>> {
        self.kept_steps.as_ref()
    }

    /// Moves worked out here: what was kept from another file goes.
    pub fn set_calculated(&mut self, moves: impl Into<Arc<Vec<Move>>>) {
        self.moves = moves.into();
        self.kept_moves = None;
        self.kept_steps = None;
    }

    /// Moves kept as they are, not worked out again: shown as the toolpath's moves.
    pub fn keep_moves(&mut self, moves: Arc<Vec<Move>>, steps: Option<Arc<Vec<Step>>>) {
        self.moves = moves.clone();
        self.kept_moves = Some(moves);
        self.kept_steps = steps;
    }

    /// Shows the kept moves again, when there are: true if there were.
    pub fn show_kept_moves(&mut self) -> bool {
        match &self.kept_moves {
            Some(kept) => {
                self.moves = kept.clone();
                true
            }
            None => false,
        }
    }

    /// Only the end of the moves, from a cut where the machine stopped: the exact arcs no longer
    /// match them.
    pub fn cut_short(&mut self, moves: Vec<Move>) {
        self.set_calculated(moves);
        self.kept_steps = None;
    }

    /// No moves until it is worked out again; kept moves stay kept.
    /// Whether every one of its shapes lies outside `job`, its sheet's material: it cuts nothing
    /// until the material grows or the shapes come onto it.
    pub fn off_material(&self, job: &Job) -> bool {
        toolpath::none_in_material(&self.op, &JobSize::new(job.width(), job.height(), job.thickness()))
    }

    pub fn clear_moves(&mut self) {
        self.moves = Arc::default();
    }

    /// Forgets the kept moves, so the next calculation works it out here.
    pub fn forget_kept_moves(&mut self) {
        self.kept_moves = None;
        self.kept_steps = None;
    }

    /// Every move and kept arc changed by these, as when the units change.
    pub(crate) fn change_moves(&mut self, of_move: impl Fn(&Move) -> Move, of_step: impl Fn(&Step) -> Step) {
        self.moves = Arc::new(self.moves.iter().map(&of_move).collect());
        if self.kept_moves.is_some() {
            self.kept_moves = Some(self.moves.clone());
        }
        if let Some(steps) = &self.kept_steps {
            self.kept_steps = Some(Arc::new(steps.iter().map(of_step).collect::<Vec<_>>()));
        }
    }
}
