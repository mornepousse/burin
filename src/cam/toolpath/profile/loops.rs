//! The loops a profile cuts: its shapes' outlines offset to the side asked for, and the open lines as they are.

use super::*;

/// What working out a profile's loops takes: its settings and side, each set of shapes worked
/// out on its own (whether its inside counts the other way round, and its outlines), the closed
/// shapes, whether their corners stay square and whether the loops keep the order of their shapes.
pub(super) struct Loops<'a> {
    op: &'a Op,
    side: Side,
    sets: Vec<(bool, Vec<Vec<P>>)>,
    closed: Vec<&'a Path>,
    sharp: bool,
    keep_click_order: bool,
}

impl<'a> Loops<'a> {
    pub(super) fn new(op: &'a Op, side: Side, margin: f64) -> Self {
        let sets = shape_sets(op, side, margin);
        // Square corners are worked out shape by shape, which only suits shapes not inside each other.
        let closed: Vec<&Path> = op.paths.iter().filter(|p| p.closed).collect();
        let separate = closed
            .iter()
            .enumerate()
            .all(|(i, p)| closed.iter().enumerate().all(|(j, q)| i == j || !inside_even_odd(std::slice::from_ref(*q), p.pts[0])));
        let sharp = op.sharp_corners && side == Side::Outside && separate;
        let keep_click_order = op.order == Order::AsDrawn || op.order_choices.is_some_and(|c| c.selection);
        Self { op, side, sets, closed, sharp, keep_click_order }
    }

    /// The loops a distance `off` from the shapes, on the side asked for, each with whether it is closed.
    pub(super) fn at(&self, off: f64) -> Vec<(Vec<P>, bool)> {
        let op = self.op;
        let mut out = Vec::new();
        match (self.side, self.square_corners(off)) {
            (Side::Outside, Some(square)) => {
                out.extend(square.into_iter().map(|l| (oriented(l, !op.climb), true)));
            }
            (Side::Outside, None) => self.offset_sets(off, true, &mut out),
            (Side::Inside, _) => self.offset_sets(off, false, &mut out),
            _ => {}
        }
        // Worked-out outlines come back in no special order, so put them in the order of their shapes.
        if self.keep_click_order {
            out.sort_by_key(|item: &(Vec<P>, bool)| self.source(&item.0));
        }
        self.add_followed_shapes(&mut out);
        out
    }

    /// The shape a loop was worked out from: the one its first point is nearest.
    pub(super) fn source(&self, l: &[P]) -> usize {
        let op = self.op;
        (0..op.paths.len())
            .min_by(|a, b| distance_to_path(l[0], &op.paths[*a]).total_cmp(&distance_to_path(l[0], &op.paths[*b])))
            .unwrap_or(0)
    }

    /// The closed shapes' offsets with square corners, when they are asked for and none would cut
    /// into the part.
    fn square_corners(&self, off: f64) -> Option<Vec<Vec<P>>> {
        // A square corner in a notch narrower than the tool, or by a close neighbour, would cut into the part.
        self.sharp
            .then(|| self.closed.iter().map(|p| sharp_offset(p, off)).collect::<Vec<_>>())
            .filter(|loops| loops.iter().all(|l| stays_clear(l, &self.op.paths, off)))
    }

    /// Adds each set's outlines offset by `off`, outwards or inwards, turned the way the cut goes.
    fn offset_sets(&self, off: f64, outwards: bool, out: &mut Vec<(Vec<P>, bool)>) {
        let ccw = if outwards { !self.op.climb } else { self.op.climb };
        for (flipped, loops) in &self.sets {
            let level = if *flipped == outwards { off } else { -off };
            let found = self.exact_offset(loops, level);
            out.extend(found.into_iter().map(|l| (oriented(l, ccw), true)));
        }
    }

    /// The offsets worked out exactly: straight
    /// stretches stay single lines, so a loop's start falls on the end of one, as a loop
    /// starts on a span's start. Grown or shrunk by `inset` (positive inward).
    fn exact_offset(&self, loops: &[Vec<P>], inset: f64) -> Vec<Vec<P>> {
        let engine = toolpath_tolerance(self.op) * OFFSET_TOLERANCE_SHARE;
        crate::geometry::geom::regions::shrunk(loops, inset, (8.0 * engine / inset.abs().max(1e-3)).sqrt().clamp(0.02, 0.5))
    }

    /// Adds the shapes that are followed as they are: open lines, and closed shapes cut on their line.
    fn add_followed_shapes(&self, out: &mut Vec<(Vec<P>, bool)>) {
        let op = self.op;
        // Open lines can only be followed.
        for p in &op.paths {
            if !p.closed {
                out.push((p.pts.clone(), false));
            } else if self.side == Side::On {
                // Around a closed shape, on its line turns the same way as outside it.
                out.push((oriented(p.pts.clone(), !op.climb), true));
            }
        }
    }
}

/// Each set of shapes on its own grid; a set inside another shape counts its inside the other way round.
fn shape_sets(op: &Op, side: Side, margin: f64) -> Vec<(bool, Vec<Vec<P>>)> {
    if side == Side::On {
        return Vec::new();
    }
    regions(&op.paths, 2.0 * margin, false)
        .into_iter()
        .filter_map(|set| {
            let shapes: Vec<Path> = set.iter().map(|i| op.paths[*i].clone()).collect();
            let others = op.paths.iter().enumerate().filter(|(i, p)| p.closed && !set.contains(i)).map(|(_, p)| p);
            let flipped = inside_even_odd(others, shapes[0].pts[0]);
            let loops: Vec<Vec<P>> = shapes.iter().map(|p| p.pts.clone()).collect();
            Field::build_to(&shapes, margin, 900, op.tool.dia / 64.0)?;
            Some((flipped, loops))
        })
        .collect()
}
