//! Profiles: cutting along, inside or outside shapes, with tabs, leads and passes.

use super::*;

/// What a profile's cut is doing, when a separate last pass splits it in two.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Stage {
    Whole,
    /// Stays at depth at the end if the finish follows without a lift.
    Rough {
        stay_down: bool,
    },
    /// Linked: comes straight across from the rough loop at depth.
    Finish {
        linked: bool,
    },
}

pub(super) fn profile_like(e: &mut Emit, op: &Op, side: Side) {
    let radius = op.tool.dia / 2.0 + op.allowance;
    let zs = depths(op);
    // No allowance, or just one pass, means no separate last pass at all.
    let separate_last = op.last_pass && op.last_allowance > 0.0 && side != Side::On && zs.len() >= 2;
    let extra = if separate_last { op.last_allowance } else { 0.0 };
    let margin = radius + extra + op.tool.dia;
    // Each set of shapes on its own grid; a set inside another shape counts its inside the other way round.
    let fields: Vec<(Field, bool, Vec<Vec<P>>)> = if side == Side::On {
        Vec::new()
    } else {
        regions(&op.paths, 2.0 * margin, false)
            .into_iter()
            .filter_map(|set| {
                let shapes: Vec<Path> = set.iter().map(|i| op.paths[*i].clone()).collect();
                let others = op.paths.iter().enumerate().filter(|(i, p)| p.closed && !set.contains(i)).map(|(_, p)| p);
                let flipped = inside_even_odd(others, shapes[0].pts[0]);
                let loops: Vec<Vec<P>> = shapes.iter().map(|p| p.pts.clone()).collect();
                Some((Field::build_to(&shapes, margin, 900, op.tool.dia / 64.0)?, flipped, loops))
            })
            .collect()
    };
    // The offsets worked out exactly: straight
    // stretches stay single lines, so a loop's start falls on the end of one, as a loop
    // starts on a span's start. Grown or shrunk by `inset` (positive inward).
    let exact_offset = |loops: &[Vec<P>], inset: f64| -> Vec<Vec<P>> {
        let engine = toolpath_tolerance(op) * OFFSET_TOLERANCE_SHARE;
        crate::model3d::solid::shrunk(loops, inset, (8.0 * engine / inset.abs().max(1e-3)).sqrt().clamp(0.02, 0.5))
    };
    // Square corners are worked out shape by shape, which only suits shapes not inside each other.
    let closed: Vec<&Path> = op.paths.iter().filter(|p| p.closed).collect();
    let separate = closed
        .iter()
        .enumerate()
        .all(|(i, p)| closed.iter().enumerate().all(|(j, q)| i == j || !inside_even_odd(std::slice::from_ref(*q), p.pts[0])));
    let sharp = op.sharp_corners && side == Side::Outside && separate;
    let keep_click_order = op.order == Order::AsDrawn || op.order_choices.is_some_and(|c| c.selection);
    let source = |l: &[P]| {
        (0..op.paths.len())
            .min_by(|a, b| distance_to_path(l[0], &op.paths[*a]).total_cmp(&distance_to_path(l[0], &op.paths[*b])))
            .unwrap_or(0)
    };
    let loops_at = |off: f64| -> Vec<(Vec<P>, bool)> {
        let mut out = Vec::new();
        // A square corner in a notch narrower than the tool, or by a close neighbour, would cut into the part.
        let square: Option<Vec<Vec<P>>> = sharp
            .then(|| closed.iter().map(|p| sharp_offset(p, off)).collect::<Vec<_>>())
            .filter(|loops| loops.iter().all(|l| stays_clear(l, &op.paths, off)));
        match side {
            Side::Outside if square.is_some() => {
                out.extend(square.unwrap_or_default().into_iter().map(|l| (oriented(l, !op.climb), true)));
            }
            Side::Outside => {
                for (_, flipped, loops) in &fields {
                    let level = if *flipped { off } else { -off };
                    let found = exact_offset(loops, level);
                    out.extend(found.into_iter().map(|l| (oriented(l, !op.climb), true)));
                }
            }
            Side::Inside => {
                for (_, flipped, loops) in &fields {
                    let level = if *flipped { -off } else { off };
                    let found = exact_offset(loops, level);
                    out.extend(found.into_iter().map(|l| (oriented(l, op.climb), true)));
                }
            }
            _ => {}
        }
        // Worked-out outlines come back in no special order, so put them in the order of their shapes.
        if keep_click_order {
            out.sort_by_key(|item: &(Vec<P>, bool)| source(&item.0));
        }
        // Open lines can only be followed.
        for p in &op.paths {
            if !p.closed {
                out.push((p.pts.clone(), false));
            } else if side == Side::On {
                // Around a closed shape, on its line turns the same way as outside it.
                out.push((oriented(p.pts.clone(), !op.climb), true));
            }
        }
        out
    };
    let tab_top = -(op.cut_depth - op.tab_thickness);
    let start = if op.start_at == StartAt::Keep && op.start_mid_span { StartAt::Optimize } else { op.start_at };
    // With leads, the start isn't moved to suit the tool: only a chosen point moves it.
    // Ramps don't stop it: there the starts are moved in a first run that only
    // counts the moves, on the loops themselves, and kept.
    let start = if start == StartAt::Optimize && op.lead { StartAt::Keep } else { start };
    let passes = Passes { op, side, start, tab_top, radius, extra };
    if separate_last {
        // Shape by shape: rough loops down to the depth before the last, then the finish at the last.
        let rough = passes.settle(loops_at(radius + extra), e.last());
        let mut last = loops_at(radius);
        if op.last_reverse {
            for (pts, _) in &mut last {
                pts.reverse();
            }
        }
        // A ramp the whole way round only cuts flat at the last depth, so the rough loop goes there too.
        let spiral = op.ramp && op.ramp_kind == RampKind::Spiral;
        let upper = if spiral { &zs[..] } else { &zs[..zs.len() - 1] };
        let bottom = &zs[zs.len() - 1..];
        let mut shapes: Vec<usize> = Vec::new();
        for item in &rough {
            let shape = source(&item.0);
            if !shapes.contains(&shape) {
                shapes.push(shape);
            }
        }
        for shape in shapes {
            let own: Vec<_> = rough.iter().filter(|item| source(&item.0) == shape).cloned().collect();
            let (finish, others): (Vec<_>, Vec<_>) = last.into_iter().partition(|item: &(Vec<P>, bool)| source(&item.0) == shape);
            last = others;
            let linked = !upper.is_empty() && !op.ramp && !op.lead && own.len() == 1 && finish.len() == 1 && own[0].1 && finish[0].1;
            if !upper.is_empty() {
                passes.run(e, own, upper, Stage::Rough { stay_down: linked });
            }
            passes.run(e, finish, bottom, Stage::Finish { linked });
        }
        // A finish with no rough loop of its own: the offset can close up before reaching the shape.
        passes.run(e, last, bottom, Stage::Finish { linked: false });
    } else {
        passes.run(e, loops_at(radius + extra), &zs, Stage::Whole);
    }
}

