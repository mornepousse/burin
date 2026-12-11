//! Slowing down for sharp corners: which moves go slower, and by how much.

use super::*;

/// The share of the cutting rate near a tight corner, at first.
pub const CORNER_RATE_SHARE: f64 = 0.5;

/// The corner tolerance offered for LinuxCNC's `G64 P`, in millimetres (`G64 P0.03`).
pub const BLEND_TOLERANCE_MM: f64 = 0.03;

/// How far before and after the corner the rate stays down, in tool diameters.
pub const CORNER_REACH: f64 = 1.0;

/// The end points of the moves that cut slowly, and their share of the cutting rate.
#[derive(Clone, Debug, Default)]
pub struct SlowMoves {
    share: f64,
    pub(in crate::cam::toolpath) ends: std::collections::HashSet<[u64; 3]>,
}

impl SlowMoves {
    pub(super) fn key(p: [f64; 3]) -> [u64; 3] {
        [p[0].to_bits(), p[1].to_bits(), p[2].to_bits()]
    }

    /// The cutting rate's share for a move ending here.
    pub(in crate::cam::toolpath) fn share_at(slow: Option<&SlowMoves>, p: [f64; 3]) -> f64 {
        slow.filter(|s| s.ends.contains(&Self::key(p))).map_or(1.0, |s| s.share)
    }
}

/// Splits the cutting moves near each tight corner so they can go slower. A corner is tight where
/// the way in over one tool radius and the way out over one tool radius differ by more than
/// `CORNER_TURN_DEGREES`, which also catches small curves drawn as many short moves. Only level
/// cuts count; ramps and plunges keep their own rate.
pub fn slow_corners(moves: &[Move], dia: f64, share: f64, reach: f64) -> (Vec<Move>, SlowMoves) {
    let mut out: Vec<Move> = Vec::with_capacity(moves.len());
    let mut slow = SlowMoves { share, ends: Default::default() };
    let mut i = 0;
    while i < moves.len() {
        // A run of level cuts from moves[i - 1] (its start point) through moves[j - 1].
        if i == 0 || !level_cut(moves[i - 1].p, &moves[i]) {
            out.push(moves[i]);
            i += 1;
            continue;
        }
        let mut j = i;
        while j < moves.len() && level_cut(moves[j - 1].p, &moves[j]) {
            j += 1;
        }
        let run = LevelRun::new(&moves[i - 1..j]);
        let spans = run.tight_spans(dia, reach);
        if spans.is_empty() {
            out.extend_from_slice(&moves[i..j]);
        } else {
            run.split_at(&spans, &mut out, &mut slow);
        }
        i = j;
    }
    (out, slow)
}

/// Whether the move to `b` from `a` is a level cut: not a ramp, a plunge or a fast move.
fn level_cut(a: [f64; 3], b: &Move) -> bool {
    !b.rapid
        && (b.p[0] - a[0]).hypot(b.p[1] - a[1]) >= (b.p[2] - a[2]).abs() * 4.0
        && (b.p[0] - a[0]).hypot(b.p[1] - a[1]) > crate::geometry::geom::SAME
}
