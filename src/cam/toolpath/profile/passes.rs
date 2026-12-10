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

    pub(super) fn run(&self, e: &mut Emit, items: Vec<(Vec<P>, bool)>, pass_zs: &[f64], stage: Stage) {
        let from = e.last();
        let finish = matches!(stage, Stage::Finish { .. });
        // A finish loop always starts at its point nearest the tool, whatever start was chosen.
        let mut ordered = if finish { items } else { self.settle(items, from) };
        if self.op.open_either_way && !finish {
            self.turn_open_lines(&mut ordered, from, pass_zs.len());
        }
        move_starts(&mut ordered, if finish { StartAt::Optimize } else { self.start }, from);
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
            if !*closed && gap(pts[pts.len() - 1]) < gap(pts[0]) - crate::geom::SAME {
                pts.reverse();
            }
            at = if *closed || back_where_begun { pts[0] } else { pts[pts.len() - 1] };
        }
    }
}