/// What cutting a profile's loops takes, once the loops are worked out: its settings, the side,
/// the chosen start, the height of the tabs' tops, how far the tool's middle stays off the line
/// and what the finishing pass leaves.
struct Passes<'a> {
    op: &'a Op,
    side: Side,
    start: StartAt,
    tab_top: f64,
    radius: f64,
    extra: f64,
}

impl Passes<'_> {
    /// The order is settled with each shape starting where it was drawn to, and only then is
    /// the start moved.
    fn settle(&self, mut items: Vec<(Vec<P>, bool)>, from: [f64; 3]) -> Vec<(Vec<P>, bool)> {
        // Twice the offset, as a worked-out loop on a curve can sit a little further off than that.
        start_from_shapes(&mut items, &self.op.paths, 2.0 * (self.radius.abs() + self.extra.abs()) + 1e-3);
        match self.op.order_choices {
            Some(choices) => best_order(items, choices, from),
            None => sort_paths(items, self.op.order, from),
        }
    }

    fn run(&self, e: &mut Emit, items: Vec<(Vec<P>, bool)>, pass_zs: &[f64], stage: Stage) {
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

    /// One loop or line ready to cut: its length, the side its leads go to, the lead that fits and
    /// the way it sets off.
    fn trace(&self, pts: Vec<P>, closed: bool, group: &[Vec<P>]) -> Trace {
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
    fn cut_trace(&self, e: &mut Emit, mut t: Trace, pass_zs: &[f64], stage: Stage) {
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

    /// How a pass gets from the depth before (`previous`) down to `z`: straight down, down a
    /// ramp along the cut, there and back, or down the lead.
    fn descent(&self, t: &Trace, previous: f64, z: f64, tab_z: Option<f64>) -> Descent {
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
    fn enter(&self, e: &mut Emit, t: &Trace, way: &Descent, first: bool, stage: Stage) {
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
    fn zig_zag_down(&self, e: &mut Emit, t: &Trace, way: &Descent, before_tab: f64) {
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
    fn go_on_from_ramp(&self, t: &mut Trace, from: f64, z: f64) {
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
    fn leave(&self, e: &mut Emit, t: &Trace, z: f64, before_tab: f64, stage: Stage) {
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

/// One loop or line of a profile while it is cut.
struct Trace {
    pts: Vec<P>,
    /// The same points, back round to the first on a closed loop.
    route: Vec<P>,
    closed: bool,
    /// How long the route is.
    total: f64,
    /// Which side of the way it goes the leads are on.
    side_sign: f64,
    has_lead: bool,
    lead_length: f64,
    /// The way it sets off from its start.
    set_off: P,
    lead_in: Vec<P>,
    /// How far on the loop now starts from where its tabs were spaced from.
    shift: f64,
}

/// How one pass comes down from the depth before it to its own.
struct Descent {
    previous: f64,
    z: f64,
    /// How far down that is.
    depth: f64,
    /// Down along the lead.
    ramp_on_lead: bool,
    /// There and back along the start of the cut.
    zigzag: bool,
    /// The height a ramp along the cut starts from.
    ramp_from: Option<f64>,
    /// The height the tool comes down to before the cut starts.
    plunge_z: f64,
}

/// Moves each loop's start to where it was asked for: kept, nearest a chosen place, or nearest
/// where the tool comes from.
fn move_starts(ordered: &mut [(Vec<P>, bool)], start: StartAt, from: [f64; 3]) {
    match start {
        StartAt::Keep => {}
        StartAt::Near(place) => {
            for (pts, closed) in ordered {
                if *closed {
                    if let Some(target) = spot_on_box(pts, place) {
                        start_loop_near_point(pts, target);
                    }
                } else {
                    start_line_at(pts, place);
                }
            }
        }
        StartAt::Optimize => {
            let mut at = [from[0], from[1]];
            for (pts, closed) in ordered {
                if *closed {
                    start_near(pts, at);
                }
                at = if *closed { pts[0] } else { pts[pts.len() - 1] };
            }
        }
    }
}

/// The way from one point to another, one unit long.
fn unit_dir(a: P, b: P) -> P {
    let len = (b[0] - a[0]).hypot(b[1] - a[1]).max(crate::geom::SAME);
    [(b[0] - a[0]) / len, (b[1] - a[1]) / len]
}

/// The way the loop sets off, over a tenth of the tool's diameter: a worked-out loop's
/// first step can be tiny and turned a little off its true direction.
/// On a closed loop that runs smoothly through its start, the way across the start from
/// a little before it to a little after, which is true on a small circle too.
/// None for a loop or line too short to go any way: its points are one spot.
fn first_heading(pts: &[P], route: &[P], closed: bool, total: f64, tool_dia: f64) -> Option<P> {
    let heading = (tool_dia * 0.1).min(total * 0.1);
    if heading <= crate::geom::SAME {
        return None;
    }
    Some({
        let ahead = unit_dir(route[0], along(route, heading));
        if closed {
            let behind = unit_dir(along(route, total - heading), route[0]);
            let across = unit_dir(along(route, total - heading), along(route, heading));
            let on_arc = turn_on_whole_circle(pts);
            if ahead[0] * behind[0] + ahead[1] * behind[1] > 20f64.to_radians().cos() {
                across
            } else if let Some(t) = on_arc {
                // On an arc of radius R, chords of lengths l0 and l1 turn (l0 + l1) / 2R
                // from one to the next, and the first lies l0 / 2R off the tangent.
                let d = unit_dir(pts[0], pts[1]);
                let (l0, l1) = ((pts[1][0] - pts[0][0]).hypot(pts[1][1] - pts[0][1]), (pts[2][0] - pts[1][0]).hypot(pts[2][1] - pts[1][1]));
                let back = t * l0 / (l0 + l1).max(crate::geom::NIL);
                let (c, s) = ((-back).cos(), (-back).sin());
                [d[0] * c - d[1] * s, d[0] * s + d[1] * c]
            } else {
                ahead
            }
        } else {
            ahead
        }
    })
}

/// On a whole circle drawn with few points (the 60 plate's grouped holes turn 20° a point), how
/// much it turns at its second point. Such a loop isn't smooth through its start: the way its
/// first piece sets off is the first step turned back by its share of the turn, and the lead
/// then goes straight to the hole's middle, as off the true arc. None for any other loop.
fn turn_on_whole_circle(pts: &[P]) -> Option<f64> {
    let signed_turn = |k: usize| -> Option<f64> {
        let (a, b, c) = (pts.get(k.checked_sub(1)?)?, pts.get(k)?, pts.get(k + 1)?);
        let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
        (u[0].hypot(u[1]) > crate::geom::SAME && v[0].hypot(v[1]) > crate::geom::SAME)
            .then(|| (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1]))
    };
    match (signed_turn(1), signed_turn(2)) {
        (Some(t1), Some(t2))
            if t1.abs() > 0.5f64.to_radians()
                && t1.abs() < 45f64.to_radians()
                && (t1 - t2).abs() < 0.2 * t1.abs() + 0.5f64.to_radians() =>
        {
            Some(t1)
        }
        _ => None,
    }
    // Only on a whole circle: every point turns the same way, by about the same.
    .filter(|t1| {
        let n = pts.len();
        let turns: Vec<f64> = (0..n)
            .filter_map(|k| {
                let (a, b, c) = (pts[(k + n - 1) % n], pts[k], pts[(k + 1) % n]);
                let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
                (u[0].hypot(u[1]) > crate::geom::NEAR && v[0].hypot(v[1]) > crate::geom::NEAR)
                    .then(|| (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1]))
            })
            .collect();
        let whole: f64 = turns.iter().sum();
        n >= 6
            && (whole.abs() - std::f64::consts::TAU).abs() < 0.05
            && turns.iter().all(|t| t.signum() == t1.signum() && t.abs() < 2.0 * t1.abs() + 1f64.to_radians())
    })
}
