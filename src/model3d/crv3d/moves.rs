//! The moves a toolpath was saved with.

use super::bytes::{f64_at, u32_at};
use crate::arcs::Step;
use crate::cam::toolpath::Move;

/// The kind of a stored move that is a join.
pub const JOIN_KIND: u32 = 18;

/// The marker of a curve cut while going down, on a ramp.
const RAMP_ARC_KIND: u32 = 20;

/// What a run of stored moves holds: small straight moves, the same with true arcs, the longest pause.
pub(super) struct Stored {
    pub(super) moves: Vec<([f64; 3], bool)>,
    pub(super) steps: Vec<Step>,
    pub(super) dwell: f64,
}

/// Follows the moves stored from `at` on, the first without its size in front of it.
/// Returns them and where they end.
pub(super) fn read_moves(d: &[u8], at: usize, total: usize) -> Option<(Stored, usize)> {
    let end = at.checked_add(total)?;
    let mut out = Stored { moves: Vec::new(), steps: Vec::new(), dwell: 0.0 };
    let f32_at = |q: usize| -> Option<f64> {
        let v = f32::from_le_bytes(d.get(q..q + 4)?.try_into().ok()?) as f64;
        v.is_finite().then_some(v)
    };
    let corner = |q: usize| -> Option<[f64; 3]> { Some([f32_at(q)?, f32_at(q + 4)?, f32_at(q + 8)?]) };
    // A curve is a marker (kind 4) holding its end, then a head, then its many small sides.
    let mut arc_end: Option<[f64; 3]> = None;
    let mut sides_left = 0u32;
    // What each kind means: 2 fast travel, 8 going up, 9 and 10 at home are fast; 3 cuts, 7 goes down.
    // Others mark something without moving, or are the leftovers after the end.
    let apply = |out: &mut Stored, kind: u32, q: usize, arc_end: &mut Option<[f64; 3]>, sides_left: &mut u32| -> Option<()> {
        if kind >= 100 {
            return Some(());
        }
        let (from, to) = (corner(q)?, corner(q + 12)?);
        // 20 marks the same on a ramp: a corner turned while going down (a helical arc), its end
        // lower than its start (seen in the person's ramp test job; 21 of 21 kind-20 records come
        // right before an arc's head).
        if kind == 4 || kind == RAMP_ARC_KIND {
            *arc_end = Some(to);
            return Some(());
        }
        let fast = matches!(kind, 2 | 8 | 9 | 10);
        // 18 is a join (move type 14): across at one depth from cut to cut.
        let join = kind == JOIN_KIND;
        let moved = (from[0] - to[0]).abs() + (from[1] - to[1]).abs() + (from[2] - to[2]).abs() > crate::geom::SAME;
        if !(fast || moved) {
            return Some(());
        }
        out.moves.push((to, fast));
        if *sides_left > 0 {
            *sides_left -= 1;
        } else {
            out.steps.push(Step::Straight(Move { p: to, rapid: fast, join }));
        }
        Some(())
    };
    let first = u32_at(d, at)?;
    if first != 9 {
        return None;
    }
    apply(&mut out, first, at + 4, &mut arc_end, &mut sides_left)?;
    let mut q = at + 28;
    while q < end {
        let size = u32_at(d, q)?;
        // A curve's marker with no head after it is a straight cut after all.
        if size != 0x58 {
            if let Some(to) = arc_end.take() {
                out.moves.push((to, false));
                out.steps.push(Step::Straight(Move { p: to, rapid: false, join: false }));
            }
        }
        match size {
            0x20 => {
                apply(&mut out, u32_at(d, q + 4)?, q + 8, &mut arc_end, &mut sides_left)?;
                q += 32;
            }
            0x58 => {
                let bulge = f64_at(d, q + 12)?;
                let centre = [f32_at(q + 20)?, f32_at(q + 24)?];
                let count = u32_at(d, q + 52)?;
                match arc_end.take() {
                    Some(end_at) if count > 0 && count < 1_000_000 => {
                        out.steps.push(Step::Arc { end: end_at, centre, counter_clockwise: bulge > 0.0 });
                        // This head holds the first side; the rest follow as usual.
                        sides_left = count;
                    }
                    _ => return None,
                }
                apply(&mut out, u32_at(d, q + 60)?, q + 64, &mut arc_end, &mut sides_left)?;
                q += 88;
            }
            0x28 => {
                // A pause, then the move after it.
                out.dwell = out.dwell.max(f64_at(d, q + 4)?);
                apply(&mut out, u32_at(d, q + 12)?, q + 16, &mut arc_end, &mut sides_left)?;
                q += 40;
            }
            _ => return None,
        }
    }
    (q == end + 28).then_some((out, q))
}
