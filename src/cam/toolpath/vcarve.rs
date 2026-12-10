//! V-carving: the V-bit's depth following the shape's width, and prism carving.

use super::*;

/// Below this angle a tool has no V to carve with.
pub const FLAT_TOOL_ANGLE: f64 = 1.0;

/// What keeps a carving from going deeper where its shapes are wide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CarveStop {
    /// The depth the person asked for: the flat depth, or an end mill's depth.
    Asked,
    /// A ball nose's own radius, below which it has no curve to carve with.
    Ball,
    /// The bottom of the material.
    Material,
}

/// Whether this V-carve is cut by the tool's own profile (a V-bit's slope, a ball's curve) rather
/// than by an end mill following the outlines.
fn carved_by_profile(op: &Op) -> bool {
    (op.tool.kind == ToolKind::BallNose && op.clearance_tool.is_none()) || op.tool.angle >= FLAT_TOOL_ANGLE
}

/// The deepest a V-carve may go below its start depth, and what sets that: the smallest of the
/// depth asked for, a ball's radius and what is left of the material under the start depth.
/// Wider parts of the shapes are cut flat there, as with a flat depth. `thickness`: the
/// material's. A V-bit's cone is no limit: in passes, the straight part above it follows the
/// point down (`carve_below_point` tells of it).
pub fn carve_limit(op: &Op, thickness: f64) -> (f64, CarveStop) {
    let radius = op.tool.dia / 2.0;
    let mut limit = (f64::MAX, CarveStop::Asked);
    if !carved_by_profile(op) {
        limit.0 = if op.flat_depth > 0.0 { op.flat_depth } else { op.cut_depth }.max(0.0);
    } else {
        if op.flat_depth > 0.0 {
            limit.0 = op.flat_depth;
        }
        if op.tool.kind == ToolKind::BallNose && radius < limit.0 {
            limit = (radius, CarveStop::Ball);
        }
    }
    let material = (thickness - op.start_depth).max(0.0);
    if material < limit.0 {
        limit = (material, CarveStop::Material);
    }
    limit
}

/// How deep below the material's top a V-carve goes at its deepest: as deep as the widest place
/// of its shapes asks of the bit, and no deeper than `carve_limit` lets it. Without shapes yet,
/// the depth asked for, if any.
pub fn carve_depth(op: &Op, thickness: f64) -> f64 {
    let (limit, _) = carve_limit(op, thickness);
    if !carved_by_profile(op) {
        return op.start_depth + limit;
    }
    let Some(field) = Field::build_to(&op.paths, op.tool.dia, 900, finest_cell(op)) else {
        return op.start_depth + if op.flat_depth > 0.0 { limit } else { 0.0 };
    };
    let (radius, half) = (op.tool.dia / 2.0, (op.tool.angle.to_radians() / 2.0).tan().max(1e-3));
    let carve = Carve { op, field: &field, radius, half, ball: op.tool.kind == ToolKind::BallNose, cap: limit, join: 0.0 };
    op.start_depth + carve.full_depth()
}

/// When the material, rather than the person, stopped this V-carve going as deep as its shapes
/// are wide or as its flat depth asks: the depth below the start depth it was held to.
/// `moves`: the toolpath as made, which tells whether that depth was reached.
pub fn carve_held(op: &Op, moves: &[Move], thickness: f64) -> Option<f64> {
    if op.kind != OpKind::VCarve || op.project {
        return None;
    }
    let (limit, stop) = carve_limit(op, thickness);
    (stop == CarveStop::Material && deepest_move(moves) - op.start_depth >= limit - same_spot_of(op)).then_some(limit)
}

/// When this V-carve goes deeper below its start depth than the cone of its V-bit is high (from
/// the bit's diameter and angle): that depth and the cone's height. Below the cone the straight
/// part of the bit cuts, in what the passes above have opened.
pub fn carve_below_point(op: &Op, moves: &[Move]) -> Option<(f64, f64)> {
    if op.kind != OpKind::VCarve || op.project || op.tool.kind == ToolKind::BallNose || op.tool.angle < FLAT_TOOL_ANGLE {
        return None;
    }
    let cone = op.tool.dia / 2.0 / (op.tool.angle.to_radians() / 2.0).tan().max(1e-3);
    let depth = deepest_move(moves) - op.start_depth;
    (depth > cone + same_spot_of(op)).then_some((depth, cone))
}

/// Closer than this counts as the same spot, in the tool's unit.
fn same_spot_of(op: &Op) -> f64 {
    if op.tool.metric {
        SAME_SPOT_MM
    } else {
        SAME_SPOT_MM / 25.4
    }
}

