//! The cuts that free pieces, each ended where the material still holds its piece best.

use super::{start_may_move, xy};
use crate::Toolpath;
use burin_cam::toolpath::{cuts_free, cuts_of, ends_where_held, Cut, Held, Op};
use burin_geometry::geom::{NEAR, P};

/// Starts the cuts that free pieces where they are held best, now that their order is known.
pub(super) fn end_where_held(cuts: &mut [Cut], ops: &[&Op], held: &mut Held, thickness: f64, from: P) {
    let mut at = from;
    for cut in cuts {
        let op = ops[cut.toolpath];
        if ends_where_held(op, thickness) && start_may_move(op) {
            let place = held.best_place(&line_of(cut), op.tool.dia, at);
            if let Some(moved) = place.and_then(|p| cut.started_at_place(p)) {
                *cut = moved;
            }
        }
        if cuts_free(op, thickness) {
            held.add(line_of(cut), op.tool.dia);
        }
        at = xy(cut.moves[cut.moves.len() - 1].p);
    }
}

/// Keeps in mind what a toolpath that stays as it is cuts through.
pub(super) fn note_cuts(held: &mut Held, t: &Toolpath, thickness: f64) {
    if cuts_free(&t.op, thickness) {
        for cut in cuts_of(t.moves(), 0) {
            held.add(line_of(&cut), t.op.tool.dia);
        }
    }
}

/// The line a cut follows at its deepest, seen from above.
fn line_of(cut: &Cut) -> Vec<P> {
    let bottom = cut.moves.iter().map(|m| m.p[2]).fold(f64::MAX, f64::min);
    cut.moves.iter().filter(|m| m.p[2] < bottom + NEAR).map(|m| xy(m.p)).collect()
}
