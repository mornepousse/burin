//! Tests of the cutting paths.
//! One file per subject; here, what several of them share.

use super::*;
use burin_geometry::geom::{circle, rect};

mod adaptive;
mod adaptive_helix;
mod drilling;
mod in_material;
mod leads;
mod machine_file;
mod order;
mod passes;
mod pocket_raster;
mod pocket_rest;
mod pocket_rings;
mod pocket_strokes;
mod profile;
mod ramps;
mod safety;
mod smaller_toolpaths;
mod starts;
mod tabs;
mod three_d;
mod time_and_rates;
mod units;
mod vcarve;
mod vcarve_flat;

const M: Machine = Machine::new(0.2, [0.0, 0.0, 0.8], 0.2);
const J: JobSize = JobSize::new(10.0, 10.0, 0.5);
/// As `J`, wide enough for the shapes drawn in millimetres: shapes outside the material are left out.
const SHEET: JobSize = JobSize::new(2000.0, 2000.0, 0.5);
/// Material thick enough for a carving never to reach its bottom, and wide enough for any shape.
const THICK: JobSize = JobSize::new(1000.0, 1000.0, 50.0);

/// What a toolpath is checked against: its machine, its tool, how far below the top of the
/// material it may cut, and whether its heights follow a 3D model (fast moves then come down to
/// a gap above the model, which can be below the top of the material).
struct Limits<'a> {
    m: Machine,
    tool: &'a Tool,
    deepest: f64,
    on_model: bool,
}

/// The shapes of tests/reference/, by their factor: 1 in millimetres on a 120 by 80 sheet.
struct Shapes(f64);

impl Shapes {
    fn scaled(&self, pts: Vec<P>) -> Vec<P> {
        pts.into_iter().map(|p| [p[0] * self.0, p[1] * self.0]).collect()
    }
    fn outline(&self) -> Path {
        Path::closed(self.scaled(rect([60.0, 40.0], 90.0, 56.0, 8.0)))
    }
    fn blob(&self) -> Path {
        let at = |k: usize| k as f64 / 240.0 * std::f64::consts::TAU;
        let wavy = (0..240).map(|k| (at(k), 12.0 + 2.5 * (5.0 * at(k)).sin())).map(|(a, r)| [42.0 + r * a.cos(), 40.0 + r * a.sin()]);
        Path::closed(self.scaled(wavy.collect()))
    }
    fn hole(&self) -> Path {
        Path::closed(self.scaled(circle([82.0, 50.0], 7.0)))
    }
    fn slot(&self) -> Path {
        Path::closed(self.scaled(rect([80.0, 26.0], 30.0, 6.0, 0.0)))
    }
    fn five_sides(&self) -> Path {
        Path::closed(self.scaled(burin_geometry::geom::polygon([84.0, 44.0], 13.0, 5)))
    }
    fn star(&self) -> Path {
        Path::closed(self.scaled(burin_geometry::geom::star([40.0, 40.0], 16.0, 7.0, 5)))
    }
    fn wave(&self) -> Path {
        Path::open(self.scaled((0..=24).map(|k| [20.0 + 3.5 * k as f64, 62.0 + 7.0 * (k as f64 / 4.0).sin()]).collect()))
    }
    fn straight(&self) -> Path {
        Path::open(self.scaled(vec![[18.0, 14.0], [70.0, 14.0], [104.0, 22.0]]))
    }
    fn spots(&self) -> Vec<Path> {
        [[20.0, 20.0], [100.0, 20.0], [100.0, 60.0], [20.0, 60.0], [60.0, 40.0]]
            .iter()
            .map(|c| Path::closed(self.scaled(circle(*c, 2.0))))
            .collect()
    }
    fn plate(&self) -> Vec<Path> {
        vec![self.outline(), self.blob(), self.hole(), self.slot()]
    }
}