/// The grid's cells no wider than half the stepover: a large V-bit with a fine stepover (31.75
/// mm and 0.41 mm in the person's flat V-Carve test) would otherwise have rings closer than a
/// cell.
fn finest_cell(op: &Op) -> f64 {
    (op.tool.dia / 64.0).min(op.tool.dia * op.tool.stepover / 2.0).max(op.tool.dia / 400.0)
}

pub(super) fn vcarve(e: &mut Emit, op: &Op, job: &JobSize) {
    let half = (op.tool.angle.to_radians() / 2.0).tan().max(1e-3);
    let Some(field) = Field::build(&op.paths, op.tool.dia, 900) else { return };
    let reach = op.tool.dia / 2.0;
    // A ball nose carves by its own profile, as a V-bit does by its angle.
    if op.kind == OpKind::VCarve && op.tool.kind == ToolKind::BallNose && op.clearance_tool.is_none() {
        profile_carve(e, op, job.thickness);
        return;
    }
    if op.tool.angle < FLAT_TOOL_ANGLE && op.kind == OpKind::VCarve {
        // An end mill can't carve a slope: it follows each shape once, its radius inside, at the
        // flat depth, as the saved jobs show (a 2 mm end mill: every cut 1.0 mm inside the letters,
        // at the flat depth, one trace per outline). Passes by the tool's pass depth are Burin's.
        // Never below the bottom of the material.
        let (depth, _) = carve_limit(op, job.thickness);
        if depth <= 0.0 {
            return;
        }
        // Only the ring a radius inside, as in the saved jobs. With a flat bottom rings
        // one stepover further in (levels `L + k * step`) might be added, yet the saved jobs
        // clear nothing in the middle of big letters, so what stops it isn't known yet.
        let mut rings: Vec<Vec<P>> = field.contours(reach).into_iter().map(|pts| oriented(pts, op.climb)).collect();
        // With a clearing tool, the end mill also cuts where that tool can't get in: rings at
        // L + k * stepover (k from 1) below L + the clearing tool's radius, each only along the
        // parts of the shape too narrow for a disc of that size.
        if let (Some(ct), true) = (&op.last_clearance(), op.flat_depth > 0.0) {
            let limit = reach + ct.dia / 2.0;
            let step = step_of(op).max(field.cell);
            let reached = middle_reach(&field, reach + step, limit);
            let mut level = reach + step;
            while level < limit {
                let mut band = field.clone();
                for (i, v) in band.d.iter_mut().enumerate() {
                    *v = (*v - level as f32).min(limit as f32 - reached[i]);
                }
                rings.extend(band.contours(0.0).into_iter().map(|pts| oriented(pts, op.climb)));
                level += step;
            }
        }
        // The flat bottom is cleared by the same end mill going on inwards, a ring every
        // stepover, until nothing is left.
        if op.clear_flat && op.flat_depth > 0.0 {
            let step = step_of(op).max(field.cell);
            let mut level = reach + step;
            loop {
                let found = field.contours(level);
                if found.is_empty() {
                    break;
                }
                rings.extend(found.into_iter().map(|pts| oriented(pts, op.climb)));
                level += step;
            }
        }
        for d in passes_for(depth, op.tool.pass_depth, false) {
            let z = -(op.start_depth + d);
            for pts in &rings {
                e.go_to(pts[0][0], pts[0][1], z);
                walk(e, pts, true, z, op, None, None);
                e.retract();
            }
        }
        return;
    }
    if op.kind == OpKind::VCarve {
        profile_carve(e, op, job.thickness);
        return;
    }
    // Fine enough to trace the middle of thin strokes, which set how deep the V goes.
    let step = (op.tool.dia * op.tool.stepover).min(op.tool.dia * 0.02).max(field.cell * 0.5);
    let limit = if op.kind == OpKind::Prism {
        op.cut_depth
    } else if op.flat_depth > 0.0 {
        op.flat_depth
    } else {
        f64::MAX
    };
    let mut level = field.cell * 0.25;
    loop {
        let found = field.contours(level);
        if found.is_empty() {
            break;
        }
        let z = -(op.start_depth + (level.min(reach) / half).min(limit));
        for pts in found {
            let pts = oriented(pts, op.climb);
            e.go_to(pts[0][0], pts[0][1], z);
            walk(e, &pts, true, z, op, None, None);
            e.retract();
        }
        level += step;
    }
}

