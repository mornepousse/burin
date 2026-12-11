//! How a pass of a profile comes down to its depth, enters the cut and leaves it.

use super::*;

/// How much of a lead a zig-zag on it goes along before it comes back.
const ZIG_ON_LEAD: f64 = 0.95;

/// Shapes shorter than this many millimetres aren't ramped, nor passes under 1% of it.
const SHORTEST_RAMP: f64 = 1.0;

/// How one pass comes down from the depth before it to its own.
pub(super) struct Descent {
    previous: f64,
    z: f64,
    /// How far down that is.
    depth: f64,
    /// Down along the lead.
    ramp_on_lead: bool,
    /// There and back along the start of the cut.
    pub(super) zigzag: bool,
    /// The height a ramp along the cut starts from.
    pub(super) ramp_from: Option<f64>,
    /// The height the tool comes down to before the cut starts.
    plunge_z: f64,
}

impl Passes<'_> {
    /// How a pass gets from the depth before (`previous`) down to `z`: straight down, down a
    /// ramp along the cut, there and back, or down the lead.
    pub(super) fn descent(&self, t: &Trace, previous: f64, z: f64, tab_z: Option<f64>) -> Descent {
        let depth = (previous - z).abs();
        let smallest = if self.op.tool.metric { SHORTEST_RAMP } else { SHORTEST_RAMP / 25.4 };
        let wants_ramp = self.op.ramp && t.total >= smallest && depth >= smallest * 0.01;
        let ramp_on_lead = wants_ramp && t.has_lead && self.op.ramp_on_lead;
        // A line that doesn't come back round, or a cut led into, can only go there and back.
        let zigzag = wants_ramp && !ramp_on_lead && (self.op.ramp_kind == RampKind::ZigZag || !t.closed || t.has_lead);
        let ramp_from = (wants_ramp && !ramp_on_lead && !zigzag).then_some(previous);
        let lead_z = if ramp_on_lead || (wants_ramp && t.has_lead) { previous } else { z };
        let plunge_z = if zigzag { previous } else { ramp_from.unwrap_or(lead_z) };
        // A loop that starts on a tab comes down only to the tab's top there.
        let on_tab = t.closed
            && !t.has_lead
            && tab_z.is_some()
            && tabs_wanted(self.op)
            && tab_spans(&t.pts, t.total, self.op, t.shift).iter().any(|(a, b)| *a < 0.0 && *b > 0.0);
        let plunge_z = if on_tab { plunge_z.max(self.tab_top) } else { plunge_z };
        Descent { previous, z, depth, ramp_on_lead, zigzag, ramp_from, plunge_z }
    }

    /// To the start of the cut: along the lead, across from the rough loop, from above, or
    /// staying down from the pass before.
    pub(super) fn enter(&self, e: &mut Emit, t: &Trace, way: &Descent, first: bool, stage: Stage) {
        let pts = &t.pts;
        if t.has_lead {
            self.enter_by_lead(e, t, way);
        } else if first && stage == (Stage::Finish { linked: true }) {
            // Across from the rough loop at the height it finished at, then down.
            e.join(pts[0][0], pts[0][1], e.last()[2]);
            e.feed(pts[0][0], pts[0][1], way.plunge_z);
        } else if first || !t.closed {
            // Stay down between passes on a closed loop.
            e.go_to(pts[0][0], pts[0][1], way.plunge_z);
        } else {
            e.feed(pts[0][0], pts[0][1], way.plunge_z);
        }
    }

    /// Down at the lead's far end, then along it to the start of the cut, going down on the way
    /// when the ramp is on the lead.
    fn enter_by_lead(&self, e: &mut Emit, t: &Trace, way: &Descent) {
        let (pts, lead_in) = (&t.pts, &t.lead_in);
        let (previous, z, plunge_z, ramp_on_lead) = (way.previous, way.z, way.plunge_z, way.ramp_on_lead);
        e.go_to(lead_in[0][0], lead_in[0][1], plunge_z);
        // A zig-zag on the lead: once along 95% of it and back, then the lead at full depth;
        // other ramps go down the whole lead.
        let zig_on_lead = ramp_on_lead && self.op.ramp_kind == RampKind::ZigZag;
        if zig_on_lead {
            let mut way = lead_in.clone();
            way.push(pts[0]);
            let length: f64 = way.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum();
            let turn = along(&way, length * ZIG_ON_LEAD);
            e.feed(turn[0], turn[1], (previous + z) / 2.0);
            e.feed(lead_in[0][0], lead_in[0][1], z);
        }
        let count = lead_in.len();
        for (k, q) in lead_in.iter().enumerate().skip(1) {
            let h = if zig_on_lead {
                z
            } else if ramp_on_lead {
                previous + (z - previous) * k as f64 / count as f64
            } else {
                plunge_z
            };
            e.feed(q[0], q[1], h);
        }
        e.feed(pts[0][0], pts[0][1], if ramp_on_lead { z } else { plunge_z });
    }

    /// Forward along the cut going part of the way down, and back along it for the
    /// next part (the leg's pieces, then the same pieces reversed).
    pub(super) fn zig_zag_down(&self, e: &mut Emit, t: &Trace, way: &Descent, before_tab: f64) {
        let (previous, z) = (way.previous, way.z);
        let (leg, times) = zig_zag(self.op, way.depth);
        let leg = leg.min(t.total).min(before_tab);
        let way = route_to(&t.route, leg);
        let drop = (previous - z) / (2 * times) as f64;
        let share = |s: f64| if leg > 0.0 { s / leg } else { 1.0 };
        for k in 0..times {
            for (q, s) in way.iter().skip(1) {
                e.feed(q[0], q[1], previous - drop * (2 * k) as f64 - drop * share(*s));
            }
            for (q, s) in way.iter().rev().skip(1) {
                e.feed(q[0], q[1], previous - drop * (2 * k + 1) as f64 - drop * (1.0 - share(*s)));
            }
        }
    }

    /// The loop goes on from where its ramp ended (it starts again at
    /// the point nearest there): the next ramp follows on, with no move
    /// across back to the start.
    pub(super) fn go_on_from_ramp(&self, t: &mut Trace, from: f64, z: f64) {
        let s = ramp_distance(self.op, from, z).min(t.total);
        if s > 0.0 && s < t.total {
            t.pts = restart_at(&t.pts, s);
            t.route = t.pts.clone();
            t.route.push(t.pts[0]);
            t.shift = (t.shift + s).rem_euclid(t.total);
        }
    }

    /// The end of a pass that doesn't stay down for the next: on past the start, out along the
    /// lead, and up when the cut was led into.
    pub(super) fn leave(&self, e: &mut Emit, t: &Trace, z: f64, before_tab: f64, stage: Stage) {
        // Running on past the start leaves no mark where the cut closes.
        // The finish takes away any mark left where a rough loop closes.
        if t.closed && self.op.overcut > 0.0 && (t.has_lead || !matches!(stage, Stage::Rough { .. })) {
            let n = (t.route.len() * 2).max(2);
            let reach = self.op.overcut.min(t.total).min(before_tab);
            for k in 1..=n {
                let q = along(&t.route, reach * k as f64 / n as f64);
                e.feed(q[0], q[1], z);
            }
        }
        if t.has_lead && self.op.lead_out {
            self.lead_out(e, t, z, before_tab);
        }
        if t.has_lead {
            e.retract();
        }
    }

    /// Out along a lead, from where the cut ends and the way it is going there.
    fn lead_out(&self, e: &mut Emit, t: &Trace, z: f64, before_tab: f64) {
        let (route, total) = (&t.route, t.total);
        let (end, dir) = if t.closed && self.op.overcut > 0.0 {
            let s = self.op.overcut.min(total).min(before_tab);
            (along(route, s), unit_dir(along(route, s), along(route, (s + total / 1000.0).min(total))))
        } else {
            let last = route[route.len() - 1];
            (last, if t.closed { t.set_off } else { unit_dir(route[route.len() - 2], last) })
        };
        for q in lead_points_for(end, dir, t.side_sign, self.op, true, t.lead_length) {
            e.feed(q[0], q[1], z);
        }
    }
}
