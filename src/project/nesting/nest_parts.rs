//! `NestParts`: what nesting would lay out, to show before it's done.

use crate::geometry::geom::{self, Path, P};
use crate::project::shapes::Shapes;

/// What nesting would lay out.
#[derive(Default)]
pub struct NestParts {
    pub parts: usize,
    pub left_out: usize,
    pub outlines: Vec<Path>,
    pub holes: Vec<Path>,
    /// The outline to nest in, when one was chosen.
    pub sheet: Option<Vec<Path>>,
}

impl NestParts {
    /// Finds the parts among these shapes, in the order they were chosen: each one's outlines and
    /// its holes, and how many hold nothing closed. With `into_boundary` the last is the outline to
    /// nest in. `alone` leaves pieces aside.
    pub fn among(shapes: &Shapes, chosen: &[u64], into_boundary: bool, alone: bool) -> NestParts {
        let mut out = NestParts::default();
        let mut items = shapes.in_order(chosen);
        if into_boundary {
            out.sheet = items.pop().map(|v| v.paths);
        }
        for b in shapes.blocks(&items, None, alone) {
            let of_part = shapes.iter().filter(|v| b.ids.contains(&v.id));
            let closed: Vec<&Path> = of_part.flat_map(|v| v.paths.iter()).filter(|p| p.closed && p.pts.len() > 2).collect();
            if closed.is_empty() {
                out.left_out += 1;
                continue;
            }
            out.parts += 1;
            let boxes: Vec<Option<(P, P)>> = closed.iter().map(|p| geom::bbox(std::slice::from_ref(*p))).collect();
            for (k, p) in closed.iter().enumerate() {
                // Inside an odd number of the others, it's a hole.
                let at = p.pts[0];
                let around = closed.iter().enumerate().filter(|(o, q)| {
                    let near = |(lo, hi): (P, P)| at[0] >= lo[0] && at[0] <= hi[0] && at[1] >= lo[1] && at[1] <= hi[1];
                    *o != k && boxes[*o].is_some_and(near) && geom::inside_even_odd(std::iter::once(**q), at)
                });
                if around.count() % 2 == 1 {
                    out.holes.push((*p).clone());
                } else {
                    out.outlines.push((*p).clone());
                }
            }
        }
        out
    }
}