/// A V-carve by the tool's own profile (a V-bit, or a ball nose): the full depth is the middle's distance from the outline over the
/// tangent of half the angle (a 3.8 mm hole, 60 degree bit: 6.58 mm), and no deeper than
/// `carve_limit` lets it: the flat depth, a ball's radius, the material. Where that is
/// deeper than the pass depth, every whole pass depth above it is cleared first: a ring where the
/// V touches the outline at that depth (depth × tan(half angle) in), then rings a clearing step
/// further in each while any are left, cut from the inside out in one go. The
/// last pass walks the middle line at its own depth: in a round hole, a plunge
/// in the middle.
/// How far round a closed ring is.
pub(super) fn ring_length(r: &[P]) -> f64 {
    (0..r.len()).map(|k| (r[(k + 1) % r.len()][0] - r[k][0]).hypot(r[(k + 1) % r.len()][1] - r[k][1])).sum()
}

pub(super) fn profile_carve(e: &mut Emit, op: &Op, thickness: f64) {
    let Some(field) = Field::build_to(&op.paths, op.tool.dia, 900, finest_cell(op)) else { return };
    // The tool's profile: how far in from the outline its side touches at a depth
    // (for a V-bit, depth × tan(half the angle); for a ball nose, the
    // ball's radius at that height, then the tool's radius below it), and how deep it goes where
    // the middle is a distance in (distance / tan; for a ball nose, from
    // the ball's profile, and no deeper than the ball's radius beyond it).
    let radius = op.tool.dia / 2.0;
    let half = (op.tool.angle.to_radians() / 2.0).tan().max(1e-3);
    let ball = op.tool.kind == ToolKind::BallNose;
    // How deep it may go at all: the flat depth when asked for, a ball's own radius and the
    // material. Wider parts are cut flat there.
    let (cap, _) = carve_limit(op, thickness);
    let join = toolpath_tolerance(op) * 10.0 + field.cell * 1.5;
    let carve = Carve { op, field: &field, radius, half, ball, cap, join };
    let deepest_middle = carve.deepest_middle();
    let full = carve.full_depth();
    // Capped where the middle lies further in than the tool's side reaches at its full depth.
    let capped = deepest_middle - op.allowance > carve.offset_at(full) + crate::geom::NEAR;
    // Between passes the tool's clearing stepover, else its usual one;
    // at the full depth, its usual stepover.
    let usual = (op.tool.dia * op.tool.stepover).max(field.cell);
    let clearing = if op.tool.clear_step > 0.0 { op.tool.clear_step.max(field.cell) } else { usual };
    // Every whole pass depth above the full depth, then, where the tool can't reach the middle
    // (a flat depth, or a ball's radius), the full depth itself, cleared by rings.
    let pass = op.tool.pass_depth;
    let mut depths: Vec<f64> = Vec::new();
    let mut k = 1;
    while pass > 0.0 && k as f64 * pass < full - crate::geom::SAME {
        depths.push(k as f64 * pass);
        k += 1;
    }
    let passes = depths.len();
    if capped {
        depths.push(full);
    }
    // How deep the walk goes at a point, and how near two of its pieces' ends must be to be one cut
    // (the tolerance times 10.0).
    let mut walks = carve.middle_walks(full, capped);
    carve.cut_rings(e, RingPasses { depths, passes, capped, clearing, usual }, &mut walks);
    carve.cut_walks(e, walks);
}

/// What carving a prism takes: its settings, the distance field of its shapes, and the tool's
/// shape (its radius, the tangent of half its angle, a ball nose or not), the deepest it may go and
/// how near two pieces of the walk must be to join.
struct Carve<'a> {
    op: &'a Op,
    field: &'a Field,
    radius: f64,
    half: f64,
    ball: bool,
    cap: f64,
    join: f64,
}