/// One invented job: its name, machine, material, 3D model and toolpaths.
struct InventedJob {
    name: &'static str,
    machine: Machine,
    size: JobSize,
    model: Option<Grid>,
    ops: Vec<Op>,
}

fn op(kind: OpKind, paths: Vec<Path>) -> Op {
    blank_op(kind, "t".into(), tool("End Mill (0.25 inch)"), 0.5, paths)
}

fn tool(label: &str) -> Tool {
    default_tools().into_iter().find(|t| t.label() == label).unwrap()
}

fn cuts(moves: &[Move]) -> Vec<[f64; 3]> {
    moves.iter().filter(|m| !m.rapid).map(|m| m.p).collect()
}

/// Straight-down cutting moves into material no pass has reached yet: plunges. Coming down
/// through the depth above, already cleared, doesn't count.
fn plunges(moves: &[Move]) -> usize {
    let mut deepest = 0.0f64;
    let mut count = 0;
    for w in moves.windows(2) {
        let straight_down = !w[1].rapid && w[1].p[2] < w[0].p[2] - 1e-9 && (w[1].p[0] - w[0].p[0]).hypot(w[1].p[1] - w[0].p[1]) < 1e-9;
        if straight_down && w[1].p[2] < deepest - 1e-9 {
            count += 1;
        }
        if !w[1].rapid {
            deepest = deepest.min(w[1].p[2]);
        }
    }
    count
}

fn ring_op() -> Op {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([5.0, 5.0], 4.0, 4.0, 0.0))]);
    o.tool.pass_depth = 10.0;
    o.side = Side::On;
    o
}

fn lead_op(side: Side) -> Op {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([5.0, 5.0], 4.0, 4.0, 0.0))]);
    o.tool.pass_depth = 10.0;
    o.cut_depth = 0.25;
    o.side = side;
    o.lead = true;
    o.lead_distance = 0.5;
    o.start_at = StartAt::Near(1);
    o
}

fn squares(centres: &[[f64; 2]]) -> Vec<Path> {
    centres.iter().map(|c| Path::closed(rect(*c, 0.5, 0.5, 0.0))).collect()
}

