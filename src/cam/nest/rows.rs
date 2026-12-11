//! Nesting parts in rows by the box around each, and turning a part for a shallower row.

use super::placer::Placer;
use super::{BoxPart, InRows, RowCopy, Settings, Sheet, MOST_FILL, NO_TURN};
use crate::geometry::geom::{self, P};

/// Lays the parts out in rows from the chosen corner, in the order given, around what's on the
/// sheet already. Those with no room go on new sheets. Then the room left is filled with copies
/// of the parts that ask for it, `MOST_FILL` at most.
pub fn in_rows(parts: &[BoxPart], sheet: &Sheet, set: &Settings) -> InRows {
    let mut placer = Placer::new(sheet, set);
    let mut laid = Vec::new();
    let mut filler: Vec<(usize, P)> = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        let size = [part.hi[0] - part.lo[0], part.hi[1] - part.lo[1]];
        let put = placer.lay(size);
        if part.fills && put.fits {
            filler.push((i, size));
        }
        laid.push(put);
    }
    let mut copies = Vec::new();
    for (part, size) in filler {
        for (on, board) in placer.boards.iter_mut().enumerate() {
            while copies.len() < MOST_FILL {
                let Some(to) = placer.corner.take(board, size, placer.clear) else { break };
                copies.push(RowCopy { part, to, sheet: on });
            }
        }
    }
    InRows { laid, copies, over: placer.over() }
}

/// The turn, in steps of the settings' angle, that makes a part's row shallowest while it still
/// fits across the sheet (the smallest box when no turn fits): in degrees about `c`, for a part
/// with the points `pts`. None when the part is best left as it lies.
pub fn row_turn(pts: &[P], c: P, sheet: &Sheet, set: &Settings) -> Option<f64> {
    let (w, h) = (sheet.w - 2.0 * set.border, sheet.h - 2.0 * set.border);
    let (primary, secondary) = if set.along_x { (w, h) } else { (h, w) };
    // A step at or below 0 is a full turn (360), which is no turning.
    let step = if set.turn_step > 0.0 { set.turn_step } else { NO_TURN };
    // Turns half a turn apart give the same box, so the first half turn is enough.
    let turns: Vec<f64> = (0..).map(|k| k as f64 * step).take_while(|a| *a < (NO_TURN / 2.0).max(step) - geom::SAME).collect();
    let size = |a: f64| {
        let (s, k) = a.to_radians().sin_cos();
        let (mut l, mut g) = ([f64::MAX; 2], [f64::MIN; 2]);
        for p in pts {
            let (x, y) = (p[0] - c[0], p[1] - c[1]);
            let q = [x * k - y * s, x * s + y * k];
            l = [l[0].min(q[0]), l[1].min(q[1])];
            g = [g[0].max(q[0]), g[1].max(q[1])];
        }
        let (bw, bh) = (g[0] - l[0], g[1] - l[1]);
        if set.along_x {
            (bw, bh)
        } else {
            (bh, bw)
        }
    };
    let fits = |a: &f64| {
        let (run, depth) = size(*a);
        run <= primary + geom::SAME && depth <= secondary + geom::SAME
    };
    let best = turns.iter().copied().filter(fits).min_by(|a, b| size(*a).1.total_cmp(&size(*b).1).then(a.total_cmp(b))).or_else(|| {
        turns.iter().copied().min_by(|a, b| {
            let (ra, da) = size(*a);
            let (rb, db) = size(*b);
            (ra * da).total_cmp(&(rb * db))
        })
    });
    best.filter(|a| a.abs() > geom::SAME)
}