impl Carve<'_> {
    /// How far from the outline the shapes' middle lies at their widest place.
    fn deepest_middle(&self) -> f64 {
        self.field.d.iter().copied().fold(0f32, f32::max) as f64
    }

    /// The carving's full depth: what the widest place asks of the tool, no deeper than it may go.
    fn full_depth(&self) -> f64 {
        self.depth_for((self.deepest_middle() - self.op.allowance).max(0.0)).min(self.cap)
    }

    /// How far in from the outline the tool's side touches at a depth: for a V-bit, depth ×
    /// tan(half the angle); for a ball nose, the ball's radius at that height, then its radius.
    fn offset_at(&self, d: f64) -> f64 {
        if self.ball {
            if d < self.radius {
                (2.0 * self.radius * d - d * d).max(0.0).sqrt()
            } else {
                self.radius
            }
        } else {
            d * self.half
        }
    }

    /// How deep the tool goes where its middle is `f` in: f / tan, or from the ball's profile and
    /// no deeper than its radius.
    fn depth_for(&self, f: f64) -> f64 {
        if self.ball {
            if f < self.radius {
                self.radius - (self.radius * self.radius - f * f).max(0.0).sqrt()
            } else {
                self.radius
            }
        } else {
            f / self.half
        }
    }

    /// The rings at `level` that enclose higher ground.
    fn roots(&self, level: f64) -> Vec<Vec<P>> {
        self.field.contours(level).into_iter().filter(|l| l.len() >= 3 && encloses_higher(self.field, l, level)).collect()
    }

    /// How deep the walk goes at a point.
    fn walk_z(&self, q: &P) -> f64 {
        -(self.op.start_depth + self.depth_for((self.field.sample(q[0], q[1]) - self.op.allowance).max(0.0)).min(self.cap))
    }

    /// The walks along the middle line, outline by outline: its pieces, or the one plunge of a round hole.
    fn middle_walks(&self, full: f64, capped: bool) -> Vec<Walk> {
        // Per outline: its walk's pieces, or the one plunge of a round hole.
        let mut walks: Vec<Walk> = Vec::new();
        // The last pass's walk, worked out before the rings: along the middle line, each point as deep as the tool reaches there (no
        // deeper than it may go). The outline, just inside, drawn onto the middle: its points climb
        // straight in until the distance from the outline stops growing.
        // With a flat depth and a clearing tool, the walk leaves out the pieces that run into the
        // outline's corners and keeps those between two flat parts (a neck narrower than the ring):
        // on the person's 80 cm plates the saved cuts rise only in two necks, 0.6 to 0.8 mm from the
        // outline, and on the 100 plate nowhere; the person's test without a clearing tool climbs
        // into every corner up to the surface.
        let no_corners = self.op.clearance_tool.is_some() && self.op.flat_depth > 0.0 && capped;
        // The outlines, then the holes in them: a neck between two holes of a letter (an 8's waist)
        // is only seen from the holes. Pieces already walked from another outline aren't walked again.
        let mut outlines_and_holes = self.roots(self.field.cell * 0.5);
        for ring in self.field.contours(self.field.cell * 0.5).into_iter().filter(|l| l.len() >= 3) {
            if !outlines_and_holes.iter().any(|o| o.len() == ring.len() && o[0] == ring[0]) {
                outlines_and_holes.push(ring);
            }
        }
        let seen_cell = self.field.cell * 1.5;
        let mut seen: std::collections::HashSet<(i64, i64)> = std::collections::HashSet::new();
        let key = |q: &P| ((q[0] / seen_cell).floor() as i64, (q[1] / seen_cell).floor() as i64);
        for outline in outlines_and_holes {
            let middle = onto_middle_line(self.field, &outline);
            let (lo, hi) = middle.iter().fold(([f64::MAX; 2], [f64::MIN; 2]), |(lo, hi), q| {
                ([lo[0].min(q[0]), lo[1].min(q[1])], [hi[0].max(q[0]), hi[1].max(q[1])])
            });
            if (hi[0] - lo[0]).max(hi[1] - lo[1]) <= self.field.cell * 2.0 {
                // A round hole's middle is a point: a plunge there.
                walks.push((Vec::new(), Some([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0])));
                continue;
            }
            // Only the middle line's parts no further in than the full depth's offset (the pass's offset
            // is the walk's limit): wider parts are
            // the rings'. Uncapped, that is the whole line.
            let limit = self.offset_at(full) + self.op.allowance + self.field.cell * 0.5;
            let walked = |q: &P| self.field.sample(q[0], q[1]) <= limit;
            let mut pts = middle.clone();
            if let Some(out) = pts.iter().position(|q| !walked(q)) {
                pts.rotate_left(out);
            } else {
                pts.push(pts[0]);
            }
            let mut runs: Vec<Vec<P>> = vec![Vec::new()];
            for q in pts {
                if walked(&q) {
                    // `runs` starts with one run and is only ever added to here.
                    runs.last_mut().unwrap().push(q);
                } else if runs.last().is_some_and(|r| !r.is_empty()) {
                    runs.push(Vec::new());
                }
            }
            // A corner's piece goes out to the outline and comes back where it left; a neck's runs
            // from one flat part to the other.
            let into_corner = |r: &Vec<P>| {
                r.iter().any(|q| self.field.sample(q[0], q[1]) < self.field.cell * 2.0)
                    && (r[0][0] - r[r.len() - 1][0]).hypot(r[0][1] - r[r.len() - 1][1]) < limit
            };
            runs.retain(|r| r.len() >= 2 && !(no_corners && into_corner(r)));
            // Most of a piece where pieces already go: walked already.
            runs.retain(|r| {
                let near = |q: &P| {
                    let (i, j) = key(q);
                    (-1..=1).any(|a| (-1..=1).any(|b| seen.contains(&(i + a, j + b))))
                };
                r.iter().filter(|q| near(q)).count() * 5 < r.len() * 4
            });
            for r in &runs {
                for q in r {
                    seen.insert(key(q));
                }
            }
            // Pieces whose ends are within ten times the tolerance are one cut (the
            // tolerance times 10.0): the tool goes on, without lifting.
            let close = |a: &P, b: &P| (a[0] - b[0]).hypot(a[1] - b[1]) <= self.join;
            let mut chains: Vec<Vec<P>> = Vec::new();
            while let Some(mut chain) = runs.pop() {
                loop {
                    // Empty runs were dropped before chaining, and chains only grow, so none is empty.
                    let end = *chain.last().unwrap();
                    let Some((k, flip)) = runs.iter().enumerate().find_map(|(k, r)| {
                        if close(&end, &r[0]) {
                            Some((k, false))
                        } else if close(&end, r.last().unwrap()) {
                            Some((k, true))
                        } else {
                            None
                        }
                    }) else {
                        let start = chain[0];
                        match runs.iter().position(|r| close(&start, r.last().unwrap()) || close(&start, &r[0])) {
                            Some(k) => {
                                let mut r = runs.swap_remove(k);
                                if close(&start, &r[0]) {
                                    r.reverse();
                                }
                                r.extend(chain);
                                chain = r;
                                continue;
                            }
                            None => break,
                        }
                    };
                    let mut r = runs.swap_remove(k);
                    if flip {
                        r.reverse();
                    }
                    chain.extend(r);
                }
                chains.push(chain);
            }
            walks.push((chains, None));
        }
        walks
    }

    /// The rings at each pass depth, then at the full depth where the tool can't reach the middle.
    fn cut_rings(&self, e: &mut Emit, plan: RingPasses, walks: &mut [Walk]) {
        let last_depth = plan.depths.len().saturating_sub(1);
        for (n, depth) in plan.depths.into_iter().enumerate() {
            let step = if n < plan.passes { plan.clearing } else { plan.usual };
            let z = -(self.op.start_depth + depth);
            let first = self.offset_at(depth) + self.op.allowance;
            // Every ring of this pass, by level, then each kept with the outline ring it lies in.
            let mut levels = self.ring_levels(first, step, n >= plan.passes);
            let mut outlines = self.roots(first);
            // The first level's other rings go round holes in the shapes (a letter's inside): cut
            // with the outline they lie in, last before it.
            if let Some(found) = levels.first_mut() {
                found.retain(|r| !outlines.iter().any(|o| o.len() == r.len() && o[0] == r[0]));
            }
            let pass = RingPass { z, step, first, capped_full: plan.capped && n == last_depth };
            while !outlines.is_empty() {
                let outline = outlines.swap_remove(nearest_ring(e, &outlines));
                let group = with_rings_inside(outline, &mut levels);
                let inner = group.len() - 1;
                let mut started = false;
                for (g, ring) in group.into_iter().enumerate() {
                    self.cut_ring(e, ring, &pass, started, (g == inner).then_some(&mut *walks));
                    started = true;
                }
                e.retract();
            }
        }
    }

    /// Every ring of one pass, by level from `first` inwards, a `step` apart. `at_full`: past
    /// the whole pass depths, at the full depth itself.
    fn ring_levels(&self, first: f64, step: f64, at_full: bool) -> Vec<Vec<Vec<P>>> {
        let mut levels: Vec<Vec<Vec<P>>> = Vec::new();
        // At the flat depth with a clearing tool, which clears the flat itself: past the first
        // ring, rings only below the first ring's level and the clearing tool's radius, and only
        // where that tool can't get in, the middle line nearer than that (the
        // limit is L + the clearing tool's radius), as for an end mill.
        let clearing_limit = self.op.last_clearance().filter(|_| at_full && self.op.flat_depth > 0.0).map(|ct| first + ct.dia / 2.0);
        let reached = clearing_limit.map(|limit| middle_reach(self.field, first + step, limit));
        let mut level = first;
        loop {
            let found: Vec<Vec<P>> = match (clearing_limit, &reached) {
                (Some(limit), Some(reached)) if level > first => {
                    if level >= limit {
                        break;
                    }
                    let mut band = self.field.clone();
                    for (i, v) in band.d.iter_mut().enumerate() {
                        *v = (*v - level as f32).min(limit as f32 - reached[i]);
                    }
                    band.contours(0.0).into_iter().filter(|l| l.len() >= 3).collect()
                }
                _ => self.field.contours(level).into_iter().filter(|l| l.len() >= 3).collect(),
            };
            if found.is_empty() && clearing_limit.is_none() {
                break;
            }
            // Specks the grid leaves where a level just touches the middle (a ring shorter than
            // two steps round): the ring a step further out covers them. Burin's choice, as for
            // pockets; exact offsets don't make them.
            let found: Vec<Vec<P>> =
                if level > first { found.into_iter().filter(|r| ring_length(r) >= 2.0 * step).collect() } else { found };
            levels.push(found);
            level += step;
        }
        levels
    }

    /// One ring, from the place on it nearest the tool, going on at depth
    /// from the ring before when it is within a step. `walks`: for an outline's ring, the walks
    /// along the middle line, whose pieces that reach the ring it takes in at the full depth.
    fn cut_ring(&self, e: &mut Emit, ring: Vec<P>, pass: &RingPass, started: bool, walks: Option<&mut [Walk]>) {
        let (z, step) = (pass.z, pass.step);
        let last = e.last();
        let far = |q: &P| (q[0] - last[0]).hypot(q[1] - last[1]);
        let pts = from_nearest_place(oriented(ring, self.op.climb), last);
        // Also on, at depth, when the straight way stays in the flat, where the V's sides
        // can't reach an outline: the way goes on when it crosses no
        // ring; in a flat everything the way crosses is cleared to
        // that depth anyway. Not with a clearing tool: the person's plates then lift between
        // their rings (26 traces saved).
        if started
            && (last[2] - z).abs() < crate::geom::SAME
            && (far(&pts[0]) <= step * RING_LINK_STEPS + self.field.cell * 0.1
                || (pass.capped_full && self.op.clearance_tool.is_none() && self.in_flat([last[0], last[1]], pts[0], pass.first)))
        {
            e.feed(pts[0][0], pts[0][1], z);
        } else {
            e.go_to(pts[0][0], pts[0][1], z);
        }
        // At the full depth, the outline's ring takes in the walk's pieces that reach it
        // (out along the middle line into a corner and back), going on without lifting:
        // the ring and corner pieces come as one cut.
        let spliced = match walks {
            Some(walks) if pass.capped_full => self.pieces_reaching(&pts, walks),
            _ => Vec::new(),
        };
        if spliced.is_empty() {
            walk(e, &pts, true, z, self.op, None, None);
        } else {
            self.walk_with_pieces(e, &pts, &spliced, z);
        }
    }

    /// Whether the straight way from `a` to `b` stays in the flat, no nearer the outline than
    /// the pass's first ring.
    fn in_flat(&self, a: P, b: P, first: f64) -> bool {
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        let n = (len / (self.field.cell * 0.5)).ceil().max(1.0) as usize;
        (0..=n).all(|i| {
            let t = i as f64 / n as f64;
            self.field.sample(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t) >= first - self.field.cell * 0.5
        })
    }

    /// The walks' pieces with both ends on the ring, taken out of the walks, in their order along
    /// the ring: the ring's piece each leaves from, how far along it, the foot there, and the piece.
    fn pieces_reaching(&self, pts: &[P], walks: &mut [Walk]) -> Vec<(usize, f64, P, Vec<P>)> {
        // The ring's piece nearest a point, how far along it, the foot and the distance.
        let near_ring = |q: &P| {
            (0..pts.len())
                .map(|k| {
                    let (a, b) = (pts[k], pts[(k + 1) % pts.len()]);
                    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                    let t = (((q[0] - a[0]) * dx + (q[1] - a[1]) * dy) / (dx * dx + dy * dy).max(1e-18)).clamp(0.0, 1.0);
                    let f = [a[0] + dx * t, a[1] + dy * t];
                    (k, t, f, (f[0] - q[0]).hypot(f[1] - q[1]))
                })
                .min_by(|a, b| a.3.total_cmp(&b.3))
                .filter(|x| x.3 <= self.join)
        };
        let mut taken = Vec::new();
        for (chains, _) in walks.iter_mut() {
            let mut k = 0;
            while k < chains.len() {
                let c = &chains[k];
                // Chains are never empty (see above).
                match (near_ring(&c[0]), near_ring(c.last().unwrap())) {
                    (Some((at, t, f, _)), Some(_)) if c.len() >= 2 => taken.push((at, t, f, chains.swap_remove(k))),
                    _ => k += 1,
                }
            }
        }
        taken.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        taken
    }

    /// Round the ring at `z`, leaving it at each piece's foot to walk the piece at its own
    /// depths and come back.
    fn walk_with_pieces(&self, e: &mut Emit, pts: &[P], spliced: &[(usize, f64, P, Vec<P>)], z: f64) {
        let mut next = 0;
        for k in 0..=pts.len() {
            let q = pts[k % pts.len()];
            e.feed(q[0], q[1], z);
            if k == pts.len() {
                break;
            }
            while next < spliced.len() && spliced[next].0 == k {
                let (_, _, foot, run) = &spliced[next];
                e.feed(foot[0], foot[1], z);
                for r in run {
                    e.feed(r[0], r[1], self.walk_z(r));
                }
                e.feed(foot[0], foot[1], z);
                next += 1;
            }
        }
    }

    /// What is left of the walks, cut outline by outline.
    fn cut_walks(&self, e: &mut Emit, walks: Vec<Walk>) {
        // What is left of the walk, outline by outline.
        for (mut chains, plunge) in walks {
            if let Some(c) = plunge {
                e.go_to(c[0], c[1], self.walk_z(&c));
                e.retract();
                continue;
            }
            if chains.is_empty() {
                continue;
            }
            // From the piece nearest the tool, then each nearest the last.
            while !chains.is_empty() {
                let l = e.last();
                let far = |q: &P| (q[0] - l[0]).hypot(q[1] - l[1]);
                let (k, flip) = chains
                    .iter()
                    .enumerate()
                    // The loop runs while `chains` isn't empty, and no chain is: there is a nearest end.
                    .flat_map(|(k, c)| [(k, false, far(&c[0])), (k, true, far(c.last().unwrap()))])
                    .min_by(|a, b| a.2.total_cmp(&b.2))
                    .map(|(k, f, _)| (k, f))
                    .unwrap();
                let mut run = chains.swap_remove(k);
                if flip {
                    run.reverse();
                }
                if l[2] < 0.0 && far(&run[0]) <= self.join {
                    e.join(run[0][0], run[0][1], self.walk_z(&run[0]));
                } else {
                    e.go_to(run[0][0], run[0][1], self.walk_z(&run[0]));
                }
                for q in run.iter().skip(1) {
                    e.feed(q[0], q[1], self.walk_z(q));
                }
            }
            e.retract();
        }
    }
}

