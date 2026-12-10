//! One loop or line of a profile while it is cut: made ready, then every pass of it.

use super::*;

/// One loop or line of a profile while it is cut.
pub(super) struct Trace {
    pub(super) pts: Vec<P>,
    /// The same points, back round to the first on a closed loop.
    pub(super) route: Vec<P>,
    pub(super) closed: bool,
    /// How long the route is.
    pub(super) total: f64,
    /// Which side of the way it goes the leads are on.
    pub(super) side_sign: f64,
    pub(super) has_lead: bool,
    pub(super) lead_length: f64,
    /// The way it sets off from its start.
    pub(super) set_off: P,
    pub(super) lead_in: Vec<P>,
    /// How far on the loop now starts from where its tabs were spaced from.
    pub(super) shift: f64,
}

impl Passes<'_> {
    /// One loop or line ready to cut: its length, the side its leads go to, the lead that fits and
    /// the way it sets off.
    pub(super) fn trace(&self, pts: Vec<P>, closed: bool, group: &[Vec<P>]) -> Trace {
        let mut route = pts.clone();
        if closed {
            route.push(pts[0]);
        }
        let total: f64 = route.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum();
        let side_sign = away_from_part(&pts, closed, self.side);
        // A lead that would reach into the part is shortened, or left out.
        let lead_length = if self.op.lead && self.op.lead_length() > 0.0 && pts.len() >= 2 {
            if closed {
                let others: Vec<&[P]> = group.iter().filter(|g| **g != pts).map(|g| g.as_slice()).collect();
                fitted_lead(&pts, &others, self.side, side_sign, self.op)
            } else {
                Some(self.op.lead_length())
            }
        } else {
            None
        };
        // A lead is turned to the way the cut sets off: a shape too small to set off any way has
        // none, and is cut from straight above, like a shape whose points are all the same one.
        let heading = first_heading(&pts, &route, closed, total, self.op.tool.dia);
        let has_lead = lead_length.is_some() && heading.is_some();
        let lead_length = lead_length.unwrap_or(0.0);
        let set_off = heading.unwrap_or([1.0, 0.0]);
        let lead_in = if has_lead { lead_points_for(pts[0], set_off, side_sign, self.op, false, lead_length) } else { Vec::new() };
        Trace { pts, route, closed, total, side_sign, has_lead, lead_length, set_off, lead_in, shift: 0.0 }
    }

    /// Every pass of one loop or line: down to the depth, along it, and out.
    pub(super) fn cut_trace(&self, e: &mut Emit, mut t: Trace, pass_zs: &[f64], stage: Stage) {
        let mut previous = -self.op.start_depth;
        for (i, z) in pass_zs.iter().enumerate() {
            // Back the way it came, from where the last pass ended.
            if i > 0 && self.op.zigzag_open && !t.closed && !t.has_lead {
                t.pts.reverse();
                t.route.reverse();
            }
            let tab_z = (self.op.tabs && t.closed && *z < self.tab_top).then_some(self.tab_top);
            let before_tab = self.first_tab_start(&t, tab_z);
            let way = self.descent(&t, previous, *z, tab_z);
            self.enter(e, &t, &way, i == 0, stage);
            if way.zigzag {
                self.zig_zag_down(e, &t, &way, before_tab);
            }
            let last_pass = i + 1 == pass_zs.len();
            // A ramp the whole way round goes on down with no lap between depths.
            let recut = !(t.closed && way.ramp_from.is_some() && ramps_whole_way(self.op) && !last_pass);
            walk_from(e, &t.pts, t.closed, *z, self.op, way.ramp_from, tab_z, t.shift, recut);
            if let (Some(from), true, false) = (way.ramp_from, t.closed, last_pass) {
                self.go_on_from_ramp(&mut t, from, *z);
            }
            previous = *z;
            if t.has_lead || !t.closed || i + 1 == pass_zs.len() {
                self.leave(e, &t, *z, before_tab, stage);
            }
        }
        if stage != (Stage::Rough { stay_down: true }) {
            e.retract();
        }
    }

    /// How far along the first tab starts: moves added at full depth near the start must stop
    /// short of it.
    fn first_tab_start(&self, t: &Trace, tab_z: Option<f64>) -> f64 {
        match tab_z {
            Some(_) if tabs_wanted(self.op) => tab_spans(&t.pts, t.total, self.op, t.shift)
                .into_iter()
                .filter(|(_, b)| *b > 0.0)
                .map(|(a, _)| a.max(0.0))
                .fold(f64::MAX, f64::min),
            _ => f64::MAX,
        }
    }
}