/// The spots a pocket's cut leaves behind, that a tool of this size could have reached.
fn left_in(o: &Op, moves: &[Move]) -> Vec<P> {
    let field = Field::build_to(&o.paths, o.tool.dia, 900, o.tool.dia / 64.0).unwrap();
    let (lo, hi) = bbox(&o.paths).unwrap();
    let r = o.tool.dia / 2.0;
    let cuts: Vec<P> = {
        let mut out = Vec::new();
        for w in moves.windows(2).filter(|w| !w[1].rapid) {
            let (a, b) = (w[0].p, w[1].p);
            let n = (((b[0] - a[0]).hypot(b[1] - a[1]) / (r / 8.0)).ceil() as usize).max(1);
            out.extend((0..=n).map(|k| {
                let t = k as f64 / n as f64;
                [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
            }));
        }
        out
    };
    let mut left = Vec::new();
    let step = r / 5.0;
    let mut y = lo[1];
    while y <= hi[1] {
        let mut x = lo[0];
        while x <= hi[0] {
            let inside = field.sample(x, y);
            // Reachable: a place the tool fits is within its radius.
            let fits = inside >= r
                || (0..24).any(|k| {
                    let a = k as f64 / 24.0 * std::f64::consts::TAU;
                    [0.5, 0.9].iter().any(|f: &f64| field.sample(x + a.cos() * r * f, y + a.sin() * r * f) >= r)
                });
            if inside > step && fits && !cuts.iter().any(|c| (c[0] - x).hypot(c[1] - y) <= r + step) {
                left.push([x, y]);
            }
            x += step;
        }
        y += step;
    }
    left
}

fn pocket_of(paths: Vec<Path>, dia: f64, stepover: f64) -> Op {
    let mut o = op(OpKind::Pocket, paths);
    o.tool.dia = dia;
    o.tool.stepover = stepover;
    o.tool.pass_depth = 100.0;
    o.cut_depth = 1.0;
    o
}

/// Everything wrong with these moves, in words; nothing when they are safe to run:
/// - they leave from the home position and end back at it, the tool lifted before the way back;
/// - every number is finite;
/// - a fast move stays at the safe height or above, or else goes straight up or straight down;
/// - a fast move down stops above what it cuts next, and above the material unless the heights
///   follow a model;
/// - no cut goes deeper than allowed;
/// - every cut has a rate above zero.
fn faults(moves: &[Move], l: &Limits) -> Vec<String> {
    let tol = 1e-6;
    let safe = l.m.safe_z();
    let mut out = Vec::new();
    let at_home = |m: &Move| m.rapid && m.p == l.m.home();
    if moves.len() < 3 || !at_home(&moves[0]) || !at_home(&moves[moves.len() - 1]) {
        out.push("does not leave from the home position and end at it".to_string());
        return out;
    }
    if l.m.home()[2] < safe - tol || moves[moves.len() - 2].p[2] < safe - tol {
        out.push(format!("goes back home from {:?}, below the safe height", moves[moves.len() - 2].p));
    }
    for (i, w) in moves.windows(2).enumerate() {
        let (a, b) = (w[0].p, w[1].p);
        if !b.iter().all(|v| v.is_finite()) {
            out.push(format!("move {}: {b:?} is not a place", i + 1));
            continue;
        }
        let across = (b[0] - a[0]).hypot(b[1] - a[1]);
        if w[1].rapid {
            if (a[2] < safe - tol || b[2] < safe - tol) && across > tol {
                out.push(format!("move {}: fast from {a:?} to {b:?}, sideways below the safe height", i + 1));
            }
            if b[2] < safe - tol && b[2] < a[2] {
                let next = moves.get(i + 2).filter(|n| !n.rapid);
                if next.is_none_or(|n| n.p[2] > b[2] + tol) {
                    out.push(format!("move {}: fast down to {b:?} with no cut going on down from there", i + 1));
                }
                if !l.on_model && b[2] < -tol {
                    out.push(format!("move {}: fast down to {b:?}, into the material", i + 1));
                }
            }
        } else {
            if b[2] < -l.deepest - tol {
                out.push(format!("move {}: cuts at {b:?}, deeper than {}", i + 1, l.deepest));
            }
            let rate = move_rate(l.tool, a, b, None);
            if !(rate.is_finite() && rate > 0.0) {
                out.push(format!("move {}: cut at a rate of {rate}", i + 1));
            }
        }
    }
    out
}

/// How far below the material's top this toolpath goes when the material never stops it.
fn deepest_cut(op: &Op) -> f64 {
    deepest_cut_in(op, f64::INFINITY)
}

/// How deep a toolpath may go below the top of the material: the depth asked for; through the
/// whole material when it follows a model; and for a V-carve, as deep as the widest place of its
/// shapes asks of the bit, held by the flat depth, a ball's radius and the material.
fn deepest_allowed(o: &Op, job: &JobSize) -> f64 {
    match o.kind {
        OpKind::Rough3D | OpKind::Finish3D => job.thickness(),
        _ if o.project => job.thickness(),
        OpKind::VCarve => carve_depth(o, job.thickness()),
        OpKind::Moulding => o.cut_depth,
        _ => deepest_cut(o),
    }
}

/// Makes the toolpath and returns it with everything wrong with it.
fn made_and_checked(o: &Op, m: Machine, job: &JobSize, model: Option<&Grid>) -> (Vec<Move>, Vec<String>) {
    let moves = generate(o, m, job, model).unwrap_or_else(|why| panic!("{}: not made: {why}", o.name));
    let limits = Limits { m, tool: &o.tool, deepest: deepest_allowed(o, job), on_model: model.is_some() };
    let found = faults(&moves, &limits);
    (moves, found)
}

/// The toolpath, which must be safe to run.
fn safe(o: &Op) -> Vec<Move> {
    let (moves, found) = made_and_checked(o, M, &SHEET, None);
    assert!(found.is_empty(), "{} faults, the first: {}", found.len(), found[0]);
    moves
}

/// The stretches of cutting between fast moves, as points.
fn runs(moves: &[Move]) -> Vec<Vec<[f64; 3]>> {
    moves.split(|m| m.rapid).filter(|run| !run.is_empty()).map(|run| run.iter().map(|m| m.p).collect()).collect()
}

/// The field an adaptive pocket of these shapes is worked out on, as `pocket_set` builds it.
fn pocket_field(o: &Op) -> Field {
    Field::build_to(&o.paths, o.tool.dia, 900, o.tool.dia / 64.0).unwrap()
}

/// The walls an adaptive pocket keeps off and how much nearer them a cut may come, as `pocket_set`
/// gives them.
fn walls_of(o: &Op) -> (&[Path], f64) {
    (&o.paths, toolpath_tolerance(o) * ADAPTIVE_WALL_SHARE)
}

/// How far a cut in the material comes short of keeping the tool's middle `clear` from every wall
/// and island of `shapes`, at its worst place: measured on the shapes themselves, all along the
/// move. Nothing for a fast move and for a cut above the material.
fn wall_shortfall(a: [f64; 3], b: &Move, shapes: &[Path], clear: f64) -> f64 {
    if b.rapid || a[2].min(b.p[2]) > -1e-9 {
        return 0.0;
    }
    let room = |q: P| {
        let d = shapes.iter().filter(|s| s.closed).map(|s| distance_to_path(q, s)).fold(f64::MAX, f64::min);
        if burin_geometry::geom::inside_even_odd(shapes, q) {
            d
        } else {
            -d
        }
    };
    let n = (((b.p[0] - a[0]).hypot(b.p[1] - a[1]) / (clear / 64.0)).ceil() as usize).clamp(1, 4000);
    (0..=n)
        .map(|k| {
            let t = k as f64 / n as f64;
            clear - room([a[0] + (b.p[0] - a[0]) * t, a[1] + (b.p[1] - a[1]) * t])
        })
        .fold(0.0, f64::max)
}

/// An adaptive pocket of these shapes coming down in a helix, in inches or in millimetres. The
/// shapes are given for a tool 1 across; `leave` is the allowance, as a share of the tool's size.
fn helix_pocket(metric: bool, leave: f64, shapes: &[Vec<P>]) -> Op {
    let t = tool_near(ToolKind::EndMill, if metric { 6.0 } else { 0.25 }, metric);
    let d = t.dia;
    let sized = shapes.iter().map(|s| Path::closed(s.iter().map(|p| [p[0] * d, p[1] * d]).collect())).collect();
    let mut o = blank_op(OpKind::Pocket, "t".into(), t, d, sized);
    (o.adaptive, o.ramp, o.tool.pass_depth, o.allowance) = (true, true, d / 2.0, leave * d);
    o
}

/// The tool of this kind nearest this diameter, among those of this unit.
fn tool_near(kind: ToolKind, dia: f64, metric: bool) -> Tool {
    let off = |t: &Tool| (t.dia - dia).abs();
    let all = default_tools();
    // No engraving tool comes in millimetres: the inch one is converted.
    let own_unit = all.iter().any(|t| t.kind == kind && t.metric == metric);
    all.into_iter()
        .filter(|t| t.kind == kind && (t.metric == metric || !own_unit))
        .map(|t| t.in_units(metric))
        .min_by(|a, b| off(a).total_cmp(&off(b)))
        .expect("a tool of this kind")
}

fn make(kind: OpKind, name: &str, tool: Tool, depth: f64, paths: Vec<Path>, change: impl Fn(&mut Op)) -> Op {
    let mut op = blank_op(kind, name.into(), tool, depth, paths);
    change(&mut op);
    op
}

/// The same toolpaths as the jobs of tests/reference/, whose machine files are kept: every way
/// of cutting an outline, a pocket, a hole, a carving, a stroke and a 3D model, and a job in inches.
fn invented_jobs() -> Vec<InventedJob> {
    let machine = Machine::new(5.0, [0.0, 0.0, 20.0], 2.0);
    let small = || JobSize::new(120.0, 80.0, 12.0);
    let s = Shapes(1.0);
    let mill = || tool_near(ToolKind::EndMill, 3.0, true);
    let big = || tool_near(ToolKind::EndMill, 6.0, true);
    let thin = || tool_near(ToolKind::EndMill, 2.0, true);
    let vee = || tool_near(ToolKind::VBit, 12.0, true);
    let point = || tool_near(ToolKind::Engraving, 0.5, true);
    let ball = || tool_near(ToolKind::BallNose, 6.0, true);
    let round = |c: P, r: f64| vec![Path::closed(circle(c, r))];
    let profiles = vec![
        make(OpKind::Profile, "Outside, tabs and round leads", mill(), 12.0, vec![s.outline()], |o| {
            (o.tabs, o.tab_length, o.tab_thickness, o.tab_count) = (true, 6.0, 2.0, 4);
            (o.lead, o.lead_distance, o.lead_out, o.lead_circular, o.lead_radius) = (true, 4.0, true, true, 3.0);
        }),
        make(OpKind::Profile, "Inside, smooth ramp", mill(), 6.0, vec![s.hole(), s.slot()], |o| {
            (o.side, o.ramp, o.ramp_distance) = (Side::Inside, true, 8.0)
        }),
        make(OpKind::Profile, "Spiral ramp, the other way round", mill(), 6.0, vec![s.blob()], |o| {
            (o.ramp, o.ramp_kind, o.ramp_distance, o.climb) = (true, RampKind::Spiral, 0.0, false)
        }),
        make(OpKind::Profile, "Zig-zag ramp, straight lead", mill(), 6.0, vec![s.five_sides()], |o| {
            (o.ramp, o.ramp_kind, o.ramp_distance, o.lead, o.lead_distance) = (true, RampKind::ZigZag, 6.0, true, 3.0)
        }),
        make(OpKind::Profile, "Last pass, square corners", mill(), 6.0, vec![s.star()], |o| {
            (o.last_pass, o.last_allowance, o.sharp_corners) = (true, 0.4, true)
        }),
        make(OpKind::Profile, "Open lines", mill(), 4.0, vec![s.wave(), s.straight()], |o| o.side = Side::On),
        make(OpKind::Profile, "Open lines, there and back", mill(), 4.0, vec![s.wave(), s.straight()], |o| {
            (o.side, o.zigzag_open, o.start_depth) = (Side::On, true, 1.0)
        }),
    ];
    let pockets = vec![
        make(OpKind::Pocket, "Rings", mill(), 5.0, s.plate(), |_| {}),
        make(OpKind::Pocket, "Rings, ramp, a lift each depth", mill(), 5.0, vec![s.blob(), s.slot()], |o| {
            (o.ramp, o.ramp_distance, o.fewer_lifts) = (true, 6.0, false)
        }),
        make(OpKind::Pocket, "Rows at an angle", mill(), 3.0, s.plate(), |o| (o.raster, o.raster_angle) = (true, 30.0)),
        make(OpKind::Pocket, "Rows both ways, outline first", mill(), 3.0, vec![s.five_sides()], |o| {
            (o.raster, o.raster_second, o.profile_pass) = (true, true, ProfilePass::First)
        }),
        make(OpKind::Pocket, "Adaptive", mill(), 3.0, vec![s.star()], |o| (o.adaptive, o.ramp, o.ramp_distance) = (true, true, 5.0)),
        make(OpKind::Pocket, "Star [Clear]", big(), 5.0, vec![s.outline(), s.star()], |_| {}),
        make(OpKind::Pocket, "Star", mill(), 5.0, vec![s.outline(), s.star()], |o| (o.rest_only, o.clearance_tool) = (true, Some(big()))),
    ];
    let holes = vec![
        make(OpKind::Drill, "Drilled in pecks", tool_near(ToolKind::Drill, 6.0, true), 12.0, s.spots(), |o| {
            (o.peck, o.dwell, o.retract_gap) = (true, 0.5, 1.0)
        }),
        make(OpKind::Drill, "Drilled in one go", tool_near(ToolKind::Drill, 6.0, true), 4.0, vec![s.hole()], |_| {}),
        make(OpKind::Thread, "Thread in a hole", thin(), 8.0, round([40.0, 40.0], 5.0), |o| (o.thread_pitch, o.thread_passes) = (1.5, 2)),
        make(OpKind::Thread, "Left-hand thread round a post", thin(), 6.0, round([84.0, 40.0], 6.0), |o| {
            (o.thread_pitch, o.thread_passes, o.thread_inside, o.thread_left) = (1.0, 3, false, true)
        }),
    ];
    let carving = vec![
        make(OpKind::VCarve, "V-carve", vee(), 6.0, vec![s.star(), s.slot()], |_| {}),
        make(OpKind::VCarve, "V-carve, flat bottom", vee(), 6.0, vec![s.five_sides()], |o| o.flat_depth = 2.0),
        make(OpKind::VCarve, "V-carve with an end mill", thin(), 6.0, vec![s.blob()], |o| (o.flat_depth, o.clear_flat) = (2.0, true)),
        make(OpKind::Prism, "Prism", vee(), 8.0, vec![s.hole()], |_| {}),
        make(OpKind::Chamfer, "Chamfer", vee(), 3.0, vec![s.outline(), s.hole()], |o| (o.chamfer_width, o.chamfer_direction) = (2.0, true)),
        make(OpKind::Engrave, "Engraved lines", point(), 0.3, vec![s.wave(), s.straight()], |o| o.side = Side::On),
        make(OpKind::Engrave, "Engraved, hatched both ways", point(), 0.3, vec![s.slot()], |o| {
            (o.fill, o.hatch, o.cross_hatch, o.stepover) = (true, true, true, 0.8)
        }),
    ];
    let strokes = vec![
        make(OpKind::Flute, "Flutes", ball(), 3.0, vec![s.wave(), s.straight()], |_| {}),
        make(OpKind::Flute, "Flutes, ramp at the start only", ball(), 3.0, vec![s.straight()], |o| {
            (o.flute_ends, o.flute_ramp) = (FluteEnds::Start, 30.0)
        }),
        make(OpKind::Texture, "Texture", ball(), 1.5, vec![s.five_sides()], |o| {
            (o.tex_cut, o.tex_length, o.stepover) = ([0.8, 1.5], [6.0, 12.0], 4.0)
        }),
        make(
            OpKind::Moulding,
            "Moulding",
            tool_near(ToolKind::BallNose, 3.0, true),
            4.0,
            vec![s.wave(), Path::open(vec![[0.0, 0.0], [5.0, 3.0], [10.0, 0.0]])],
            |o| o.stepover = 1.0,
        ),
    ];
    let half = Shapes(0.5);
    let ball3 = || tool_near(ToolKind::BallNose, 3.0, true);
    let relief = vec![
        make(OpKind::Rough3D, "Roughing by levels", mill(), 2.0, Vec::new(), |o| (o.z_level, o.boundary) = (true, Boundary::Material)),
        make(OpKind::Rough3D, "Roughing by levels, rows, each region to the bottom", mill(), 2.0, Vec::new(), |o| {
            (o.z_level, o.depth_first, o.boundary, o.raster) = (true, true, Boundary::Material, true)
        }),
        make(OpKind::Rough3D, "Roughing along the surface", mill(), 2.0, Vec::new(), |o| {
            (o.z_level, o.boundary) = (false, Boundary::Material)
        }),
        make(OpKind::Finish3D, "Finishing in rows", ball3(), 2.0, Vec::new(), |o| {
            (o.raster, o.boundary, o.stepover) = (true, Boundary::Material, 0.8)
        }),
        make(OpKind::Finish3D, "Finishing in rings, inside a shape", ball3(), 2.0, vec![half.outline()], |o| {
            (o.raster, o.boundary, o.stepover) = (false, Boundary::Model, 0.8)
        }),
        make(OpKind::Profile, "Outline following the model", mill(), 1.0, vec![half.outline()], |o| o.project = true),
    ];
    // Two rounded hills on a flat ground.
    let relief_size = JobSize::new(60.0, 40.0, 8.0);
    let mut hills = Grid::new(relief_size.width(), relief_size.height(), 3_000, 0.0);
    for j in 0..hills.ny {
        for i in 0..hills.nx {
            let (x, y) = (i as f64 * hills.cell, j as f64 * hills.cell);
            let hill = |[cx, cy, r, h]: [f64; 4]| h * (1.0 - ((x - cx).hypot(y - cy) / r).powi(2)).max(0.0).sqrt();
            hills.data[j * hills.nx + i] = hill([20.0, 18.0, 10.0, 2.0]).max(hill([40.0, 22.0, 7.0, 1.2])) as f32;
        }
    }
    let inch = Shapes(0.04);
    let inch_mill = || tool_near(ToolKind::EndMill, 0.125, false);
    let inches = vec![
        make(OpKind::Pocket, "Pocket", inch_mill(), 0.2, vec![inch.blob(), inch.slot()], |_| {}),
        make(OpKind::Drill, "Holes", tool_near(ToolKind::Drill, 0.25, false), 0.5, inch.spots(), |o| (o.peck, o.dwell) = (true, 0.25)),
        make(OpKind::VCarve, "V-carve", tool_near(ToolKind::VBit, 0.5, false), 0.25, vec![inch.five_sides()], |_| {}),
        make(OpKind::Chamfer, "Chamfer", tool_near(ToolKind::VBit, 0.5, false), 0.1, vec![inch.hole()], |o| o.chamfer_width = 0.06),
        make(OpKind::Profile, "Cut out", tool_near(ToolKind::EndMill, 0.25, false), 0.5, vec![inch.outline()], |o| {
            (o.tabs, o.tab_length, o.tab_thickness, o.tab_count) = (true, 0.3, 0.1, 3);
            (o.ramp, o.ramp_distance) = (true, 0.5);
        }),
        make(OpKind::Profile, "Round leads", inch_mill(), 0.1, vec![inch.outline()], |o| {
            (o.lead, o.lead_distance, o.lead_out, o.lead_circular, o.lead_radius) = (true, 0.5, true, true, 0.5)
        }),
    ];
    let inch_machine = Machine::new(0.2, [0.0, 0.0, 0.8], 0.08);
    vec![
        InventedJob { name: "profiles", machine, size: small(), model: None, ops: profiles },
        InventedJob { name: "pockets", machine, size: small(), model: None, ops: pockets },
        InventedJob { name: "holes", machine, size: small(), model: None, ops: holes },
        InventedJob { name: "carving", machine, size: small(), model: None, ops: carving },
        InventedJob { name: "strokes", machine, size: small(), model: None, ops: strokes },
        InventedJob { name: "relief", machine, size: relief_size, model: Some(hills), ops: relief },
        InventedJob { name: "inches", machine: inch_machine, size: JobSize::new(4.8, 3.2, 0.5), model: None, ops: inches },
    ]
}