/// One outline's walk along the middle line: its pieces, or the one plunge of a round hole.
type Walk = (Vec<Vec<P>>, Option<P>);

/// The depths a carving's rings are cut at: every whole pass depth (the first `passes` of
/// them, their rings a `clearing` step apart), then the full depth when the carving is `capped`
/// there (its rings a `usual` step apart).
struct RingPasses {
    depths: Vec<f64>,
    passes: usize,
    capped: bool,
    clearing: f64,
    usual: f64,
}

/// One depth's rings: their height, the step between them, the level of the first, and whether
/// this is the full depth of a carving capped there.
struct RingPass {
    z: f64,
    step: f64,
    first: f64,
    capped_full: bool,
}

/// Which of these rings is nearest the tool. There must be one.
fn nearest_ring(e: &Emit, rings: &[Vec<P>]) -> usize {
    let last = e.last();
    let near = |r: &Vec<P>| r.iter().map(|q| (q[0] - last[0]).hypot(q[1] - last[1])).fold(f64::MAX, f64::min);
    // The caller's loop runs while there are rings, so there is a nearest.
    (0..rings.len()).min_by(|a, b| near(&rings[*a]).total_cmp(&near(&rings[*b]))).unwrap()
}

/// The rings that lie inside an outline's ring, taken out of `levels`, from the inside out, then
/// the outline's ring itself.
fn with_rings_inside(outline: Vec<P>, levels: &mut [Vec<Vec<P>>]) -> Vec<Vec<P>> {
    let around = [Path::closed(outline.clone())];
    let mut group: Vec<Vec<P>> = Vec::new();
    for found in levels.iter_mut().rev() {
        let (inside, rest): (Vec<Vec<P>>, Vec<Vec<P>>) = found.drain(..).partition(|r| inside_even_odd(around.iter(), r[0]));
        *found = rest;
        group.extend(inside);
    }
    group.push(outline);
    group
}

