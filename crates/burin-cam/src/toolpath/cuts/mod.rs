//! A toolpath taken apart into its cuts, toolpaths merged cut by cut, and how long the moves take.

use super::*;
pub use estimate::{estimate_moving, estimate_seconds, estimate_with, RAPID_RATE_MM};
pub use merge::{join_cuts, merged_moves};
pub use starts::CutStart;

mod estimate;
mod merge;
mod starts;

/// What a move does, for drawing: each kind has its own colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveKind {
    Cut = 0,
    Rapid = 1,
    /// Cutting straight down.
    Plunge = 2,
    /// Fast, straight up.
    Retract = 3,
    /// At cutting speed from one cut to the next without lifting.
    Join = 4,
}

/// One stretch of cutting: where the tool arrives by fast move, then everything until it next moves fast.
#[derive(Clone, Debug)]
pub struct Cut {
    pub toolpath: usize,
    pub number: usize,
    pub moves: Vec<Move>,
}

pub fn move_kind(from: [f64; 3], m: &Move) -> MoveKind {
    let still = (m.p[0] - from[0]).hypot(m.p[1] - from[1]) < burin_geometry::geom::SAME;
    if m.join && !m.rapid {
        return MoveKind::Join;
    }
    match (m.rapid, still) {
        (true, true) if m.p[2] > from[2] => MoveKind::Retract,
        (true, _) => MoveKind::Rapid,
        (false, true) if m.p[2] < from[2] => MoveKind::Plunge,
        (false, _) => MoveKind::Cut,
    }
}

/// The stretches of cutting in a toolpath, in order.
pub fn cuts_of(moves: &[Move], toolpath: usize) -> Vec<Cut> {
    let mut cuts: Vec<Cut> = Vec::new();
    let mut open = false;
    let mut last: Option<[f64; 3]> = None;
    for m in working_moves(moves) {
        if m.rapid {
            open = false;
        } else {
            if !open {
                let number = cuts.len();
                cuts.push(Cut { toolpath, number, moves: vec![Move { p: last.unwrap_or(m.p), rapid: true, join: false }] });
                open = true;
            }
            if let Some(cut) = cuts.last_mut() {
                cut.moves.push(*m);
            }
        }
        last = Some(m.p);
    }
    cuts
}

/// A toolpath's moves from one of its cuts on (counted from 0), reached the way any cut is.
pub fn moves_from_cut(moves: &[Move], first: usize, machine: Machine, metric: bool) -> Vec<Move> {
    let same_spot = if metric { SAME_SPOT_MM } else { SAME_SPOT_MM / 25.4 };
    let cuts = cuts_of(moves, 0);
    join_cuts(cuts.iter().skip(first), machine, same_spot)
}
