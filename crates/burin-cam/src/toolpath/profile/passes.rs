//! What cutting a profile's loops takes, and the run through them in order.

use super::*;

/// What cutting a profile's loops takes, once the loops are worked out: its settings, the side,
/// the chosen start, the height of the tabs' tops, how far the tool's middle stays off the line
/// and what the finishing pass leaves.
pub(super) struct Passes<'a> {
    pub(super) op: &'a Op,
    pub(super) side: Side,
    pub(super) start: StartAt,
    pub(super) tab_top: f64,
    pub(super) radius: f64,
    pub(super) extra: f64,
    /// What still holds the pieces, when the toolpath cuts them free.
    pub(super) held: Option<Held>,
}

impl Passes<'_> {
    /// The order is settled with each shape starting where it was drawn to, and only then is
    /// the start moved.
    pub(super) fn settle(&self, mut items: Vec<(Vec<P>, bool)>, from: [f64; 3]) -> Vec<(Vec<P>, bool)> {
        // Twice the offset, as a worked-out loop on a curve can sit a little further off than that.
        start_from_shapes(&mut items, &self.op.paths, 2.0 * (self.radius.abs() + self.extra.abs()) + 1e-3);
        match self.op.order_choices {
            Some(choices) => best_order(items, choices, from),
            None => sort_paths(items, self.op.order, from),
        }
    }

    /// Shape by shape: rough loops down to the depth before the last, then the finish at the last.
    pub(super) fn rough_then_finish(&mut self, e: &mut Emit, loops: &Loops, zs: &[f64]) {
        let op = self.op;
        let rough = self.settle(loops.at(self.radius + self.extra), e.last());
        let mut last = loops.at(self.radius);
        if op.last_reverse {
            for (pts, _) in &mut last {
                pts.reverse();
            }
        }
        // A ramp the whole way round only cuts flat at the last depth, so the rough loop goes there too.
        let spiral = op.ramp && op.ramp_kind == RampKind::Spiral;
        let upper = if spiral { zs } else { &zs[..zs.len() - 1] };
        let bottom = &zs[zs.len() - 1..];
        for shape in shapes_of(&rough, loops) {
            let own: Vec<_> = rough.iter().filter(|item| loops.source(&item.0) == shape).cloned().collect();
            let (finish, others): (Vec<_>, Vec<_>) = last.into_iter().partition(|item: &(Vec<P>, bool)| loops.source(&item.0) == shape);
            last = others;
            let linked = !upper.is_empty() && !op.ramp && !op.lead && own.len() == 1 && finish.len() == 1 && own[0].1 && finish[0].1;
            if !upper.is_empty() {
                self.run(e, own, upper, Stage::Rough { stay_down: linked });
            }
            self.run(e, finish, bottom, Stage::Finish { linked });
        }
        // A finish with no rough loop of its own: the offset can close up before reaching the shape.
        self.run(e, last, bottom, Stage::Finish { linked: false });
    }

    pub(super) fn run(&mut self, e: &mut Emit, items: Vec<(Vec<P>, bool)>, pass_zs: &[f64], stage: Stage) {
        let from = e.last();
        let finish = matches!(stage, Stage::Finish { .. });
        // A finish loop always starts at its point nearest the tool, whatever start was chosen.
        let mut ordered = if finish { items } else { self.settle(items, from) };
        if self.op.open_either_way && !finish {
            self.turn_open_lines(&mut ordered, from, pass_zs.len());
        }
        move_starts(&mut ordered, if finish { StartAt::Optimize } else { self.start }, from);
        if let Some(held) = &mut self.held {
            start_where_held(&mut ordered, held, self.op.tool.dia, from, !matches!(stage, Stage::Rough { .. }));
        }
        // Every closed loop of the pass, which a lead mustn't cross either (the whole group
        // goes to each loop's lead fitting).
        let group: Vec<Vec<P>> = ordered.iter().filter(|(_, c)| *c).map(|(p, _)| p.clone()).collect();
        for (pts, closed) in ordered {
            let trace = self.trace(pts, closed, &group);
            self.cut_trace(e, trace, pass_zs, stage);
        }
    }

    /// Open lines turned round where their far end is the nearer, in the order settled. After
    /// an even number of passes there and back, a line ends where it began.
    fn turn_open_lines(&self, ordered: &mut [(Vec<P>, bool)], from: [f64; 3], passes: usize) {
        let back_where_begun = self.op.zigzag_open && passes.is_multiple_of(2);
        let mut at = [from[0], from[1]];
        for (pts, closed) in ordered {
            let gap = |q: P| (q[0] - at[0]).hypot(q[1] - at[1]);
            if !*closed && gap(pts[pts.len() - 1]) < gap(pts[0]) - burin_geometry::geom::SAME {
                pts.reverse();
            }
            at = if *closed || back_where_begun { pts[0] } else { pts[pts.len() - 1] };
        }
    }
}

/// The shapes the rough loops were worked out from, each once, in the order of the loops.
fn shapes_of(rough: &[(Vec<P>, bool)], loops: &Loops) -> Vec<usize> {
    let mut shapes: Vec<usize> = Vec::new();
    for item in rough {
        let shape = loops.source(&item.0);
        if !shapes.contains(&shape) {
            shapes.push(shape);
        }
    }
    shapes
}