/// The ring turned to start at the place on it nearest the tool, between its points if need be: its
/// points are a grid cell apart, so the nearest point can be further than the ring.
fn from_nearest_place(mut pts: Vec<P>, last: [f64; 3]) -> Vec<P> {
    let far = |q: &P| (q[0] - last[0]).hypot(q[1] - last[1]);
    let here = [last[0], last[1]];
    let (seg, foot) = (0..pts.len())
        .map(|k| {
            let (a, b) = (pts[k], pts[(k + 1) % pts.len()]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let t = (((here[0] - a[0]) * dx + (here[1] - a[1]) * dy) / (dx * dx + dy * dy).max(1e-18)).clamp(0.0, 1.0);
            (k, [a[0] + dx * t, a[1] + dy * t])
        })
        .min_by(|x, y| far(&x.1).total_cmp(&far(&y.1)))
        .unwrap_or((0, pts[0]));
    let n = pts.len();
    pts.rotate_left((seg + 1) % n);
    if (pts[pts.len() - 1][0] - foot[0]).hypot(pts[pts.len() - 1][1] - foot[1]) > crate::geom::SAME
        && (pts[0][0] - foot[0]).hypot(pts[0][1] - foot[1]) > crate::geom::SAME
    {
        pts.insert(0, foot);
    } else if (pts[0][0] - foot[0]).hypot(pts[0][1] - foot[1]) > crate::geom::SAME {
        pts.rotate_right(1);
    }
    pts
}

/// For each grid point between `from` and `limit` from the outline: how far from the outline the
/// middle line is, straight inwards from the outline through that point (the radius of the
/// middle-line edge it belongs to in the Voronoi diagram). The distance grows by as
/// much as one moves inwards until the middle line is reached, where it stops growing. Points
/// outside that band get `limit` or more when deeper in, `from` minus one when nearer the edge.
pub(super) fn middle_reach(field: &Field, from: f64, limit: f64) -> Vec<f32> {
    let (nx, cell) = (field.nx, field.cell);
    let mut out = vec![0f32; field.d.len()];
    for (i, o) in out.iter_mut().enumerate() {
        let v = field.d[i] as f64;
        if v >= limit {
            *o = v as f32;
            continue;
        }
        if v < from - 2.0 * cell {
            *o = (from - 1.0) as f32;
            continue;
        }
        let (x, y) = (field.x0 + (i % nx) as f64 * cell, field.y0 + (i / nx) as f64 * cell);
        let gx = field.sample(x + cell, y) - field.sample(x - cell, y);
        let gy = field.sample(x, y + cell) - field.sample(x, y - cell);
        let len = gx.hypot(gy);
        if len < crate::geom::SAME {
            *o = v as f32;
            continue;
        }
        let (ux, uy) = (gx / len, gy / len);
        let tol = 0.35 * cell;
        let mut t = 0.0;
        let step = cell * 0.5;
        while v + t < limit {
            let next = field.sample(x + ux * (t + step), y + uy * (t + step));
            if next < v + t + step - tol {
                break;
            }
            t += step;
        }
        *o = (v + t) as f32;
    }
    out
}

/// Straight cutting lines across the model, back and forth.
/// Machines the 3D model: raster rows or rings, in levels when roughing.
/// Marks cells within `reach` cells of a marked one (a square around each), row then column.
pub(super) fn grow_marks(mark: &[bool], nx: usize, ny: usize, reach: usize) -> Vec<bool> {
    let spread = |line: &[bool]| -> Vec<bool> {
        let n = line.len();
        let mut count = vec![0usize; n + 1];
        for i in 0..n {
            count[i + 1] = count[i] + usize::from(line[i]);
        }
        (0..n).map(|i| count[(i + reach + 1).min(n)] > count[i.saturating_sub(reach)]).collect()
    };
    let mut rows = vec![false; nx * ny];
    for y in 0..ny {
        rows[y * nx..(y + 1) * nx].copy_from_slice(&spread(&mark[y * nx..(y + 1) * nx]));
    }
    let mut out = vec![false; nx * ny];
    for x in 0..nx {
        let column: Vec<bool> = (0..ny).map(|y| rows[y * nx + x]).collect();
        for (y, v) in spread(&column).into_iter().enumerate() {
            out[y * nx + x] = v;
        }
    }
    out
}
