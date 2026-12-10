//! Tests of the cutting paths.

use super::*;
use crate::geom::{circle, rect};
use serde_json::Value;

const M: Machine = Machine::new(0.2, [0.0, 0.0, 0.8], 0.2);
const J: JobSize = JobSize::new(10.0, 10.0, 0.5);
/// Material thick enough for a carving never to reach its bottom.
const THICK: JobSize = JobSize::new(10.0, 10.0, 50.0);

/// The fields of a toolpath's settings that are lengths or places on the job, and nothing else.
const LENGTHS: [&str; 26] = [
    "passes",
    "ramp_angle_limit",
    "lead_radius",
    "overcut",
    "chamfer_width",
    "start_depth",
    "cut_depth",
    "allowance",
    "last_allowance",
    "tab_length",
    "tab_thickness",
    "thread_pitch",
    "thread_depth",
    "tab_spots",
    "ramp_distance",
    "lead_distance",
    "flat_depth",
    "last_thickness",
    "raster_allowance",
    "stepover",
    "retract_gap",
    "boundary_offset",
    "tex_cut",
    "tex_length",
    "gap",
    "paths",
];

/// What a toolpath is checked against: its machine, its tool, how far below the top of the
/// material it may cut, and whether its heights follow a 3D model (fast moves then come down to
/// a gap above the model, which can be below the top of the material).
struct Limits<'a> {
    m: Machine,
    tool: &'a Tool,
    deepest: f64,
    on_model: bool,
}

/// The shapes of tests/reference.rs, by their factor: 1 in millimetres on a 120 by 80 sheet.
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
        Path::closed(self.scaled(crate::geom::polygon([84.0, 44.0], 13.0, 5)))
    }
    fn star(&self) -> Path {
        Path::closed(self.scaled(crate::geom::star([40.0, 40.0], 16.0, 7.0, 5)))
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

fn flute_op(ends: FluteEnds) -> Op {
    let mut o = blank_op(OpKind::Flute, "t".into(), tool("Ball Nose (0.25 inch)"), 0.2, vec![Path::open(vec![[1.0, 5.0], [9.0, 5.0]])]);
    o.tool.pass_depth = 1.0;
    o.flute_ends = ends;
    o.flute_ramp = 50.0;
    o
}

fn chamfer_op() -> Op {
    let mut t = tool("End Mill (0.25 inch)");
    t.kind = ToolKind::VBit;
    t.angle = 90.0;
    t.dia = 1.0;
    t.pass_depth = 10.0;
    let mut o = blank_op(OpKind::Chamfer, "t".into(), t, 0.5, vec![Path::closed(rect([5.0, 5.0], 2.0, 2.0, 0.0))]);
    o.chamfer_width = 0.2;
    o
}

/// A V-bit set to carve, at a wide place and with no flat depth.
fn wide_carving(paths: Vec<Path>, dia: f64, angle: f64) -> Op {
    let mut o = op(OpKind::VCarve, paths);
    (o.tool.kind, o.tool.dia, o.tool.angle, o.tool.pass_depth, o.tool.clear_step) = (ToolKind::VBit, dia, angle, 2.0, 0.794);
    o.flat_depth = 0.0;
    o
}

/// The same carving with this flat depth asked for, in material it can't reach the bottom of.
fn with_flat_depth(o: &Op, flat: f64) -> Vec<Move> {
    let mut asked = o.clone();
    asked.flat_depth = flat;
    let moves = generate(&asked, M, &THICK.with_thickness(1e6), None).unwrap();
    assert_eq!(carve_held(&asked, &moves, 1e6), None, "a depth the person asked for is nothing to tell them");
    assert_eq!(
        carve_below_point(&asked, &moves).is_some(),
        flat > asked.tool.dia / 2.0 / (asked.tool.angle.to_radians() / 2.0).tan() + 1e-6
    );
    moves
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

fn run_gcode(text: &str) -> Vec<[f64; 3]> {
    let mut at = [0.0f64; 3];
    let mut mode = 0;
    let mut out = Vec::new();
    for line in text.lines().filter(|l| !l.starts_with('(') && !l.starts_with('M')) {
        let mut end = at;
        let (mut i, mut j) = (None, None);
        for word in line.split_whitespace() {
            let (letter, value) = word.split_at(1);
            let Ok(v) = value.parse::<f64>() else { continue };
            match letter {
                "G" if (0..=3).contains(&(v as i32)) => mode = v as i32,
                "X" => end[0] = v,
                "Y" => end[1] = v,
                "Z" => end[2] = v,
                "I" => i = Some(v),
                "J" => j = Some(v),
                _ => {}
            }
        }
        if mode >= 2 {
            let (ci, cj) = (i.expect("every arc names its centre"), j.expect("every arc names its centre"));
            let c = [at[0] + ci, at[1] + cj];
            let r = ci.hypot(cj);
            assert!(((end[0] - c[0]).hypot(end[1] - c[1]) - r).abs() < 0.002, "{line}: the arc ends on its circle");
            let (a0, a1) = ((at[1] - c[1]).atan2(at[0] - c[0]), (end[1] - c[1]).atan2(end[0] - c[0]));
            let mut sweep = a1 - a0;
            if mode == 3 && sweep < 0.0 {
                sweep += std::f64::consts::TAU;
            }
            if mode == 2 && sweep > 0.0 {
                sweep -= std::f64::consts::TAU;
            }
            for s in 1..=32 {
                let t = a0 + sweep * s as f64 / 32.0;
                out.push([c[0] + r * t.cos(), c[1] + r * t.sin(), end[2]]);
            }
        } else {
            out.push(end);
        }
        at = end;
    }
    out
}

fn profile_output(arcs: Option<f64>, origin: [f64; 2]) -> (String, Vec<Move>, Op) {
    let o = op(OpKind::Profile, vec![Path::closed(circle([5.0, 5.0], 1.2)), Path::closed(rect([2.0, 2.0], 1.0, 1.0, 0.0))]);
    let moves = generate(&o, M, &J, None).unwrap();
    let text = gcode(
        &[PostPath { name: "p", tool: &o.tool, moves: &moves, dwell: 0.0, steps: None, notes: "", slow: None }],
        &PostSettings {
            inches: true,
            job_metric: false,
            origin,
            z_shift: 0.0,
            scale: 1.0,
            arcs,
            blend: None,
            home: M.home(),
            spin_up: 0.0,
        },
    );
    (text, moves, o)
}

fn ring_op() -> Op {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([5.0, 5.0], 4.0, 4.0, 0.0))]);
    o.tool.pass_depth = 10.0;
    o.side = Side::On;
    o
}

fn first_cut(moves: &[Move]) -> Vec<[f64; 3]> {
    cuts(moves)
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

fn in_a_tab(p: &[f64; 3], o: &Op) -> bool {
    // Below the tab's top at a place that is meant to stay standing.
    p[2] < -(o.cut_depth - o.tab_thickness) - 1e-9
}

fn circle_at(c: P, r: f64) -> Path {
    Path::closed(circle(c, r))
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

/// A band bent round a corner, as a slot for a strip of lights is, wider at the bend.
fn bent_band(width: f64) -> Path {
    let w = width;
    Path::closed(vec![[0.0, 0.0], [40.0, 0.0], [40.0, 30.0], [40.0 - w, 30.0], [40.0 - w, w], [0.0, w]])
}

/// Small shapes scattered as drilled parts are: a block of them, then another far away.
fn scattered() -> Vec<Path> {
    let mut paths = Vec::new();
    for (cx, cy) in [(20.0, 20.0), (300.0, 40.0), (40.0, 300.0), (320.0, 310.0)] {
        for row in 0..4 {
            for col in 0..4 {
                paths.push(Path::closed(rect([cx + col as f64 * 12.0, cy + row as f64 * 12.0 + col as f64], 6.0, 6.0, 0.0)));
            }
        }
    }
    paths
}

fn rapid_travel(moves: &[Move]) -> f64 {
    moves.windows(2).filter(|w| w[1].rapid).map(|w| (w[1].p[0] - w[0].p[0]).hypot(w[1].p[1] - w[0].p[1])).sum()
}

fn cut(p: [f64; 3]) -> Move {
    Move { p, rapid: false, join: false }
}

/// Settings with something in every field: no length at zero, no list empty, nothing left out
/// of the saved form.
fn op_with_every_field_set() -> Op {
    let mm = |label: &str| tool(label).in_units(true);
    let mut cutter = mm("End Mill (0.25 inch)");
    (cutter.flute_length, cutter.clear_step) = (22.0, 0.8);
    cutter.for_materials = vec![crate::cam::rates::MaterialRates {
        material: "oak".into(),
        machine: String::new(),
        feed: 900.0,
        plunge: 300.0,
        rpm: 16000.0,
        pass_depth: 2.5,
        stepover: 0.4,
    }];
    let mut o = blank_op(
        OpKind::Thread,
        "t".into(),
        cutter,
        7.0,
        vec![Path::closed(rect([10.0, 20.0], 30.0, 40.0, 0.0)), Path::open(vec![[1.5, 2.5], [3.5, 4.5]])],
    );
    o.passes = vec![1.25, 2.5, 7.0];
    (o.ramp_angle, o.ramp_angle_limit, o.lead_angle, o.lead_radius, o.lead_sweep, o.overcut) = (17.0, 31.0, 45.0, 3.25, 60.0, 0.75);
    (o.flute_ramp, o.chamfer_width, o.start_depth, o.allowance, o.last_allowance) = (30.0, 1.75, 0.5, 0.2, 0.1);
    (o.tab_length, o.tab_thickness, o.thread_pitch, o.thread_depth) = (6.0, 1.5, 1.5, 0.92);
    o.tab_spots = vec![[10.0, 35.0], [25.0, 20.0]];
    (o.ramp_distance, o.lead_distance, o.flat_depth, o.raster_angle, o.last_thickness, o.raster_allowance) =
        (12.0, 4.0, 3.0, 33.0, 0.4, 0.3);
    (o.stepover, o.retract_gap, o.dwell, o.boundary_offset, o.gap) = (2.2, 1.1, 0.5, 0.6, 0.05);
    (o.tex_cut, o.tex_length, o.tex_variation) = ([2.0, 4.0], [5.0, 10.0], 0.45);
    o.clearance_tool = Some(mm("End Mill (0.5 inch)"));
    o.more_clearance = vec![mm("End Mill (0.125 inch)"), tool("End Mill (0.25 inch)")];
    o.order_choices = Some(OrderChoices::default());
    o.selector = Some(VectorFilter { diameter: 8.0, tolerance: 0.1, layers: vec![2], ..VectorFilter::default() });
    o.photo = Some(crate::cam::photo::PhotoSource {
        file: "p".into(),
        at: [12.0, 24.0],
        size: [96.0, 72.0],
        angle: 15.0,
        contrast: 1.3,
        detail: 0.7,
        ..crate::cam::photo::PhotoSource::default()
    });
    o.source = vec![3, 4];
    o.notes = "n".into();
    o.formulas.cut_depth = "{thick}/2".into();
    (o.open_either_way, o.moulding_auto, o.merged, o.imported) = (true, true, true, true);
    o
}

/// The saved form of some settings, field by field.
fn fields(o: &Op) -> serde_json::Map<String, Value> {
    match serde_json::to_value(o).unwrap() {
        Value::Object(m) => m,
        _ => unreachable!("settings are saved as named fields"),
    }
}

/// `v` with every number in it multiplied by `k`.
fn every_number_times(v: &Value, k: f64) -> Value {
    match v {
        Value::Number(n) => Value::from(n.as_f64().unwrap() * k),
        Value::Array(a) => Value::Array(a.iter().map(|x| every_number_times(x, k)).collect()),
        Value::Object(m) => Value::Object(m.iter().map(|(name, x)| (name.clone(), every_number_times(x, k))).collect()),
        other => other.clone(),
    }
}

fn close(a: &Value, b: &Value, at: &str) {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
            assert!((x - y).abs() <= 1e-9 * x.abs().max(1.0), "{at}: {x} became {y}");
        }
        (Value::Array(x), Value::Array(y)) => {
            assert_eq!(x.len(), y.len(), "{at}");
            x.iter().zip(y).for_each(|(x, y)| close(x, y, at));
        }
        (Value::Object(x), Value::Object(y)) => {
            assert_eq!(x.len(), y.len(), "{at}");
            x.iter().for_each(|(name, v)| close(v, &y[name], &format!("{at}.{name}")));
        }
        _ => assert_eq!(a, b, "{at}"),
    }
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
    let (moves, found) = made_and_checked(o, M, &J, None);
    assert!(found.is_empty(), "{} faults, the first: {}", found.len(), found[0]);
    moves
}

/// The stretches of cutting between fast moves, as points.
fn runs(moves: &[Move]) -> Vec<Vec<[f64; 3]>> {
    moves.split(|m| m.rapid).filter(|run| !run.is_empty()).map(|run| run.iter().map(|m| m.p).collect()).collect()
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|k| (a[k] - b[k]).abs() < 1e-9)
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
        if crate::geom::inside_even_odd(shapes, q) {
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

/// What an adaptive pocket coming down in a helix does wrong, in words; nothing when it is safe
/// to run and keeps off its walls and islands:
/// - everything `faults` looks for;
/// - the helix is the widest that fits where it is, measured on the shapes themselves, and the
///   toolpath comes down in it at every depth, or straight down when none fits (and in a slot so
///   tight that no point of the adaptive grid is in reach, which only the pass round the wall cuts);
/// - every cut of the helix leaves the tool's middle its radius and the allowance from every wall;
/// - every other cut does, within the toolpath's tolerance.
fn helix_faults(o: &Op) -> Vec<String> {
    let (d, clear) = (o.tool.dia, o.tool.dia / 2.0 + o.allowance);
    let (moves, mut out) = made_and_checked(o, M, &J, None);
    let field = pocket_field(o);
    let (middle, r) = adaptive_helix(&field, &o.paths, d / 2.0, clear);
    let room = o.paths.iter().map(|s| distance_to_path(middle, s)).fold(f64::MAX, f64::min) - clear;
    if !crate::geom::inside_even_odd(&o.paths, middle) || r > room.max(0.0) + 1e-12 || r < room.min(d / 4.0) - 1e-12 {
        out.push(format!("a helix of {r} round {middle:?}, where there is room for one of {room}"));
    }
    let in_helix = |p: [f64; 3]| (p[0] - middle[0]).hypot(p[1] - middle[1]) <= r + 1e-9;
    let mut round = 0;
    for (i, w) in moves.windows(2).enumerate() {
        let (a, b) = (w[0].p, &w[1]);
        let down = b.p[2] < a[2] - 1e-9;
        let (limit, what) = if in_helix(a) && in_helix(b.p) { (1e-9, "in the helix") } else { (toolpath_tolerance(o), "elsewhere") };
        round += usize::from(!b.rapid && down && (b.p[0] - a[0]).hypot(b.p[1] - a[1]) > 1e-9);
        let short = wall_shortfall(a, b, &o.paths, clear);
        if short > limit {
            out.push(format!("move {}: the cut {what} from {a:?} to {:?} is {short} nearer a wall than it may be", i + 1, b.p));
        }
    }
    let depths = depths(o).len();
    let helix = r > field.cell && !adaptive_paths(&field, walls_of(o), d / 2.0, clear, step_of(o), o.climb, Some((middle, r))).is_empty();
    if helix && round < 12 * depths {
        out.push(format!("{round} moves down round a helix of {r}, at {depths} depths"));
    }
    if !helix && (round > 0 || plunges(&moves) < depths) {
        out.push(format!("no helix, yet {round} moves go down sideways and {} straight", plunges(&moves)));
    }
    out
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

/// A slot 12 long and `wide` across, level, with a nick `nick` deep under one end that the tool
/// can't enter. The grid of a pocket starts from the lowest point of its shapes, so the nick
/// moves the slot against the grid: a twelfth of the tool's size is one cell of the adaptive grid.
fn nicked_slot(wide: f64, nick: f64) -> Vec<P> {
    let (x0, x1, y0, y1) = (14.0, 26.0, 20.0 - wide / 2.0, 20.0 + wide / 2.0);
    if nick <= 0.0 {
        return vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
    }
    vec![[x0, y0], [x0 + 1.0, y0], [x0 + 1.0, y0 - nick], [x0 + 1.3, y0 - nick], [x0 + 1.3, y0], [x1, y0], [x1, y1], [x0, y1]]
}

/// The same slot with no nick, turned about its middle.
fn turned_slot(wide: f64, angle: f64) -> Vec<P> {
    let (s, c) = angle.sin_cos();
    nicked_slot(wide, 0.0)
        .iter()
        .map(|p| [20.0 + (p[0] - 20.0) * c - (p[1] - 20.0) * s, 20.0 + (p[0] - 20.0) * s + (p[1] - 20.0) * c])
        .collect()
}

/// What an adaptive pocket does wrong, in words:
/// - everything `faults` looks for;
/// - a step of the adaptive pass, or a way from one stretch of it to the next without lifting,
///   that comes nearer a wall or an island than the tool's radius and the allowance by more than
///   the toolpath's tolerance, measured on the shapes themselves all along it;
/// - any other cut that does by more than that and a tenth of a cell of the grid of distances,
///   which the strokes through places the passes missed allow themselves (see
///   `strokes_through_missed_places_keep_off_a_round_island`).
fn adaptive_faults(o: &Op) -> Vec<String> {
    let (moves, mut out) = made_and_checked(o, M, &J, None);
    let (d, clear, limit) = (o.tool.dia, o.tool.dia / 2.0 + o.allowance, toolpath_tolerance(o));
    let field = pocket_field(o);
    let entry = o.ramp.then(|| adaptive_helix(&field, &o.paths, d / 2.0, clear));
    let paths = adaptive_paths(&field, walls_of(o), d / 2.0, clear, step_of(o), o.climb, entry);
    let cut = |p: P| Move { p: [p[0], p[1], -1.0], rapid: false, join: false };
    let mut last: Option<P> = None;
    for (pts, stay_down) in &paths {
        let from = last.filter(|_| *stay_down).into_iter();
        let way: Vec<P> = from.chain(pts.iter().copied()).collect();
        for w in way.windows(2) {
            let short = wall_shortfall(cut(w[0]).p, &cut(w[1]), &o.paths, clear);
            if short > limit {
                out.push(format!("the adaptive step from {:?} to {:?} is {short} nearer a wall than it may be", w[0], w[1]));
            }
        }
        last = pts.last().copied();
    }
    for (i, w) in moves.windows(2).enumerate() {
        let short = wall_shortfall(w[0].p, &w[1], &o.paths, clear);
        if short > limit + field.cell * 0.1 {
            out.push(format!("move {}: the cut from {:?} to {:?} is {short} nearer a wall than it may be", i + 1, w[0].p, w[1].p));
        }
    }
    out
}

/// A pocket 12 by 10 tools across round an island turned a little, so that no corner of it
/// lies along the grid.
fn round_an_island(island: Vec<P>) -> [Vec<P>; 2] {
    let (s, c) = 0.3f64.sin_cos();
    [rect([20.0, 20.0], 12.0, 10.0, 0.0), island.iter().map(|p| [20.0 + p[0] * c - p[1] * s, 20.0 + p[0] * s + p[1] * c]).collect()]
}

/// A dome on a flat ground, its top at the top of the material.
fn dome() -> Grid {
    let mut model = Grid::new(10.0, 10.0, 10_000, 0.0);
    for iy in 0..model.ny {
        for ix in 0..model.nx {
            let (x, y) = (ix as f64 * model.cell, iy as f64 * model.cell);
            model.data[iy * model.nx + ix] = (0.4 * (1.0 - ((x - 5.0).hypot(y - 5.0) / 3.0).powi(2)).max(0.0)) as f32;
        }
    }
    model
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

/// The same toolpaths as the jobs of tests/reference.rs, whose machine files are kept: every way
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

/// How many moves of each kind (cut, fast, plunge, lift, join) a toolpath has.
fn kinds_of(moves: &[Move]) -> [usize; 5] {
    let mut count = [0; 5];
    for w in moves.windows(2) {
        count[move_kind(w[0].p, &w[1]) as usize] += 1;
    }
    count
}

#[test]
fn outside_profile_runs_at_tool_radius_and_reaches_full_depth() {
    let o = op(OpKind::Profile, vec![Path::closed(circle([5.0, 5.0], 1.2))]);
    let moves = generate(&o, M, &J, None).unwrap();
    let cut = cuts(&moves);
    let lowest = cut.iter().map(|p| p[2]).fold(0.0, f64::min);
    assert!((lowest + 0.5).abs() < 1e-9, "reaches the depth, got {lowest}");
    for p in cut.iter().filter(|p| p[2] < 0.0) {
        let r = ((p[0] - 5.0).powi(2) + (p[1] - 5.0).powi(2)).sqrt();
        assert!((r - 1.325).abs() < 0.015, "radius {r}");
    }
    assert_eq!(pass_count(0.0, 0.5, 0.125), 4);
    assert_eq!(pass_count(0.0, 1.0, 0.125), 8);
}

#[test]
fn inside_profile_stays_inside_and_directions_follow_climb() {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([5.0, 5.0], 4.0, 4.0, 0.0))]);
    o.side = Side::Inside;
    let cut = cuts(&generate(&o, M, &J, None).unwrap());
    for p in cut.iter().filter(|p| p[2] < 0.0) {
        assert!(p[0] > 3.1 && p[0] < 6.9 && p[1] > 3.1 && p[1] < 6.9, "{p:?}");
    }
    // Climb inside runs counter-clockwise; outside runs clockwise.
    let area_of = |o: &Op| {
        let c: Vec<P> =
            cuts(&generate(o, M, &J, None).unwrap()).iter().filter(|p| (p[2] + 0.125).abs() < 1e-9).map(|p| [p[0], p[1]]).collect();
        signed_area(&c)
    };
    assert!(area_of(&o) > 0.0);
    o.side = Side::Outside;
    assert!(area_of(&o) < 0.0);
    o.climb = false;
    assert!(area_of(&o) > 0.0);
}

#[test]
fn tabs_leave_material_at_the_right_height() {
    let mut o = op(OpKind::Profile, vec![Path::closed(circle([5.0, 5.0], 2.0))]);
    o.tabs = true;
    o.tab_thickness = 0.125;
    let cut = cuts(&generate(&o, M, &J, None).unwrap());
    let at_tab = cut.iter().filter(|p| (p[2] + 0.375).abs() < 1e-9).count();
    let at_full = cut.iter().filter(|p| (p[2] + 0.5).abs() < 1e-9).count();
    assert!(at_tab > 4, "tab tops cut at depth minus thickness ({at_tab})");
    assert!(at_full > 4, "the rest reaches full depth ({at_full})");
}

#[test]
fn ramp_descends_gradually() {
    let mut o = op(OpKind::Profile, vec![Path::closed(circle([5.0, 5.0], 2.0))]);
    o.ramp = true;
    o.ramp_distance = 2.0;
    let cut = cuts(&generate(&o, M, &J, None).unwrap());
    let between = cut.iter().filter(|p| p[2] < -0.01 && p[2] > -0.12).count();
    assert!(between > 3, "the first pass goes down along the way ({between})");
}

#[test]
fn pocket_covers_the_middle_and_keeps_off_the_wall() {
    let o = op(OpKind::Pocket, vec![Path::closed(rect([5.0, 5.0], 3.0, 3.0, 0.0))]);
    let cut = cuts(&generate(&o, M, &J, None).unwrap());
    let d_centre = cut.iter().filter(|p| p[2] < 0.0).map(|p| (p[0] - 5.0).abs().max((p[1] - 5.0).abs())).fold(9.0, f64::min);
    assert!(d_centre < 0.2, "gets near the centre ({d_centre})");
    for p in cut.iter().filter(|p| p[2] < 0.0) {
        assert!((p[0] - 5.0).abs() < 1.38 && (p[1] - 5.0).abs() < 1.38, "{p:?}");
    }
}

#[test]
fn a_flute_eases_in_and_out_and_reaches_depth_in_the_middle() {
    let cut = cuts(&generate(&flute_op(FluteEnds::Both), M, &J, None).unwrap());
    let depth_near = |x: f64| cut.iter().min_by(|a, b| (a[0] - x).abs().total_cmp(&(b[0] - x).abs())).unwrap()[2];
    assert!(depth_near(1.0).abs() < 1e-9, "starts at the surface: {}", depth_near(1.0));
    assert!(depth_near(9.0).abs() < 1e-9, "ends at the surface: {}", depth_near(9.0));
    assert!((depth_near(5.0) + 0.2).abs() < 1e-9, "full depth in the middle: {}", depth_near(5.0));
    // A ramp share of 50% is a quarter of the length at each end: x = 3 is full depth.
    assert!((depth_near(2.0) + 0.1).abs() < 0.01, "halfway down the ramp: {}", depth_near(2.0));
    assert!((depth_near(3.0) + 0.2).abs() < 0.01);
}

#[test]
fn a_flute_can_ramp_at_one_end_only() {
    let start = cuts(&generate(&flute_op(FluteEnds::Start), M, &J, None).unwrap());
    assert!(start.first().unwrap()[2].abs() < 1e-9, "shallow at the start");
    assert!((start.last().unwrap()[2] + 0.2).abs() < 1e-9, "full depth at the end");
    let end = cuts(&generate(&flute_op(FluteEnds::End), M, &J, None).unwrap());
    assert!((end.first().unwrap()[2] + 0.2).abs() < 1e-9, "full depth at the start");
    assert!(end.last().unwrap()[2].abs() < 1e-9, "shallow at the end");
}

#[test]
fn a_deep_flute_takes_several_passes() {
    let mut o = flute_op(FluteEnds::Both);
    o.tool.pass_depth = 0.1;
    let moves = generate(&o, M, &J, None).unwrap();
    let lowest_per_pass: Vec<f64> =
        moves.split(|m| m.rapid).filter(|run| !run.is_empty()).map(|run| run.iter().map(|m| m.p[2]).fold(0.0, f64::min)).collect();
    assert_eq!(lowest_per_pass.len(), 2, "{lowest_per_pass:?}");
    assert!((lowest_per_pass[0] + 0.1).abs() < 1e-9 && (lowest_per_pass[1] + 0.2).abs() < 1e-9, "{lowest_per_pass:?}");
}

#[test]
fn flute_depth_must_go_down() {
    let mut o = flute_op(FluteEnds::Both);
    o.cut_depth = 0.0;
    assert!(generate(&o, M, &J, None).unwrap_err().contains("deeper"));
}

#[test]
fn a_chamfer_goes_as_deep_as_the_v_bit_needs_for_its_width() {
    let o = chamfer_op();
    // A 90 degree bit is as deep as it is wide on each side.
    assert!((chamfer_depth(&o) - 0.2).abs() < 1e-9);
    let cut = cuts(&generate(&o, M, &J, None).unwrap());
    let low = cut.iter().map(|p| p[2]).fold(0.0, f64::min);
    assert!((low + 0.2).abs() < 1e-9, "{low}");
    // The tip stays on the line.
    for p in cut.iter().filter(|p| p[2] < 0.0) {
        let on_side = ((p[0] - 5.0).abs() - 1.0).abs() < 1e-6 || ((p[1] - 5.0).abs() - 1.0).abs() < 1e-6;
        assert!(on_side, "{p:?}");
    }
    let mut sixty = chamfer_op();
    sixty.tool.angle = 60.0;
    assert!((chamfer_depth(&sixty) - 0.2 / (30.0_f64).to_radians().tan()).abs() < 1e-9);
}

#[test]
fn a_chamfer_refuses_what_it_cannot_cut() {
    let mut flat = chamfer_op();
    flat.tool.kind = ToolKind::EndMill;
    assert!(generate(&flat, M, &J, None).unwrap_err().contains("V-bit"));
    let mut wide = chamfer_op();
    wide.chamfer_width = 0.6;
    assert!(generate(&wide, M, &J, None).unwrap_err().contains("at most"));
    let mut none = chamfer_op();
    none.chamfer_width = 0.0;
    assert!(generate(&none, M, &J, None).unwrap_err().contains("above zero"));
}

#[test]
fn a_chamfer_deeper_than_one_pass_steps_down() {
    let mut o = chamfer_op();
    o.tool.pass_depth = 0.1;
    let cut = cuts(&generate(&o, M, &J, None).unwrap());
    assert!(cut.iter().any(|p| (p[2] + 0.1).abs() < 1e-9));
    assert!(cut.iter().any(|p| (p[2] + 0.2).abs() < 1e-9));
}

#[test]
fn drill_goes_to_centres_at_depth() {
    let o = op(OpKind::Drill, vec![Path::closed(circle([2.0, 3.0], 0.2)), Path::closed(circle([7.0, 8.0], 0.2))]);
    let cut = cuts(&generate(&o, M, &J, None).unwrap());
    assert_eq!(cut.len(), 2);
    assert!((cut[0][0] - 2.0).abs() < 1e-6 && (cut[0][2] + 0.5).abs() < 1e-9);
    assert!((cut[1][1] - 8.0).abs() < 1e-6);
}

/// Each hole is reached by a fast move down to the plunge gap above the top, as in the saved
/// jobs; only from there does the tool drill at its plunge rate.
#[test]
fn drill_comes_down_fast_to_the_plunge_gap() {
    let m = M.with_safe_z(1.0).with_home([0.0, 0.0, 1.0]).with_plunge_gap(0.05);
    // With a retract gap the tool lifts only that much between pecks; without one it leaves the hole.
    for (peck, retract) in [(false, 0.1), (true, 0.1), (true, 0.0)] {
        let mut o = op(OpKind::Drill, vec![Path::closed(circle([2.0, 3.0], 0.2)), Path::closed(circle([7.0, 8.0], 0.2))]);
        o.peck = peck;
        o.retract_gap = retract;
        o.tool.pass_depth = 0.2;
        let moves = generate(&o, m, &J, None).unwrap();
        // No hole is drilled at the plunge rate from the safe height.
        assert!(moves.windows(2).all(|w| w[1].rapid || w[0].p[2] < 1.0 - 1e-9), "peck {peck}: a slow move from the safe height");
        assert!(
            moves.windows(2).any(|w| w[0].rapid && !w[1].rapid && (w[0].p[2] - 0.05).abs() < 1e-9),
            "peck {peck}: drills from the plunge gap"
        );
    }
}

/// An end mill in a V-Carve toolpath follows each shape once, its radius inside, at the flat
/// depth, as in the saved jobs; it doesn't sweep the whole shape with rings.
#[test]
fn vcarve_with_an_end_mill_follows_the_outline_once_at_the_flat_depth() {
    let mut o = op(OpKind::VCarve, vec![Path::closed(rect([5.0, 5.0], 2.0, 1.0, 0.0))]);
    assert!(o.tool.angle < FLAT_TOOL_ANGLE);
    o.flat_depth = 0.1;
    let m = generate(&o, M, &J, None).unwrap();
    let cut: Vec<[f64; 3]> = m.iter().filter(|m| !m.rapid && m.p[2] < 0.0).map(|m| m.p).collect();
    assert!(!cut.is_empty());
    assert!(cut.iter().all(|p| (p[2] + 0.1).abs() < 1e-9), "all at the flat depth");
    let r = o.tool.dia / 2.0;
    // On the ring one radius inside the rectangle.
    assert!(
        cut.iter().all(|p| {
            let (dx, dy) = ((p[0] - 5.0).abs(), (p[1] - 5.0).abs());

            ((dx - (1.0 - r)).abs() < 0.01 && dy <= 0.5 - r + 0.01) || ((dy - (0.5 - r)).abs() < 0.01 && dx <= 1.0 - r + 0.01)
        }),
        "on the ring a radius inside"
    );
    assert_eq!(m.windows(2).filter(|w| w[1].rapid && !w[0].rapid).count(), 1, "one trace, one lift");
}

/// With a clearing tool, the end mill adds a ring one stepover further in only where the shape
/// is too narrow for that tool: none in a wide disc, one in a narrow strip.
#[test]
fn vcarve_end_mill_adds_rings_only_where_the_clearing_tool_cannot_go() {
    let lifts = |paths: Vec<Path>| {
        let mut o = op(OpKind::VCarve, paths);
        o.flat_depth = 0.1;
        let mut ct = o.tool.clone();
        ct.dia = o.tool.dia * 1.6;
        o.clearance_tool = Some(ct);
        generate(&o, M, &J, None).unwrap().windows(2).filter(|w| w[1].rapid && !w[0].rapid).count()
    };
    let o = op(OpKind::VCarve, vec![]);
    let (r, step) = (o.tool.dia / 2.0, o.tool.dia * o.tool.stepover);
    // Wide and round: the middle is far from every point, so the clearing tool reaches
    // everywhere past the first ring. (Corners are different: next to one the middle line is
    // near, so a small loop is cut there too, as the corner edges aren't skipped.)
    assert_eq!(lifts(vec![Path::closed(circle([5.0, 5.0], 3.0))]), 1);
    // A strip whose half width lies between L + step and L + the clearing radius.
    let half = r + step + 0.3 * (o.tool.dia * 0.8 - step);
    assert_eq!(lifts(vec![Path::closed(rect([5.0, 5.0], 2.0 * half, 6.0, 0.0))]), 2);
}

/// Asked for, the end mill clears the whole flat inside its first ring, a ring every stepover;
/// left off, it cuts the one ring.
#[test]
fn vcarve_with_an_end_mill_clears_the_flat_when_asked() {
    let mut o = op(OpKind::VCarve, vec![Path::closed(rect([5.0, 5.0], 4.0, 4.0, 0.0))]);
    o.flat_depth = 0.1;
    let lifts = |o: &Op| generate(o, M, &J, None).unwrap().windows(2).filter(|w| w[1].rapid && !w[0].rapid).count();
    assert_eq!(lifts(&o), 1);
    o.clear_flat = true;
    let moves = generate(&o, M, &J, None).unwrap();
    let rings = moves.windows(2).filter(|w| w[1].rapid && !w[0].rapid).count();
    let step = o.tool.dia * o.tool.stepover;
    let expected = ((2.0 - o.tool.dia / 2.0) / step).ceil() as usize;
    assert!(rings >= expected.max(2) - 1 && rings <= expected + 1, "{rings} rings, about {expected}");
    // The innermost cut comes within a stepover of the middle.
    let nearest =
        moves.iter().filter(|m| !m.rapid && m.p[2] < 0.0).map(|m| (m.p[0] - 5.0).abs().max((m.p[1] - 5.0).abs())).fold(f64::MAX, f64::min);
    assert!(nearest <= step + 1e-6, "{nearest}");
}

/// A lead also stops short of the toolpath's other loops: coming in from
/// outside a square, it is cut where a neighbouring loop lies across its way.
#[test]
fn a_lead_stops_short_of_another_loop_of_the_toolpath() {
    let mut o = op(OpKind::Profile, vec![]);
    o.lead = true;
    o.lead_distance = 4.0;
    o.lead_circular = false;
    o.lead_angle = 90.0;
    let own = rect([0.0, 0.0], 4.0, 4.0, 0.0);
    let own = if signed_area(&own) > 0.0 { own } else { own.into_iter().rev().collect() };
    let side_sign = away_from_part(&own, true, Side::Outside);
    let alone = fitted_lead(&own, &[], Side::Outside, side_sign, &o);
    assert_eq!(alone, Some(4.0));
    // Where the lead goes: the far end of a lead at the loop's start.
    let start = own[0];
    let next = own[1];
    let len = (next[0] - start[0]).hypot(next[1] - start[1]);
    let t = [(next[0] - start[0]) / len, (next[1] - start[1]) / len];
    let far = lead_points_for(start, t, side_sign, &o, false, 4.0)[0];
    // A small loop around the point 2.5 mm out along the lead: the 6th point (2.22) is still
    // short of it, the 7th (2.67) inside, so 5 tenths are kept.
    let mid = [start[0] + (far[0] - start[0]) * 0.625, start[1] + (far[1] - start[1]) * 0.625];
    let neighbour = circle(mid, 0.2);
    assert_eq!(fitted_lead(&own, &[&neighbour], Side::Outside, side_sign, &o), Some(2.0));
}

/// A hole exactly as wide as the tool is still cut by a pocket (a tiny
/// circle round its middle, from a saved test job), though no ring a radius in fits.
#[test]
fn a_pocket_cuts_a_hole_just_as_wide_as_the_tool() {
    let mut o = op(OpKind::Pocket, vec![Path::closed(circle([5.0, 5.0], 0.0))]);
    let r = o.tool.dia / 2.0;
    o.paths = vec![Path::closed(circle([5.0, 5.0], r))];
    let cuts: Vec<[f64; 3]> = generate(&o, M, &J, None).unwrap().iter().filter(|m| !m.rapid && m.p[2] < 0.0).map(|m| m.p).collect();
    assert!(!cuts.is_empty(), "the hole is cut");
    assert!(cuts.iter().all(|p| (p[0] - 5.0).hypot(p[1] - 5.0) < r * 0.05), "in its middle");
    // A hole a little narrower than the tool isn't: nothing fits.
    o.paths = vec![Path::closed(circle([5.0, 5.0], r * 0.9))];
    assert!(generate(&o, M, &J, None).is_err());
}

/// A round pocket whose last ring leaves its middle uncut, more than the tool's radius past the
/// ring, is cleared by a plunge in the middle once all the rings are cut, as the saved
/// connector pockets have (a 25 mm hole, a 3.175 mm tool, rings 2.96 mm apart: the rings
/// from the inside out in one go, then a lift and a plunge in the middle).
#[test]
fn a_round_pocket_ends_with_a_plunge_in_its_middle() {
    let mut o = op(OpKind::Pocket, vec![Path::closed(circle([20.0, 20.0], 12.5))]);
    o.tool.dia = 3.175;
    o.stepover = 2.96;
    o.cut_depth = 3.0;
    o.tool.pass_depth = 3.0;
    let moves = generate(&o, M, &J, None).unwrap();
    let cuts: Vec<&Move> = moves.iter().filter(|m| m.p[2] < 0.0).collect();
    let last = cuts.last().unwrap();
    assert!((last.p[0] - 20.0).hypot(last.p[1] - 20.0) < 0.1, "it ends in the middle: {:?}", last.p);
    // Reached by a lift: the move down into the middle comes straight from above it.
    let down = moves
        .iter()
        .position(|m| std::ptr::eq(m, *cuts.iter().rev().find(|m| (m.p[0] - 20.0).hypot(m.p[1] - 20.0) < 0.1 && !m.rapid).unwrap()))
        .unwrap();
    assert!(moves[..down].iter().rev().take_while(|m| !m.rapid).all(|m| (m.p[0] - 20.0).hypot(m.p[1] - 20.0) < 0.1), "a plunge of its own");
    // The rings come first and cut nothing near the middle.
    let first = cuts.first().unwrap();
    assert!((first.p[0] - 20.0).hypot(first.p[1] - 20.0) > 1.0, "a ring first: {:?}", first.p);
}

/// Where a band widens in a bend, too narrow there for a second ring but wider than the first
/// one clears, the tool runs along its middle, out and back; a pocket that's only a
/// ring's width everywhere gets nothing more.
#[test]
fn a_wider_bend_in_a_band_gets_a_stroke_along_its_middle() {
    let r = 3.175 / 2.0;
    let plain = |pts: Vec<P>| {
        let mut o = op(OpKind::Pocket, vec![Path::closed(pts)]);
        o.tool.dia = 3.175;
        o.stepover = 2.96;
        o.cut_depth = 3.0;
        o.tool.pass_depth = 3.0;
        generate(&o, M, &J, None).unwrap().iter().filter(|m| !m.rapid && m.p[2] < 0.0).map(|m| m.p).collect::<Vec<_>>()
    };
    // A strip 6 mm wide: one ring 1.59 mm in clears it all, and nothing runs along the middle.
    let strip = plain(vec![[0.0, 0.0], [40.0, 0.0], [40.0, 6.0], [0.0, 6.0]]);
    assert!(strip.iter().all(|p| (p[1] - 3.0).abs() > 1.0), "only the ring");
    // A square bulge 7 mm wide in its middle: 3.5 mm in, past the 3.18 the ring clears.
    let bulge = plain(vec![[0.0, 0.0], [40.0, 0.0], [40.0, 6.0], [23.5, 6.0], [23.5, 7.0], [16.5, 7.0], [16.5, 6.0], [0.0, 6.0]]);
    let middle: Vec<&[f64; 3]> = bulge.iter().filter(|p| (p[1] - 3.5).abs() < 0.3 && (p[0] - 20.0).abs() < 3.0).collect();
    assert!(!middle.is_empty(), "a stroke along the middle of the bulge");
    let _ = r;
}

/// A V-bit carving a round hole wider than it, in passes, as in the person's saved test job
/// (a 3.8 mm hole, a 60 degree 3.175 mm V-bit, 2 mm passes, clearing stepover 0.794): rings at
/// 2, 4 and 6 mm from the edge ring inwards, then a plunge in the middle to 3.8 / tan 30.
#[test]
fn a_vbit_carves_a_wide_hole_in_passes_then_plunges_in_its_middle() {
    let mut o = op(OpKind::VCarve, vec![Path::closed(circle([10.0, 10.0], 3.8))]);
    o.tool.kind = ToolKind::VBit;
    o.tool.dia = 3.175;
    o.tool.angle = 60.0;
    o.tool.pass_depth = 2.0;
    o.tool.clear_step = 0.794;
    o.flat_depth = 0.0;
    let moves = generate(&o, M, &THICK, None).unwrap();
    let cuts: Vec<[f64; 3]> = moves.iter().filter(|m| !m.rapid && m.p[2] < 0.0).map(|m| m.p).collect();
    let r = |p: &[f64; 3]| (p[0] - 10.0).hypot(p[1] - 10.0);
    let at = |z: f64| cuts.iter().filter(|p| (p[2] + z).abs() < 1e-6).map(r).collect::<Vec<f64>>();
    let outer = |z: f64| at(z).into_iter().fold(0.0, f64::max);
    let half = 30f64.to_radians().tan();
    for z in [2.0, 4.0, 6.0] {
        assert!((outer(z) - (3.8 - z * half)).abs() < 0.1, "the edge ring at {z} mm: {}", outer(z));
    }
    // Inside the first pass's edge ring, rings a clearing step apart.
    let first = at(2.0);
    assert!(first.iter().any(|r| (r - (3.8 - 2.0 * half - 0.794)).abs() < 0.1), "a ring one step in");
    let deepest = cuts.iter().map(|p| p[2]).fold(0.0, f64::min);
    assert!((deepest + 3.8 / half).abs() < 0.15, "the plunge: {deepest}");
    let last = cuts.last().unwrap();
    assert!(r(last) < 0.1, "in the middle");
    // That is deeper than the 2.75 mm of the bit's cone, which is no limit: it is told of, and
    // the depth the program tells of is the depth cut, to the grid's fineness.
    let (depth, cone) = carve_below_point(&o, &moves).expect("deeper than the cone");
    assert!((depth + deepest).abs() < 1e-9 && (cone - 3.175 / 2.0 / half).abs() < 1e-9, "{depth} deep, a cone {cone} high");
    assert_eq!(carve_held(&o, &moves, THICK.thickness()), None, "the material didn't hold it back");
    assert!((deepest_cut(&o) + deepest).abs() < 0.05, "{} told, {deepest} cut", deepest_cut(&o));
}

/// In thin material the carving stops at its bottom, the wide parts cut flat there as with a
/// flat depth; a start depth leaves that much less to carve.
#[test]
fn a_v_carve_never_goes_through_the_material() {
    let o = wide_carving(vec![Path::closed(rect([15.0, 15.0], 10.0, 10.0, 0.0))], 12.0, 60.0);
    let thin = THICK.with_thickness(6.0);
    // Left alone it would go 5 / tan 30 = 8.66 deep.
    assert!((deepest_move(&generate(&o, M, &THICK, None).unwrap()) - 5.0 / 30f64.to_radians().tan()).abs() < 0.3);
    let moves = generate(&o, M, &thin, None).unwrap();
    assert!((deepest_move(&moves) - 6.0).abs() < 1e-9, "{}", deepest_move(&moves));
    assert_eq!((carve_held(&o, &moves, 6.0), carve_limit(&o, 6.0)), (Some(6.0), (6.0, CarveStop::Material)));
    assert!((carve_depth(&o, 6.0) - 6.0).abs() < 1e-9);
    assert!(moves == with_flat_depth(&o, 6.0), "cut as with that flat depth");
    // Into every corner still, up the slope.
    for c in [[10.0, 10.0], [20.0, 10.0], [20.0, 20.0], [10.0, 20.0]] {
        let near = cuts(&moves).iter().map(|p| (p[0] - c[0]).hypot(p[1] - c[1])).fold(f64::MAX, f64::min);
        assert!(near < 0.6, "into the corner {c:?}: {near}");
    }
    let mut lower = o.clone();
    lower.start_depth = 2.0;
    let moves = generate(&lower, M, &thin, None).unwrap();
    assert!((deepest_move(&moves) - 6.0).abs() < 1e-9, "from 2 down: {}", deepest_move(&moves));
    assert_eq!(carve_held(&lower, &moves, 6.0), Some(4.0));
    assert!(moves == with_flat_depth(&lower, 4.0), "cut as with a flat 4 below the start");
    // A flat depth asked for below the bottom is held there too, and said.
    let mut asked = o.clone();
    asked.flat_depth = 7.0;
    let moves = generate(&asked, M, &thin, None).unwrap();
    assert!((deepest_move(&moves) - 6.0).abs() < 1e-9);
    assert_eq!(carve_held(&asked, &moves, 6.0), Some(6.0));
    // Started below the bottom, there is nothing left to carve into.
    lower.start_depth = 7.0;
    assert!(generate(&lower, M, &thin, None).map_or(0.0, |m| deepest_move(&m)) <= 7.0 + 1e-9);
}

/// Shapes too narrow to reach the bottom are carved as they always were:
/// the same moves in thin material as in thick, as deep as their width asks.
#[test]
fn a_narrow_v_carve_is_left_as_it_was() {
    let shapes = vec![Path::closed(rect([15.0, 15.0], 4.0, 12.0, 0.0)), Path::closed(circle([30.0, 15.0], 3.0))];
    let o = wide_carving(shapes, 12.0, 60.0);
    let moves = generate(&o, M, &THICK.with_thickness(6.0), None).unwrap();
    assert!(moves == generate(&o, M, &THICK.with_thickness(1e6), None).unwrap());
    let deepest = deepest_move(&moves);
    assert!((deepest - 3.0 / 30f64.to_radians().tan()).abs() < 0.3, "{deepest}");
    assert_eq!(carve_held(&o, &moves, 6.0), None);
    assert!((deepest_cut(&o) - deepest).abs() < 0.3, "the depth told of: {}", deepest_cut(&o));
}

/// The same in inches: a half inch 90 degree bit in a shape 1.2 wide goes 0.6 deep, past the
/// quarter inch of its cone, in material thick enough; material half an inch thick stops it
/// there, and less under a start depth.
#[test]
fn a_v_carve_in_inches_keeps_to_its_material() {
    let mut o = op(OpKind::VCarve, vec![Path::closed(rect([5.0, 5.0], 2.0, 1.2, 0.0))]);
    o.tool = tool_near(ToolKind::VBit, 0.5, false);
    o.tool.angle = 90.0;
    o.flat_depth = 0.0;
    assert!(!o.tool.metric);
    let thick = J.with_thickness(0.75);
    let moves = generate(&o, M, &thick, None).unwrap();
    assert!((deepest_move(&moves) - 0.6).abs() < 0.01, "{}", deepest_move(&moves));
    assert_eq!(carve_held(&o, &moves, 0.75), None);
    assert!(carve_below_point(&o, &moves).is_some_and(|(_, cone)| (cone - 0.25).abs() < 1e-9));
    let moves = generate(&o, M, &J, None).unwrap();
    assert!((deepest_move(&moves) - 0.5).abs() < 1e-9, "{}", deepest_move(&moves));
    assert_eq!(carve_held(&o, &moves, 0.5), Some(0.5));
    assert!((deepest_cut_in(&o, 0.5) - 0.5).abs() < 1e-9 && deepest_cut(&o) > 0.55);
    let mut asked = o.clone();
    asked.flat_depth = 0.5;
    assert!(moves == generate(&asked, M, &thick, None).unwrap(), "cut as with that flat depth");
    o.start_depth = 0.1;
    let moves = generate(&o, M, &J, None).unwrap();
    assert!((deepest_move(&moves) - 0.5).abs() < 1e-9, "from 0.1 down: {}", deepest_move(&moves));
    assert_eq!(carve_held(&o, &moves, 0.5), Some(0.4));
}

/// With a clearing tool for the flats, a flat depth below the bottom of the material is held
/// at the bottom: the V-bit cuts what it would with that flat depth.
#[test]
fn a_v_carve_with_a_clearing_tool_never_goes_through_the_material() {
    let outer = Path::closed(rect([50.0, 50.0], 40.0, 30.0, 0.0));
    let hole = Path::closed(rect([50.0, 50.0], 10.0, 8.0, 0.0));
    let mut o = wide_carving(vec![outer, hole], 22.0, 90.0);
    (o.tool.stepover, o.tool.pass_depth, o.tool.clear_step) = (0.04, 1.0, 0.0);
    o.flat_depth = 5.0;
    let mut clear = o.tool.clone();
    (clear.kind, clear.angle, clear.dia) = (ToolKind::EndMill, 0.0, 3.175);
    o.clearance_tool = Some(clear);
    let moves = generate(&o, M, &THICK.with_thickness(3.0), None).unwrap();
    assert!((deepest_move(&moves) - 3.0).abs() < 1e-9, "{}", deepest_move(&moves));
    assert_eq!(carve_held(&o, &moves, 3.0), Some(3.0));
    assert!(moves == with_flat_depth(&o, 3.0), "cut as with that flat depth");
}

/// An end mill in a V-Carve toolpath stops at the bottom of the material too.
#[test]
fn a_v_carve_with_an_end_mill_never_goes_through_the_material() {
    let mut o = op(OpKind::VCarve, vec![Path::closed(rect([5.0, 5.0], 2.0, 1.0, 0.0))]);
    o.flat_depth = 0.8;
    let moves = generate(&o, M, &J, None).unwrap();
    assert!((deepest_move(&moves) - 0.5).abs() < 1e-9, "{}", deepest_move(&moves));
    assert_eq!(carve_held(&o, &moves, 0.5), Some(0.5));
    assert!((carve_depth(&o, 0.5) - 0.5).abs() < 1e-9 && (deepest_cut(&o) - 0.8).abs() < 1e-9);
}

/// A ball nose carves no deeper than its radius (the ball-nose profile): a shape wider than it is cleared at that depth by rings its stepover apart,
/// and its corners are carved up the ball's curve, as in the person's saved job (2 mm ball,
/// stepover 0.2: rings 0.2 apart at 1.0 mm).
#[test]
fn a_ball_nose_carves_down_to_its_radius_and_clears_the_rest_there() {
    let mut o = op(OpKind::VCarve, vec![Path::closed(rect([15.0, 15.0], 6.0, 6.0, 0.0))]);
    o.tool.kind = ToolKind::BallNose;
    o.tool.dia = 2.0;
    o.tool.angle = 0.0;
    o.tool.stepover = 0.1;
    o.tool.clear_step = 0.4;
    o.tool.pass_depth = 1.5;
    o.flat_depth = 0.0;
    let cuts: Vec<[f64; 3]> = generate(&o, M, &THICK, None).unwrap().iter().filter(|m| !m.rapid && m.p[2] < 0.0).map(|m| m.p).collect();
    let deepest = cuts.iter().map(|p| p[2]).fold(0.0, f64::min);
    assert!((deepest + 1.0).abs() < 1e-6, "no deeper than the ball: {deepest}");
    assert_eq!(carve_limit(&o, THICK.thickness()), (1.0, CarveStop::Ball));
    // Rings 0.2 apart at the full depth: a square ring a step inside the first.
    let ring = |inset: f64| {
        cuts.iter().any(|p| (p[2] + 1.0).abs() < 1e-6 && ((p[0] - 15.0).abs().max((p[1] - 15.0).abs()) - (3.0 - inset)).abs() < 0.05)
    };
    assert!(ring(1.0) && ring(1.2) && ring(1.4), "rings at 1.0, 1.2, 1.4 in");
    // Into the corners, coming up the ball's curve.
    let corner = cuts.iter().map(|p| (p[0] - 12.0).hypot(p[1] - 12.0)).fold(f64::MAX, f64::min);
    assert!(corner < 0.6, "into the corner: {corner}");
}

/// The middle line of a square is its two diagonals: a V-bit goes deepest in the middle and
/// into every corner, coming up as the corner closes in.
#[test]
fn a_vbit_follows_the_middle_line_into_every_corner() {
    let mut o = op(OpKind::VCarve, vec![Path::closed(rect([15.0, 15.0], 10.0, 10.0, 0.0))]);
    o.tool.kind = ToolKind::VBit;
    o.tool.dia = 12.0;
    o.tool.angle = 60.0;
    o.tool.pass_depth = 20.0;
    o.flat_depth = 0.0;
    let cuts: Vec<[f64; 3]> = generate(&o, M, &J, None).unwrap().iter().filter(|m| !m.rapid && m.p[2] < 0.0).map(|m| m.p).collect();
    for c in [[10.0, 10.0], [20.0, 10.0], [20.0, 20.0], [10.0, 20.0]] {
        let near = cuts.iter().map(|p| (p[0] - c[0]).hypot(p[1] - c[1])).fold(f64::MAX, f64::min);
        assert!(near < 0.6, "into the corner {c:?}: {near}");
    }
    // Every cut on a diagonal, as deep as its distance from the sides allows.
    let half = 30f64.to_radians().tan();
    for p in &cuts {
        let off = ((p[0] - 15.0).abs() - (p[1] - 15.0).abs()).abs();
        assert!(off < 0.3, "on a diagonal: {p:?}");
        let inside = (p[0] - 10.0).min(20.0 - p[0]).min(p[1] - 10.0).min(20.0 - p[1]);
        assert!((-p[2] - inside / half).abs() < 0.3, "its depth: {p:?}");
    }
}

/// The lead fitting: ten points at ninths of the lead, cut to
/// (k - 1) tenths at the first one across the loop. The saved jobs' four cases, and a 4 mm lead,
/// which comes in by tenths of 4 (0.4 mm), not by 0.25 mm steps, or not at all when its middle
/// point is already across.
#[test]
fn a_lead_into_a_small_loop_is_cut_to_tenths_where_it_crosses() {
    let lead_in = |loop_r: f64, lead: f64| {
        let mut o = op(OpKind::Profile, vec![]);
        o.lead = true;
        o.lead_distance = lead;
        o.lead_circular = false;
        o.lead_angle = 90.0;
        let pts = circle([0.0, 0.0], loop_r);
        let pts = if signed_area(&pts) > 0.0 { pts } else { pts.into_iter().rev().collect() };
        let side_sign = away_from_part(&pts, true, Side::Inside);
        fitted_lead(&pts, &[], Side::Inside, side_sign, &o)
    };
    let close = |a: Option<f64>, b: f64| a.is_some_and(|a| (a - b).abs() < 1e-9);
    assert!(close(lead_in(1.9125, 2.5), 2.5));
    assert!(close(lead_in(1.4625, 2.5), 2.5));
    assert!(close(lead_in(1.0125, 2.5), 1.75), "{:?}", lead_in(1.0125, 2.5));
    assert!(close(lead_in(0.9125, 2.5), 1.5), "{:?}", lead_in(0.9125, 2.5));
    // 2.6 across: the 7th point (4 x 6/9 = 2.67) is the first across, so 5 tenths of 4.
    assert!(close(lead_in(1.3, 4.0), 2.0), "{:?}", lead_in(1.3, 4.0));
    // 2.0 across: the middle point (4 x 5/9 = 2.22) is already across, so no lead at all.
    assert_eq!(lead_in(1.0, 4.0), None);
}

#[test]
fn vcarve_depth_follows_the_width_of_the_shape() {
    let mut o = op(OpKind::VCarve, vec![Path::closed(rect([5.0, 5.0], 0.4, 4.0, 0.0))]);
    o.tool = tool("V-Bit (90 deg 1.25 inch)");
    let cut = cuts(&generate(&o, M, &J, None).unwrap());
    let lowest = cut.iter().map(|p| p[2]).fold(0.0, f64::min);
    // A 90 degree bit reaches half the 0.4 wide shape: 0.2 deep.
    assert!(lowest < -0.15 && lowest > -0.21, "{lowest}");
}

#[test]
fn vcarve_reaches_the_middle_of_a_thin_stroke() {
    let mut o = op(OpKind::VCarve, vec![Path::closed(rect([5.0, 5.0], 0.07, 3.0, 0.0))]);
    o.tool = tool("V-Bit (60 deg 0.5 inch)");
    let cut = cuts(&generate(&o, M, &J, None).unwrap());
    let lowest = cut.iter().map(|p| p[2]).fold(0.0, f64::min);
    // A 60 degree bit in a 0.07 wide stroke: 0.035 / tan(30 degrees) = 0.06 deep.
    assert!(lowest < -0.045 && lowest > -0.0615, "{lowest}");
}

#[test]
fn three_d_finish_follows_the_model() {
    let mut model = Grid::new(10.0, 10.0, 10_000, 0.0);
    for iy in 0..model.ny {
        for ix in 0..model.nx {
            let (x, y) = (ix as f64 * model.cell - 5.0, iy as f64 * model.cell - 5.0);
            model.data[iy * model.nx + ix] = (0.4 - (x * x + y * y) * 0.05).max(0.0) as f32;
        }
    }
    let mut o = op(OpKind::Finish3D, vec![]);
    o.tool = tool("Ball Nose (0.125 inch)");
    let cut = cuts(&generate(&o, M, &J, Some(&model)).unwrap());
    assert!(cut.iter().all(|p| p[2] <= 1e-6));
    let lowest = cut.iter().map(|p| p[2]).fold(0.0, f64::min);
    assert!((lowest + 0.4).abs() < 0.03, "{lowest}");
    let mut rough = op(OpKind::Rough3D, vec![]);
    rough.allowance = 0.02;
    assert!(!cuts(&generate(&rough, M, &J, Some(&model)).unwrap()).is_empty());
    assert!(generate(&rough, M, &J, None).is_err());
}

/// 3D finishing after a larger tool, as the person asked: the smaller ball nose only works
/// where the larger one couldn't reach, here a narrow groove across a flat model.
#[test]
fn three_d_rest_finishing_works_only_where_the_larger_tool_couldnt_reach() {
    let mut model = Grid::new(10.0, 10.0, 40_000, 0.3);
    for iy in 0..model.ny {
        for ix in 0..model.nx {
            let y = iy as f64 * model.cell;
            if (y - 5.0).abs() < 0.06 {
                model.data[iy * model.nx + ix] = 0.1;
            }
        }
    }
    let mut o = op(OpKind::Finish3D, vec![]);
    o.raster = true;
    o.tool = tool("Ball Nose (0.125 inch)");
    o.tool.dia = 0.0625;
    o.stepover = 0.02;
    let whole = cuts(&generate(&o, M, &J, Some(&model)).unwrap());
    let mut big = o.tool.clone();
    big.dia = 0.5;
    o.clearance_tool = Some(big);
    o.rest_only = true;
    let rest = cuts(&generate(&o, M, &J, Some(&model)).unwrap());
    assert!(!rest.is_empty(), "something is left in the groove");
    assert!(rest.len() * 5 < whole.len(), "far less than the whole: {} of {}", rest.len(), whole.len());
    // Only along the groove, its half width and the tool's radius around it, and a cell or two.
    let reach = 0.06 + 0.0625 / 2.0 + 2.0 * model.cell;
    assert!(
        rest.iter().all(|p| (p[1] - 5.0).abs() <= reach + 1e-9),
        "{:?}",
        rest.iter().map(|p| p[1]).fold(0.0, |m: f64, y| m.max((y - 5.0).abs()))
    );
    // And down to its bottom, 0.2 below the flat, where the larger ball reaches 0.007 at most.
    let lowest = rest.iter().map(|p| p[2]).fold(0.0, f64::min);
    assert!((lowest + 0.2).abs() < 0.01, "{lowest}");
}

/// Roughing after a larger tool: a dish the larger one clears and a slot it doesn't fit in; the
/// smaller one roughs the slot down its levels and leaves the dish, but for the corner round its foot.
#[test]
fn three_d_roughing_after_a_larger_tool_keeps_to_what_it_left() {
    let mut model = Grid::new(10.0, 10.0, 40_000, 0.5);
    for iy in 0..model.ny {
        for ix in 0..model.nx {
            let (x, y) = (ix as f64 * model.cell, iy as f64 * model.cell);
            let dish = (x - 3.0).abs() < 2.0 && (y - 5.0).abs() < 2.0;
            let slot = (x - 8.0).abs() < 0.3 && (y - 5.0).abs() < 2.0;
            if dish || slot {
                model.data[iy * model.nx + ix] = 0.1;
            }
        }
    }
    for (z_level, depth_first) in [(true, false), (true, true), (false, false)] {
        let mut o = op(OpKind::Rough3D, vec![]);
        (o.z_level, o.depth_first, o.boundary, o.allowance) = (z_level, depth_first, Boundary::Material, 0.0);
        o.tool = tool("End Mill (0.25 inch)");
        o.tool.pass_depth = 0.1;
        let whole = cuts(&generate(&o, M, &J, Some(&model)).unwrap());
        let mut big = o.tool.clone();
        big.dia = 1.0;
        o.clearance_tool = Some(big);
        o.rest_only = true;
        let rest = cuts(&generate(&o, M, &J, Some(&model)).unwrap());
        let low = |p: &[f64; 3]| p[2] < -0.05;
        let in_dish = |p: &&[f64; 3]| low(p) && (p[0] - 3.0).abs() < 1.2 && (p[1] - 5.0).abs() < 1.2;
        assert!(whole.iter().filter(in_dish).count() > 20);
        assert_eq!(rest.iter().filter(in_dish).count(), 0, "the dish is done: {z_level} {depth_first}");
        let in_slot = |p: &&[f64; 3]| low(p) && (p[0] - 8.0).abs() < 0.4;
        assert!(rest.iter().filter(in_slot).count() > 10, "the slot isn't: {z_level} {depth_first}");
        let deepest = rest.iter().map(|p| p[2]).fold(0.0, f64::min);
        assert!((deepest + 0.4).abs() < 0.01, "{deepest}");
    }
}

/// Tabs spread evenly from the middle of a side would sit on the corners: they move to the
/// sides, clear of the corners; on a circle there is no corner to avoid and they stay.
#[test]
fn spread_tabs_keep_off_corners_and_curves() {
    let square = vec![[5.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0], [0.0, 0.0]];
    let even = [5.0, 15.0, 25.0, 35.0];
    let moved = off_corners(&square, 40.0, &even, 1.0, 1.0);
    assert_eq!(moved.len(), 4);
    // Every corner is at a multiple of 10 from 5: each tab is 1.5 at least from one.
    for s in &moved {
        let from_corner = ((s - 5.0).rem_euclid(10.0)).min(10.0 - (s - 5.0).rem_euclid(10.0));
        assert!(from_corner >= 1.5 - 1e-9, "{s} is {from_corner} from a corner: {moved:?}");
    }
    // Each stays near where it was meant to be, and no two together.
    for (s, want) in moved.iter().zip(even) {
        assert!((s - want).abs() <= 1.5 + 1e-9, "{s} vs {want}");
    }
    let circle: Vec<P> = (0..72)
        .map(|k| {
            let a = k as f64 * std::f64::consts::TAU / 72.0;
            [5.0 * a.cos(), 5.0 * a.sin()]
        })
        .collect();
    let round = std::f64::consts::TAU * 5.0;
    let spots = [round / 8.0, round * 3.0 / 8.0];
    assert_eq!(off_corners(&circle, round, &spots, 0.5, 0.25), spots.to_vec(), "a circle keeps them");
}

/// A pocket in several depths: each depth after the first starts without lifting, the way
/// to its start running through what the depth above cleared; asked not to, it lifts.
#[test]
fn a_pocket_stays_down_from_one_depth_to_the_next() {
    let mut o = op(OpKind::Pocket, vec![Path::closed(rect([5.0, 5.0], 3.0, 3.0, 0.0))]);
    o.cut_depth = 0.375;
    o.tool.pass_depth = 0.125;
    let lifts = |o: &Op| {
        let moves = generate(o, M, &J, None).unwrap();
        moves.windows(2).filter(|w| w[1].rapid && w[1].p[2] > w[0].p[2] + 1e-9 && w[0].p[2] < 0.0).count()
    };
    o.fewer_lifts = false;
    let before = lifts(&o);
    o.fewer_lifts = true;
    let after = lifts(&o);
    assert!(after + 2 <= before, "two lifts fewer for three depths: {after} vs {before}");
    // Every depth still reaches the bottom.
    let lowest = cuts(&generate(&o, M, &J, None).unwrap()).iter().map(|p| p[2]).fold(0.0, f64::min);
    assert!((lowest + 0.375).abs() < 1e-9, "{lowest}");
}

/// Two dishes apart in a flat model: roughed depth first, each is cut to the bottom before
/// the tool goes to the other, so it crosses between them once instead of at every level.
/// The same material comes off either way.
#[test]
fn three_d_roughing_depth_first_finishes_one_area_before_the_next() {
    let mut model = Grid::new(10.0, 10.0, 20_000, 0.5);
    for iy in 0..model.ny {
        for ix in 0..model.nx {
            let (x, y) = (ix as f64 * model.cell, iy as f64 * model.cell);
            for c in [[2.5, 5.0], [7.5, 5.0]] {
                let r2 = (x - c[0]).powi(2) + (y - c[1]).powi(2);
                if r2 < 1.5 * 1.5 {
                    model.data[iy * model.nx + ix] = (0.5 - (1.5 * 1.5 - r2) * 0.2).max(0.0) as f32;
                }
            }
        }
    }
    let mut o = op(OpKind::Rough3D, vec![]);
    (o.z_level, o.boundary, o.allowance) = (true, Boundary::Material, 0.0);
    o.tool = tool("End Mill (0.25 inch)");
    o.tool.pass_depth = 0.1;
    let side = |p: &[f64; 3]| p[0] > 5.0;
    let crossings = |moves: &[Move]| {
        let cut: Vec<&Move> = moves.iter().filter(|m| !m.rapid && m.p[2] < 0.0).collect();
        cut.windows(2).filter(|w| side(&w[0].p) != side(&w[1].p)).count()
    };
    let level_by_level = generate(&o, M, &J, Some(&model)).unwrap();
    o.depth_first = true;
    let first = generate(&o, M, &J, Some(&model)).unwrap();
    assert!(crossings(&first) <= 1, "depth first crosses once: {}", crossings(&first));
    assert!(crossings(&level_by_level) > crossings(&first), "{}", crossings(&level_by_level));
    let lowest = |m: &[Move]| m.iter().filter(|m| !m.rapid).map(|m| m.p[2]).fold(0.0, f64::min);
    assert!((lowest(&first) - lowest(&level_by_level)).abs() < 1e-9, "both down to the bottom");
}

/// A chamfer goes round each edge the chosen way: climbing, an outer edge clockwise (as a
/// profile outside it) and a hole counterclockwise; conventional, the other way.
#[test]
fn a_chamfer_goes_round_its_edges_the_chosen_way() {
    let outer = Path::closed(rect([5.0, 5.0], 4.0, 4.0, 0.0));
    let mut hole = rect([5.0, 5.0], 1.0, 1.0, 0.0);
    hole.reverse();
    let mut o = chamfer_op();
    o.paths = vec![outer, Path::closed(hole)];
    let turning = |o: &Op| -> Vec<f64> {
        let moves = generate(o, M, &J, None).unwrap();
        let mut loops: Vec<Vec<P>> = Vec::new();
        for m in moves.iter() {
            if m.rapid {
                loops.push(Vec::new());
            } else if let Some(l) = loops.last_mut() {
                l.push([m.p[0], m.p[1]]);
            }
        }
        loops.into_iter().filter(|l| l.len() > 3).map(|l| signed_area(&l)).collect()
    };
    o.climb = true;
    let climb = turning(&o);
    // The outer edge (area 16) clockwise, the hole (area 1) counterclockwise.
    assert!(climb.iter().any(|a| *a < -10.0) && climb.iter().any(|a| *a > 0.5 && *a < 2.0), "{climb:?}");
    o.climb = false;
    let conventional = turning(&o);
    assert!(conventional.iter().any(|a| *a > 10.0) && conventional.iter().any(|a| *a < -0.5 && *a > -2.0), "{conventional:?}");
}

/// Thread milling in a half inch hole: helices a pitch a turn from the bottom to the top, the
/// last pass with the tool's edge at the outside diameter; right-hand counterclockwise going up.
#[test]
fn a_thread_is_milled_a_pitch_a_turn() {
    let mut o = blank_op(OpKind::Thread, "t".into(), tool("End Mill (0.125 inch)"), 0.25, vec![Path::closed(circle([5.0, 5.0], 0.25))]);
    o.tool.dia = 0.2;
    (o.thread_pitch, o.thread_passes, o.thread_inside) = (1.0 / 16.0, 2, true);
    let moves = generate(&o, M, &J, None).unwrap();
    let cut: Vec<[f64; 3]> = moves.iter().filter(|m| !m.rapid).map(|m| m.p).collect();
    let dist = |p: &[f64; 3]| (p[0] - 5.0).hypot(p[1] - 5.0);
    let outermost = cut.iter().map(dist).fold(0.0, f64::max);
    assert!((outermost - (0.25 - 0.1)).abs() < 1e-9, "the last pass reaches the outside diameter: {outermost}");
    let lowest = cut.iter().map(|p| p[2]).fold(0.0, f64::min);
    assert!((lowest + 0.25).abs() < 1e-9);
    // Along the last helix: up a pitch for each turn, counterclockwise.
    let helix: Vec<&[f64; 3]> = cut.iter().filter(|p| (dist(p) - 0.15).abs() < 1e-9).collect();
    let (a, b) = (helix[0], helix[18]);
    let turned = ((b[1] - 5.0).atan2(b[0] - 5.0) - (a[1] - 5.0).atan2(a[0] - 5.0)).rem_euclid(std::f64::consts::TAU);
    assert!((turned - std::f64::consts::FRAC_PI_2).abs() < 1e-6, "a quarter turn counterclockwise: {turned}");
    assert!(((b[2] - a[2]) - o.thread_pitch / 4.0).abs() < 1e-9, "up a quarter of the pitch");
    // Left-hand: the other way round.
    o.thread_left = true;
    let left: Vec<[f64; 3]> =
        generate(&o, M, &J, None).unwrap().iter().filter(|m| !m.rapid && (dist(&m.p) - 0.15).abs() < 1e-9).map(|m| m.p).collect();
    let turned =
        ((left[18][1] - 5.0).atan2(left[18][0] - 5.0) - (left[0][1] - 5.0).atan2(left[0][0] - 5.0)).rem_euclid(std::f64::consts::TAU);
    assert!((turned - 3.0 * std::f64::consts::FRAC_PI_2).abs() < 1e-6, "clockwise: {turned}");
    // A tool too wide for the hole is refused with the size it needs.
    o.tool.dia = 0.5;
    assert!(generate(&o, M, &J, None).unwrap_err().contains("too wide"));
}

/// A tool's name made from its pattern, with its own fields and variables.
#[test]
fn a_tool_is_named_from_its_pattern() {
    let mut t = tool("End Mill (0.25 inch)");
    assert_eq!(t.name_from_pattern(), None, "no pattern: the name typed");
    t.name_format = "{kind} {dia} {unit} {maker} {coating} {other}".into();
    t.name_values = "maker = Acme\ncoating=TiN\nnot a line".into();
    assert_eq!(t.name_from_pattern().unwrap(), "End Mill 0.25 inch Acme TiN {other}");
}

#[test]
fn empty_selection_is_explained() {
    assert!(generate(&op(OpKind::Profile, vec![]), M, &J, None).unwrap_err().contains("Select"));
    let open = op(OpKind::Pocket, vec![Path::open(vec![[0.0, 0.0], [1.0, 1.0]])]);
    assert!(generate(&open, M, &J, None).unwrap_err().contains("closed"));
}

#[test]
fn gcode_uses_units_origin_and_z_shift() {
    let o = op(OpKind::Drill, vec![Path::closed(circle([2.0, 3.0], 0.2))]);
    let moves = generate(&o, M, &J, None).unwrap();
    let t = o.tool.clone();
    let text = gcode(
        &[PostPath { name: "Drill 1", tool: &t, moves: &moves, dwell: 0.0, steps: None, notes: "", slow: None }],
        &PostSettings {
            inches: true,
            job_metric: false,
            origin: [1.0, 1.0],
            z_shift: 0.5,
            scale: 1.0,
            arcs: None,
            blend: None,
            home: M.home(),
            spin_up: 0.0,
        },
    );
    assert!(text.starts_with("(Written by Burin)\nG20"));
    assert!(text.contains("X1.0000 Y2.0000 Z0.0000"), "{text}");
    assert!(text.trim_end().ends_with("M30"));
    let mm = gcode(
        &[],
        &PostSettings {
            inches: false,
            job_metric: true,
            origin: [0.0, 0.0],
            z_shift: 0.0,
            scale: 1.0,
            arcs: None,
            blend: None,
            home: M.home(),
            spin_up: 0.0,
        },
    );
    assert!(mm.contains("G21"));
}

#[test]
fn estimate_counts_feed_and_rapid() {
    let t = tool("End Mill (0.25 inch)");
    let m = [Move { p: [0.0, 0.0, 0.0], rapid: true, join: false }, Move { p: [100.0, 0.0, 0.0], rapid: false, join: false }];
    // One minute of cutting counts double.
    assert!((estimate_seconds(&m, &t, 200.0, 0.0) - 120.0).abs() < 1e-6);
    let feed = t.feed;
    let plunge = t.plunge;
    let m = [
        Move { p: [0.0, 0.0, 1.0], rapid: true, join: false },
        // A fast move, then down, a pause, and up again at the fast rate.
        Move { p: [200.0, 0.0, 1.0], rapid: true, join: false },
        Move { p: [200.0, 0.0, -plunge], rapid: false, join: false },
        Move { p: [200.0, 0.0, 1.0], rapid: true, join: false },
    ];
    let lift = (plunge + 1.0) / 200.0;
    let down = (plunge + 1.0) / plunge;
    let expected = ((down + lift) * 60.0 * 2.0).trunc() + 60.0 + 3.0;
    assert!((estimate_seconds(&m, &t, 200.0, 3.0) - expected).abs() < 1e-6, "{feed}");
}

/// A long curved strip, like a groove for an LED ribbon: Burin goes on from ring to ring along
/// the walls where a lift and a plunge back down might otherwise come, so it may lift less, but
/// every move at depth keeps the tool's radius from the walls.
#[test]
fn a_curved_strip_pocket_keeps_off_the_walls_and_lifts_once_per_depth() {
    let (c, outer, inner) = ([5.0, 1.0], 4.0, 3.0);
    let mut pts: Vec<P> = (0..=72)
        .map(|i| {
            let a = std::f64::consts::PI * i as f64 / 72.0;
            [c[0] + outer * a.cos(), c[1] + outer * a.sin()]
        })
        .collect();
    pts.extend((0..=72).rev().map(|i| {
        let a = std::f64::consts::PI * i as f64 / 72.0;
        [c[0] + inner * a.cos(), c[1] + inner * a.sin()]
    }));
    let strip = Path::closed(pts);
    let o = op(OpKind::Pocket, vec![strip.clone()]);
    let m = generate(&o, M, &J, None).unwrap();
    let r = o.tool.dia / 2.0;
    let walls: Vec<(P, P)> = (0..strip.pts.len()).map(|i| (strip.pts[i], strip.pts[(i + 1) % strip.pts.len()])).collect();
    let mut closest = f64::MAX;
    for w in m.windows(2).filter(|w| !w[1].rapid && w[1].p[2] < 0.0) {
        let n = ((w[0].p[0] - w[1].p[0]).hypot(w[0].p[1] - w[1].p[1]) / 0.01).ceil().max(1.0) as usize;
        for k in 0..=n {
            let f = k as f64 / n as f64;
            let q = [w[0].p[0] + (w[1].p[0] - w[0].p[0]) * f, w[0].p[1] + (w[1].p[1] - w[0].p[1]) * f];
            assert!(crate::geom::inside_even_odd([&strip], q), "{q:?} left the strip");
            closest = walls.iter().map(|(a, b)| crate::geom::dist2_seg(q, *a, *b)).fold(closest, f64::min);
        }
    }
    assert!(closest.sqrt() > r - 0.001, "came within {:.4} of a wall, radius {r}", closest.sqrt());
    let mut depths: Vec<f64> = m.iter().filter(|m| !m.rapid && m.p[2] < 0.0).map(|m| m.p[2]).collect();
    depths.sort_by(f64::total_cmp);
    depths.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let lifts = m.windows(2).filter(|w| w[1].rapid && !w[0].rapid).count();
    assert!(lifts <= depths.len(), "{lifts} lifts over {} depths", depths.len());
}

#[test]
fn raster_rows_ramp_in_when_asked_and_plunge_otherwise() {
    let mut o = op(OpKind::Pocket, vec![Path::closed(rect([5.0, 5.0], 3.0, 2.0, 0.0))]);
    o.raster = true;
    o.profile_pass = ProfilePass::None;
    let plain = generate(&o, M, &J, None).unwrap();
    assert!(plunges(&plain) > 0);
    o.ramp = true;
    o.ramp_distance = 0.5;
    let ramped = generate(&o, M, &J, None).unwrap();
    assert_eq!(plunges(&ramped), 0, "every depth comes down a slope");
    let lowest = |m: &[Move]| m.iter().map(|m| m.p[2]).fold(0.0, f64::min);
    assert!((lowest(&ramped) - lowest(&plain)).abs() < 1e-9);
    // The slope is no steeper than its length allows: one pass depth over half an inch.
    let mut deepest = 0.0f64;
    for w in ramped.windows(2).filter(|w| !w[1].rapid) {
        if w[1].p[2] < deepest - 1e-9 {
            let run = (w[1].p[0] - w[0].p[0]).hypot(w[1].p[1] - w[0].p[1]);
            assert!(run >= 0.5 - 1e-9, "a ramp {run} long");
        }
        deepest = deepest.min(w[1].p[2]);
    }
}

/// The second raster (`_pkpdDo2ndRaster`) cuts the rows again across the first, at the angle
/// plus 90 degrees, after them, at every depth.
#[test]
fn a_second_raster_crosses_the_first() {
    let shape = Path::closed(rect([5.0, 5.0], 3.0, 2.0, 0.0));
    let mut o = op(OpKind::Pocket, vec![shape.clone()]);
    o.raster = true;
    o.raster_angle = 0.0;
    o.profile_pass = ProfilePass::None;
    let once = generate(&o, M, &J, None).unwrap();
    o.raster_second = true;
    let twice = generate(&o, M, &J, None).unwrap();
    let long = |m: &[Move], along_x: bool| {
        m.windows(2)
            .filter(|w| {
                !w[1].rapid && w[1].p[2] < 0.0 && {
                    let (dx, dy) = ((w[1].p[0] - w[0].p[0]).abs(), (w[1].p[1] - w[0].p[1]).abs());
                    if along_x {
                        dx > 1.0 && dy < 1e-9
                    } else {
                        dy > 1.0 && dx < 1e-9
                    }
                }
            })
            .count()
    };
    assert_eq!(long(&once, false), 0, "one raster: rows along X only");
    assert!(long(&twice, false) >= 4, "the second raster runs along Y");
    assert_eq!(long(&twice, true), long(&once, true), "the first rows are unchanged");
    // Each depth: rows along X, then along Y.
    let z = twice.iter().filter(|m| !m.rapid).map(|m| m.p[2]).fold(0.0, f64::min);
    let at: Vec<&Move> = twice.iter().filter(|m| !m.rapid && (m.p[2] - z).abs() < 1e-9).collect();
    let last_x = at.windows(2).rposition(|w| (w[1].p[0] - w[0].p[0]).abs() > 1.0 && (w[1].p[1] - w[0].p[1]).abs() < 1e-9).unwrap();
    let first_y = at.windows(2).position(|w| (w[1].p[1] - w[0].p[1]).abs() > 1.0 && (w[1].p[0] - w[0].p[0]).abs() < 1e-9).unwrap();
    assert!(last_x < first_y, "the rows across come after the first rows");
    let r = o.tool.dia / 2.0;
    let over = |m: &[Move]| {
        m.iter()
            .filter(|m| !m.rapid && m.p[2] < 0.0)
            .map(|m| ((m.p[0] - 5.0).abs() - (1.5 - r)).max((m.p[1] - 5.0).abs() - (1.0 - r)))
            .fold(f64::MIN, f64::max)
    };
    assert!(over(&twice) <= over(&once).max(0.0) + 1e-6, "no closer to the wall than the first rows go");
}

#[test]
fn pocket_raster_at_an_angle_stays_in_the_shape() {
    let mut o = op(OpKind::Pocket, vec![Path::closed(rect([5.0, 5.0], 3.0, 3.0, 0.0))]);
    o.raster = true;
    o.raster_angle = 45.0;
    o.profile_pass = ProfilePass::None;
    let cut = cuts(&generate(&o, M, &J, None).unwrap());
    assert!(cut.iter().filter(|p| p[2] < 0.0).all(|p| (p[0] - 5.0).abs() < 1.38 && (p[1] - 5.0).abs() < 1.38));
    let near_middle = cut
        .windows(2)
        .any(|w| w[0][2] < 0.0 && w[1][2] < 0.0 && crate::geom::dist2_seg([5.0, 5.0], [w[0][0], w[0][1]], [w[1][0], w[1][1]]) < 0.04);
    assert!(near_middle, "a raster row crosses the middle");
}

/// Going on to the next raster row without lifting is a join, as in the saved jobs:
/// at cutting speed, at one depth, between two cuts.
#[test]
fn raster_rows_are_linked_by_joins() {
    let mut o = op(OpKind::Pocket, vec![Path::closed(rect([5.0, 5.0], 3.0, 3.0, 0.0))]);
    o.raster = true;
    o.profile_pass = ProfilePass::None;
    let m = generate(&o, M, &J, None).unwrap();
    let joins: Vec<usize> = (1..m.len()).filter(|&i| m[i].join).collect();
    assert!(joins.len() >= 3, "{} joins", joins.len());
    for i in joins {
        assert!(!m[i].rapid && (m[i].p[2] - m[i - 1].p[2]).abs() < 1e-9, "across at one depth");
        assert_eq!(move_kind(m[i - 1].p, &m[i]), MoveKind::Join);
    }
    // Without them a fast move takes their place, or a cut: nothing else is marked.
    let plain = generate(&op(OpKind::Profile, vec![Path::closed(rect([5.0, 5.0], 3.0, 3.0, 0.0))]), M, &J, None).unwrap();
    assert!(plain.iter().all(|m| !m.join));
}

/// Raster rows go on to the next one along the pocket's edge,
/// however far that is, never coming closer to a wall than the tool's radius.
/// In a U, each prong is cleared on its own, so the rows lift once per depth, into the second prong.
#[test]
fn raster_rows_follow_the_edge_to_the_next_row() {
    let u = vec![[0.0, 0.0], [6.0, 0.0], [6.0, 5.0], [4.0, 5.0], [4.0, 1.5], [2.0, 1.5], [2.0, 5.0], [0.0, 5.0]];
    let mut o = op(OpKind::Pocket, vec![Path::closed(u.clone())]);
    o.raster = true;
    o.raster_angle = 0.0;
    o.profile_pass = ProfilePass::None;
    let m = generate(&o, M, &J, None).unwrap();
    let radius = o.tool.dia / 2.0;
    let wall = |p: [f64; 3]| {
        (0..u.len())
            .map(|i| {
                let (a, b) = (u[i], u[(i + 1) % u.len()]);
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                (a[0] + dx * t - p[0]).hypot(a[1] + dy * t - p[1])
            })
            .fold(f64::MAX, f64::min)
    };
    let mut joins = 0;
    for i in 1..m.len() {
        if m[i].join {
            joins += 1;
            for k in 0..=10 {
                let t = k as f64 / 10.0;
                let q = [m[i - 1].p[0] + (m[i].p[0] - m[i - 1].p[0]) * t, m[i - 1].p[1] + (m[i].p[1] - m[i - 1].p[1]) * t, 0.0];
                assert!(wall(q) >= radius - 0.02, "a link comes {} from a wall at {q:?}", wall(q));
            }
        }
    }
    let rows = (5.0 / (o.tool.dia * o.tool.stepover)).floor() as usize;
    let lifts = m.windows(2).filter(|w| w[1].rapid && w[1].p[2] > w[0].p[2] + 1e-9).count();
    assert!(joins >= rows, "{joins} links for about {rows} rows");
    let mut levels: Vec<f64> = m.iter().filter(|x| !x.rapid && x.p[2] < -1e-9).map(|x| x.p[2]).collect();
    levels.sort_by(|a, b| a.total_cmp(b));
    levels.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    // Per depth: one lift into the second prong, the corner clean-up after the rows, and the way
    // down to the next depth. Row by row across both prongs it was 145.
    assert!(lifts <= 5 * levels.len(), "{lifts} lifts over {} levels", levels.len());
}

/// After the rings, the corners they left are cut without lifting: across the cleared floor,
/// never closer to a wall than the tool's radius, and only one lift per pocket and depth.
#[test]
fn ring_pockets_finish_a_branch_before_lifting_to_the_next() {
    // Two squares joined by a neck: inside, the rings split in two. Cut level by level the tool
    // would lift at every level to cross the neck; branch by branch, once per depth.
    let shape = Path::closed(vec![
        [0.0, 0.0],
        [30.0, 0.0],
        [30.0, 12.5],
        [40.0, 12.5],
        [40.0, 0.0],
        [70.0, 0.0],
        [70.0, 30.0],
        [40.0, 30.0],
        [40.0, 17.5],
        [30.0, 17.5],
        [30.0, 30.0],
        [0.0, 30.0],
    ]);
    let o = op(OpKind::Pocket, vec![shape]);
    let m = generate(&o, M, &J, None).unwrap();
    let radius = o.tool.dia / 2.0;
    let field = Field::build(&o.paths, o.tool.dia, 400).unwrap();
    let mut levels: Vec<f64> = m.iter().filter(|x| !x.rapid && x.p[2] < -1e-9).map(|x| x.p[2]).collect();
    levels.sort_by(|a, b| a.total_cmp(b));
    levels.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    for i in 1..m.len() {
        if !m[i].rapid && !m[i - 1].rapid && (m[i].p[2] - m[i - 1].p[2]).abs() < 1e-9 {
            let q = [(m[i - 1].p[0] + m[i].p[0]) / 2.0, (m[i - 1].p[1] + m[i].p[1]) / 2.0];
            assert!(field.sample(q[0], q[1]) >= radius - 2.0 * field.cell, "{q:?} is {} from a wall", field.sample(q[0], q[1]));
        }
    }
    let lifts = m.windows(2).filter(|w| w[1].rapid && !w[0].rapid).count();
    assert!(lifts <= 2 * levels.len(), "{lifts} lifts for {} depths", levels.len());
}

#[test]
fn ring_pockets_reach_their_corners_without_lifting() {
    // A long thin triangle and an L: their sharp corners are where rings leave something.
    let shapes = vec![
        Path::closed(vec![[0.0, 0.0], [5.0, 0.0], [0.0, 2.2]]),
        Path::closed(vec![[6.0, 0.0], [9.5, 0.0], [9.5, 1.1], [7.2, 1.1], [7.2, 4.0], [6.0, 4.0]]),
    ];
    let mut o = op(OpKind::Pocket, shapes);
    // A wide stepover leaves the corners between rings.
    o.stepover = o.tool.dia * 0.85;
    let m = generate(&o, M, &J, None).unwrap();
    let radius = o.tool.dia / 2.0;
    let field = Field::build(&o.paths, o.tool.dia, 400).unwrap();
    let mut levels: Vec<f64> = m.iter().filter(|x| !x.rapid && x.p[2] < -1e-9).map(|x| x.p[2]).collect();
    levels.sort_by(|a, b| a.total_cmp(b));
    levels.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    // Every cut at one depth, corners included, keeps the tool off the walls.
    for i in 1..m.len() {
        if !m[i].rapid && (m[i].p[2] - m[i - 1].p[2]).abs() < 1e-9 && m[i].p[2] < -1e-9 {
            for k in 0..=20 {
                let t = k as f64 / 20.0;
                let q = [m[i - 1].p[0] + (m[i].p[0] - m[i - 1].p[0]) * t, m[i - 1].p[1] + (m[i].p[1] - m[i - 1].p[1]) * t];
                assert!(field.sample(q[0], q[1]) >= radius - 2.0 * field.cell, "{q:?} is {} from a wall", field.sample(q[0], q[1]));
            }
        }
    }
    let lifts = m.windows(2).filter(|w| w[1].rapid && !w[0].rapid).count();
    // Per depth: the L lifts once, to go on; the triangle twice, as its innermost ring is a
    // single point the rings go on from with a lift. None is for the corners.
    assert!(lifts <= 3 * levels.len(), "{lifts} lifts");
}

#[test]
fn rest_only_pocket_only_cuts_the_wall() {
    let mut o = op(OpKind::Pocket, vec![Path::closed(rect([5.0, 5.0], 3.0, 3.0, 0.0))]);
    o.rest_only = true;
    let cut = cuts(&generate(&o, M, &J, None).unwrap());
    assert!(cut.iter().filter(|p| p[2] < 0.0).all(|p| (p[0] - 5.0).abs().max((p[1] - 5.0).abs()) > 1.3));
}

#[test]
fn peck_drilling_goes_down_in_steps_with_dwell_in_the_file() {
    let mut o = op(OpKind::Drill, vec![Path::closed(circle([2.0, 3.0], 0.2))]);
    o.peck = true;
    o.retract_gap = 0.05;
    o.dwell = 0.5;
    let moves = generate(&o, M, &J, None).unwrap();
    let zs: Vec<f64> = cuts(&moves).iter().map(|p| p[2]).collect();
    assert_eq!(zs, vec![-0.125, -0.25, -0.375, -0.5]);
    let text = gcode(
        &[PostPath { name: "d", tool: &o.tool, moves: &moves, dwell: o.dwell, steps: None, notes: "", slow: None }],
        &PostSettings {
            inches: true,
            job_metric: false,
            origin: [0.0, 0.0],
            z_shift: 0.0,
            scale: 1.0,
            arcs: None,
            blend: None,
            home: M.home(),
            spin_up: 0.0,
        },
    );
    assert_eq!(text.matches("G4 P0.50").count(), 4, "{text}");
}

#[test]
fn engrave_fill_hatches_inside_the_shape() {
    let mut o = op(OpKind::Engrave, vec![Path::closed(rect([5.0, 5.0], 2.0, 2.0, 0.0))]);
    o.cut_depth = 0.01;
    o.stepover = 0.1;
    o.fill = true;
    o.hatch = true;
    o.cross_hatch = true;
    let cut = cuts(&generate(&o, M, &J, None).unwrap());
    assert!(cut.len() > 40);
    assert!(cut.iter().all(|p| (p[0] - 5.0).abs() <= 1.01 && (p[1] - 5.0).abs() <= 1.01));
    assert!(cut.iter().all(|p| (p[2] + 0.01).abs() < 1e-9));
}

#[test]
fn prism_reaches_its_depth_limit_and_full_depth_is_computed() {
    let shape = vec![Path::closed(rect([5.0, 5.0], 2.0, 2.0, 0.0))];
    let mut o = op(OpKind::Prism, shape.clone());
    o.tool = tool("V-Bit (90 deg 1.25 inch)");
    o.cut_depth = 0.3;
    let lowest = cuts(&generate(&o, M, &J, None).unwrap()).iter().map(|p| p[2]).fold(0.0, f64::min);
    assert!((lowest + 0.3).abs() < 1e-6, "{lowest}");
    assert!((widest_inside(&shape) - 1.0).abs() < 0.02);
}

#[test]
fn texture_makes_shallow_strokes_inside_its_depth_range() {
    let mut o = op(OpKind::Texture, vec![Path::closed(rect([5.0, 5.0], 4.0, 4.0, 0.0))]);
    o.tool = tool("Ball Nose (0.25 inch)");
    o.stepover = 0.1;
    let cut = cuts(&generate(&o, M, &J, None).unwrap());
    let lowest = cut.iter().map(|p| p[2]).fold(0.0, f64::min);
    assert!(lowest < -0.05 && lowest >= -o.tex_cut[1] - 1e-9, "{lowest}");
    assert!(cut.iter().all(|p| (p[0] - 5.0).abs() <= 2.0 && (p[1] - 5.0).abs() <= 2.0));
}

#[test]
fn moulding_follows_the_cross_section_along_the_rail() {
    let rail = Path::open(vec![[1.0, 5.0], [9.0, 5.0]]);
    let profile = Path::open(vec![[0.0, 0.0], [0.5, 0.25], [1.0, 0.0]]);
    let mut o = op(OpKind::Moulding, vec![rail, profile]);
    o.tool = tool("Ball Nose (0.125 inch)");
    o.stepover = 0.1;
    let cut = cuts(&generate(&o, M, &J, None).unwrap());
    let lowest = cut.iter().map(|p| p[2]).fold(0.0, f64::min);
    assert!((lowest + 0.25).abs() < 0.03, "edges are lowest: {lowest}");
    let middle = cut.iter().filter(|p| (p[1] - 5.0).abs() < 0.06).map(|p| p[2]).fold(-9.0, f64::max);
    assert!(middle > -0.03, "the crown is at the top: {middle}");
    let alone = op(OpKind::Moulding, vec![Path::open(vec![[1.0, 5.0], [9.0, 5.0]])]);
    assert!(generate(&alone, M, &J, None).unwrap_err().contains("rail"));
}

#[test]
fn model_boundary_limits_the_finish_pass() {
    let mut model = Grid::new(10.0, 10.0, 10_000, 0.0);
    let shape = vec![Path::closed(circle([5.0, 5.0], 2.0))];
    for iy in 0..model.ny {
        for ix in 0..model.nx {
            let (x, y) = (ix as f64 * model.cell - 5.0, iy as f64 * model.cell - 5.0);
            model.data[iy * model.nx + ix] = (0.2 - (x * x + y * y) * 0.05).max(0.0) as f32;
        }
    }
    let mut o = op(OpKind::Finish3D, shape);
    o.tool = tool("Ball Nose (0.125 inch)");
    o.raster = true;
    let cut = cuts(&generate(&o, M, &J, Some(&model)).unwrap());
    assert!(!cut.is_empty());
    assert!(cut.iter().all(|p| (p[0] - 5.0).hypot(p[1] - 5.0) <= 2.05), "stays on the model");
}

#[test]
fn gap_below_seats_the_model_on_the_bottom() {
    let m = M.with_gap_below(Some(0.1));
    assert!((m.model_top(0.5, 0.2) - 0.4).abs() < 1e-9);
    let above = M.with_gap_above(0.05);
    assert!((above.model_top(0.5, 0.2) - 0.25).abs() < 1e-9);
}

#[test]
fn tools_convert_between_units() {
    let inch = tool("End Mill (0.25 inch)");
    let mm = inch.in_units(true);
    assert!((mm.dia - 6.35).abs() < 1e-9 && mm.metric);
    assert_eq!(mm.label(), "End Mill (6.35 mm)");
    assert!((mm.in_units(false).dia - 0.25).abs() < 1e-9);
}

/// Reads G-code back the way a machine would, returning points along the path it follows.
/// A tool says which unit its own numbers are in. One kept in inches in a millimetre job (an old
/// or hand-edited file) has its rates put in millimetres before they are written: as they stand
/// they would be 25.4 times too slow, and a millimetre tool in an inch job 25.4 times too fast.
#[test]
fn a_tool_in_another_unit_than_the_job_is_written_in_the_jobs() {
    let inch = tool("End Mill (0.25 inch)");
    assert!(!inch.metric && inch.feed > inch.plunge);
    let moves = [
        Move { p: [0.0, 0.0, 5.0], rapid: true, join: false },
        Move { p: [0.0, 0.0, -1.0], rapid: false, join: false },
        Move { p: [10.0, 0.0, -1.0], rapid: false, join: false },
    ];
    let written = |tool: &Tool, job_metric: bool, inches: bool, scale: f64| {
        gcode(
            &[PostPath { name: "p", tool, moves: &moves, dwell: 0.0, steps: None, notes: "", slow: None }],
            &PostSettings {
                inches,
                job_metric,
                origin: [0.0, 0.0],
                z_shift: 0.0,
                scale,
                arcs: None,
                blend: None,
                home: M.home(),
                spin_up: 0.0,
            },
        )
    };
    // The rates a file states, in the order it states them: the plunge, then the cut.
    let rates = |text: &str| -> Vec<f64> { text.split_whitespace().filter_map(|w| w.strip_prefix('F')?.parse().ok()).collect() };
    let close = |got: Vec<f64>, plunge: f64, feed: f64| got.len() == 2 && (got[0] - plunge).abs() < 0.06 && (got[1] - feed).abs() < 0.06;
    // An inch tool in a millimetre job, written in millimetres: 25.4 times its own numbers.
    let mm = written(&inch, true, false, 1.0);
    assert!(close(rates(&mm), inch.plunge * 25.4, inch.feed * 25.4), "{mm}");
    // Byte for byte the file of the same tool converted beforehand.
    assert_eq!(mm, written(&inch.in_units(true), true, false, 1.0));
    // The same job written in inches: the tool's own numbers again.
    let back = written(&inch, true, true, 1.0 / 25.4);
    assert!(close(rates(&back), inch.plunge, inch.feed), "{back}");
    // A millimetre tool in an inch job.
    let metric = default_tools().into_iter().find(|t| t.metric && t.kind == ToolKind::EndMill).unwrap();
    let inch_job = written(&metric, false, true, 1.0);
    assert!(close(rates(&inch_job), metric.plunge / 25.4, metric.feed / 25.4), "{inch_job}");
    // A tool in the job's own unit is written as it is.
    assert!(close(rates(&written(&inch, false, true, 1.0)), inch.plunge, inch.feed));
    assert!(close(rates(&written(&metric, true, false, 1.0)), metric.plunge, metric.feed));
}

#[test]
fn a_file_with_arcs_follows_the_same_path_as_one_without() {
    let (text, moves, _) = profile_output(Some(0.0005), [0.0, 0.0]);
    let (plain, _, _) = profile_output(None, [0.0, 0.0]);
    assert!(text.lines().any(|l| l.starts_with("G2 ") || l.starts_with("G3 ")), "{text}");
    assert!(text.lines().count() * 3 < plain.lines().count(), "{} vs {}", text.lines().count(), plain.lines().count());
    // Every point the arcs pass through lies on the original path, at its height.
    let run = run_gcode(&text);
    let segs: Vec<_> = moves.windows(2).filter(|w| !w[1].rapid).map(|w| (w[0].p, w[1].p)).collect();
    for p in run.iter().step_by(3).filter(|p| p[2] < 0.0) {
        let best = segs
            .iter()
            .filter(|(a, b)| (a[2] - p[2]).abs() < 1e-3 && (b[2] - p[2]).abs() < 1e-3)
            .map(|(a, b)| crate::geom::dist2_seg([p[0], p[1]], [a[0], a[1]], [b[0], b[1]]))
            .fold(f64::MAX, f64::min)
            .sqrt();
        assert!(best < 0.002, "{p:?} strays by {best}");
    }
    // And it ends where the original ends.
    let (last, want) = (run[run.len() - 1], moves[moves.len() - 1].p);
    assert!((last[0] - want[0]).abs() < 1e-3 && (last[1] - want[1]).abs() < 1e-3 && (last[2] - want[2]).abs() < 1e-3);
}

#[test]
fn arcs_follow_the_chosen_origin_and_their_centres_stay_relative() {
    let (home, _, _) = profile_output(Some(0.0005), [0.0, 0.0]);
    let (moved, _, _) = profile_output(Some(0.0005), [1.0, 1.0]);
    let a = run_gcode(&home);
    let b = run_gcode(&moved);
    assert_eq!(a.len(), b.len());
    for (p, q) in a.iter().zip(&b).filter(|(p, _)| p[2] < 0.0) {
        assert!((p[0] - q[0] - 1.0).abs() < 2e-3 && (p[1] - q[1] - 1.0).abs() < 2e-3, "{p:?} {q:?}");
    }
}

#[test]
fn after_an_arc_the_next_straight_move_names_its_kind() {
    let (text, _, _) = profile_output(Some(0.0005), [0.0, 0.0]);
    let lines: Vec<&str> = text.lines().collect();
    for w in lines.windows(2) {
        if (w[0].starts_with("G2") || w[0].starts_with("G3")) && w[1].starts_with('X') {
            panic!("a bare line after an arc would be read as another arc: {} / {}", w[0], w[1]);
        }
    }
}

#[test]
fn hand_set_passes_are_used_only_for_the_depth_they_were_set_for() {
    let mut o = ring_op();
    o.cut_depth = 0.5;
    o.passes = vec![0.1, 0.3, 0.5];
    let z: std::collections::BTreeSet<i64> =
        cuts(&generate(&o, M, &J, None).unwrap()).iter().map(|p| (p[2] * 1000.0).round() as i64).collect();
    assert!(z.contains(&-100) && z.contains(&-300) && z.contains(&-500), "{z:?}");
    assert_eq!(pass_list(&o), [0.1, 0.3, 0.5]);
    // Changing the depth afterwards goes back to the tool's own passes.
    o.cut_depth = 0.4;
    assert_eq!(pass_list(&o), [0.4]);
}

#[test]
fn the_deepest_cut_is_known_for_each_kind() {
    let mut o = ring_op();
    o.cut_depth = 0.7;
    assert_eq!(deepest_cut(&o), 0.7);
    o.kind = OpKind::Finish3D;
    assert_eq!(deepest_cut(&o), 0.0, "a 3D finish depends on its model");
    o.kind = OpKind::VCarve;
    o.flat_depth = 0.2;
    o.start_depth = 0.1;
    assert!((deepest_cut(&o) - 0.3).abs() < 1e-9);
}

#[test]
fn a_ramp_can_be_set_by_angle_and_a_spiral_goes_all_the_way_round() {
    let mut o = ring_op();
    o.cut_depth = 0.5;
    o.ramp = true;
    o.ramp_by_angle = true;
    o.ramp_angle = 45.0;
    // At 45 degrees, half an inch down takes half an inch along.
    let c = first_cut(&generate(&o, M, &J, None).unwrap());
    let at = |x: f64, c: &[[f64; 3]]| c.iter().find(|p| (p[0] - x).abs() < 1e-9 && p[2] > -0.5 + 1e-9).is_some();
    assert!(c.iter().any(|p| (p[2] + 0.5).abs() < 1e-9));
    assert!(!at(9.9, &c));
    let down: Vec<_> = c.iter().filter(|p| p[2] > -0.499).collect();
    assert!(down.iter().all(|p| p[2] <= 0.0));
    // Spiral: only at the end of the whole way round does it reach full depth.
    o.ramp_by_angle = false;
    o.ramp_kind = RampKind::Spiral;
    let c = first_cut(&generate(&o, M, &J, None).unwrap());
    let first_full = c.iter().position(|p| (p[2] + 0.5).abs() < 1e-9).unwrap();
    // The corners passed on the way down are all still shallower.
    let corners_on_the_way =
        c[..first_full].iter().filter(|p| ((p[0] - 5.0).abs() - 2.0).abs() < 1e-9 && ((p[1] - 5.0).abs() - 2.0).abs() < 1e-9).count();
    assert!(corners_on_the_way >= 4, "{corners_on_the_way} in {:?}", &c[..first_full]);
}

#[test]
fn a_zig_zag_goes_down_forward_and_back_before_cutting() {
    let mut o = ring_op();
    o.cut_depth = 0.5;
    o.ramp = true;
    o.ramp_distance = 1.0;
    o.ramp_kind = RampKind::ZigZag;
    o.start_at = StartAt::Keep;
    let c = first_cut(&generate(&o, M, &J, None).unwrap());
    // Start at the first point at the top; 1 along at half depth; back at full depth.
    let start = c[0];
    let turn = c.iter().position(|p| (p[2] + 0.25).abs() < 1e-9).expect("half way down");
    assert!(((c[turn][0] - start[0]).hypot(c[turn][1] - start[1]) - 1.0).abs() < 1e-9, "{:?}", c[turn]);
    let back = c[turn + 1];
    assert!((back[0] - start[0]).abs() < 1e-9 && (back[1] - start[1]).abs() < 1e-9 && (back[2] + 0.5).abs() < 1e-9, "{back:?}");
}

/// In a hole hardly wider than the tool, a lead is shortened until the tool stays inside
/// the hole, and left out when no length fits: the saved jobs' 5.2 mm hole with a 3.175 mm
/// tool takes 1.75 of a 2.5 lead, and a circular lead of radius 5 into a 5 mm hole none.
#[test]
fn a_lead_into_a_small_hole_is_shortened_or_left_out() {
    let hole = |r: f64| {
        let mut o = op(OpKind::Profile, vec![Path::closed(circle([20.0, 20.0], r))]);
        o.tool.dia = 3.175;
        o.tool.pass_depth = 10.0;
        o.cut_depth = 1.0;
        o.side = Side::Inside;
        o.lead = true;
        o.lead_distance = 2.5;
        o.lead_angle = 90.0;
        o.lead_circular = false;
        o
    };
    let far_from_centre = |o: &Op| {
        let moves = generate(o, M, &J, None).unwrap();
        let c = cuts(&moves);
        (c[0][0] - 20.0).hypot(c[0][1] - 20.0)
    };
    // A wide hole keeps the whole lead: it starts 2.5 in from the loop.
    let wide = hole(6.0);
    assert!((far_from_centre(&wide) - (6.0 - 1.5875 - 2.5)).abs() < 0.05, "{}", far_from_centre(&wide));
    // In the 5.2 mm hole the loop has a radius of 1.0125, and the lead comes in 1.75 of it.
    let small = hole(2.6);
    assert!((far_from_centre(&small) - (1.75 - 1.0125)).abs() < 0.05, "{}", far_from_centre(&small));
    // A circular lead too big for a 5 mm hole is left out: the cut starts on the loop.
    let mut tiny = hole(2.5);
    tiny.allowance = -0.3;
    tiny.lead_circular = true;
    tiny.lead_radius = 5.0;
    tiny.lead_distance = 7.0;
    assert!((far_from_centre(&tiny) - (2.5 - 1.5875 + 0.3)).abs() < 0.05, "{}", far_from_centre(&tiny));
}

#[test]
fn a_lead_comes_in_from_the_waste_side() {
    // Starting at the middle of the top edge.
    let moves = generate(&lead_op(Side::Outside), M, &J, None).unwrap();
    let c = cuts(&moves);
    let lead_start = c[0];
    assert!(lead_start[1] > 7.125 + 0.25, "from above the top, outside the part: {lead_start:?}");
    let moves = generate(&lead_op(Side::Inside), M, &J, None).unwrap();
    let lead_start = cuts(&moves)[0];
    assert!(lead_start[1] < 6.875 - 0.25, "from below the top edge, inside it: {lead_start:?}");
}

#[test]
fn a_straight_lead_at_90_is_square_and_at_0_runs_along_the_cut() {
    let mut o = lead_op(Side::Outside);
    let c = cuts(&generate(&o, M, &J, None).unwrap());
    let (a, b) = (c[0], c[1]);
    assert!((a[0] - b[0]).abs() < 1e-3, "straight down onto the edge: {a:?} {b:?}");
    assert!(((a[1] - b[1]).abs() - 0.5).abs() < 1e-3);
    o.lead_angle = 0.0;
    let c = cuts(&generate(&o, M, &J, None).unwrap());
    assert!((c[0][1] - c[1][1]).abs() < 1e-3, "in line with the edge: {:?} {:?}", c[0], c[1]);
}

#[test]
fn a_circular_lead_is_tangent_to_the_cut() {
    let mut o = lead_op(Side::Outside);
    o.lead_circular = true;
    o.lead_radius = 0.5;
    o.lead_distance = 0.75;
    let c = cuts(&generate(&o, M, &J, None).unwrap());
    // Several points on the arc, all the radius from one centre above the edge.
    let start_of_cut = c.iter().position(|p| (p[1] - 7.125).abs() < 1e-3 && (p[0] - 5.0).abs() < 1e-3).unwrap();
    assert!(start_of_cut >= 3, "{start_of_cut}");
    let centre = [5.0, 7.625];
    for p in &c[..start_of_cut] {
        assert!(((p[0] - centre[0]).hypot(p[1] - centre[1]) - 0.5).abs() < 1e-3, "{p:?}");
    }
}

#[test]
fn a_lead_out_and_an_overcut_carry_on_past_the_start() {
    let mut o = lead_op(Side::Outside);
    o.overcut = 0.3;
    o.lead_out = true;
    let c = cuts(&generate(&o, M, &J, None).unwrap());
    let start = c[1];
    let last_visit = c.iter().rposition(|p| (p[0] - start[0]).abs() < 1e-3 && (p[1] - start[1]).abs() < 1e-3).unwrap();
    let after = &c[last_visit + 1..];
    assert!(after.len() >= 2, "{after:?}");
    let on_edge = after.iter().filter(|p| (p[1] - start[1]).abs() < 1e-3).map(|p| (p[0] - start[0]).abs()).fold(0.0, f64::max);
    assert!((on_edge - 0.3).abs() < 1e-3, "runs on by the overcut: {on_edge}");
    let (end, away) = (after[after.len() - 2], after[after.len() - 1]);
    assert!(away[1] > end[1] + 0.4, "and leaves on the waste side: {end:?} {away:?}");
}

#[test]
fn a_ramp_can_run_down_the_lead() {
    let mut o = lead_op(Side::Outside);
    o.ramp = true;
    o.ramp_on_lead = true;
    o.lead_circular = true;
    o.lead_radius = 0.5;
    o.lead_distance = 0.75;
    let c = cuts(&generate(&o, M, &J, None).unwrap());
    assert!(c[0][2].abs() < 1e-9, "starts at the surface: {:?}", c[0]);
    let start = c.iter().position(|p| (p[1] - 7.125).abs() < 1e-3 && (p[0] - 5.0).abs() < 1e-3).unwrap();
    assert!((c[start][2] + 0.25).abs() < 1e-9, "at depth when it reaches the cut");
    assert!(c[1..start].windows(2).all(|w| w[1][2] <= w[0][2]), "going down all the way");
}

#[test]
fn a_zig_zag_on_the_lead_goes_most_of_the_way_along_it_and_back() {
    let mut o = lead_op(Side::Outside);
    o.ramp = true;
    o.ramp_on_lead = true;
    o.ramp_kind = RampKind::ZigZag;
    o.lead_circular = false;
    o.lead_distance = 0.8;
    let c = cuts(&generate(&o, M, &J, None).unwrap());
    let first = c[0];
    assert!(first[2].abs() < 1e-9, "starts at the surface: {first:?}");
    let turn = c[1];
    let gone = (turn[0] - first[0]).hypot(turn[1] - first[1]);
    assert!((gone - 0.8 * 0.95).abs() < 1e-6, "95% of the lead: {gone}");
    assert!((turn[2] + 0.125).abs() < 1e-9, "half way down there: {turn:?}");
    assert!(
        (c[2][0] - first[0]).abs() < 1e-9 && (c[2][1] - first[1]).abs() < 1e-9 && (c[2][2] + 0.25).abs() < 1e-9,
        "back at the start, at depth: {:?}",
        c[2]
    );
}

#[test]
fn the_order_with_the_least_travel_of_those_ticked_is_used() {
    // A column of shapes: bottom to top wins over left to right, whatever order they came in.
    let mut o = op(OpKind::Profile, squares(&[[2.0, 8.0], [2.02, 2.0], [1.98, 5.0]]));
    o.cut_depth = 0.1;
    o.side = Side::On;
    o.order_choices = Some(OrderChoices { selection: false, left_to_right: true, bottom_to_top: true, grid: false, shortest: false });
    let order = |o: &Op| -> Vec<i64> {
        let c = cuts(&generate(o, M, &J, None).unwrap());
        let mut out: Vec<i64> = Vec::new();
        for p in c {
            let row = (p[1] / 3.0).round() as i64;
            if out.last() != Some(&row) {
                out.push(row);
            }
        }
        out
    };
    assert_eq!(order(&o), [1, 2, 3], "bottom to top");
    o.order_choices = Some(OrderChoices { selection: true, left_to_right: false, bottom_to_top: false, grid: false, shortest: false });
    assert_eq!(order(&o), [3, 1, 2], "as they were selected");
}

#[test]
fn nothing_ticked_tries_the_same_three_as_the_default() {
    let shapes = squares(&[[2.0, 8.0], [8.0, 2.0], [5.0, 5.0], [2.0, 2.0], [8.0, 8.0]]);
    let mut o = op(OpKind::Profile, shapes);
    o.cut_depth = 0.1;
    o.side = Side::On;
    o.order_choices = Some(OrderChoices::default());
    let usual = cuts(&generate(&o, M, &J, None).unwrap());
    o.order_choices = Some(OrderChoices { selection: false, left_to_right: false, bottom_to_top: false, grid: false, shortest: false });
    assert_eq!(cuts(&generate(&o, M, &J, None).unwrap()), usual);
}

#[test]
fn cells_are_a_size_worked_out_from_the_typical_shape() {
    let box_at = |x: f64, y: f64, size: f64| Placed { start: [x, y], end: [x, y], lo: [x, y], hi: [x + size, y + size] };
    // Fewer than four: all in one.
    let few = [box_at(0.0, 0.0, 1.0), box_at(9.0, 9.0, 1.0)];
    assert_eq!(cell_counts(&few, &[0, 1], 30.0, 30.0), (1, 1));
    // Twenty shapes of size 2, with one huge and one tiny that don't count: cells of 1.5 x 2.
    let mut many: Vec<Placed> = (0..18).map(|i| box_at(i as f64, 0.0, 2.0)).collect();
    many.push(box_at(0.0, 0.0, 500.0));
    many.push(box_at(0.0, 0.0, 0.001));
    let all: Vec<usize> = (0..many.len()).collect();
    assert_eq!(cell_counts(&many, &all, 30.0, 15.0), (10, 5));
    // No size to go by, and no more than the most there can be.
    let points: Vec<Placed> = (0..5).map(|i| box_at(i as f64, 0.0, 0.0)).collect();
    assert_eq!(cell_counts(&points, &[0, 1, 2, 3, 4], 30.0, 30.0), (20, 20));
    assert_eq!(cell_counts(&many, &all, 3000.0, 15.0), (200, 5));
}

#[test]
fn left_to_right_goes_up_one_column_and_down_the_next() {
    let spots: Vec<Placed> = [[1.0, 1.0], [1.0, 9.0], [9.0, 9.0], [9.0, 1.0], [5.0, 1.0], [5.0, 9.0]]
        .iter()
        .map(|s: &P| Placed { start: *s, end: *s, lo: *s, hi: [s[0] + 2.5, s[1] + 2.5] })
        .collect();
    let level: Vec<usize> = (0..spots.len()).collect();
    assert_eq!(swept(&spots, &level, Sweep::LeftToRight, [0.0, 0.0]), [0, 1, 5, 4, 3, 2]);
    // The row between them has nothing in it, so the top row goes the same way as the bottom.
    assert_eq!(swept(&spots, &level, Sweep::BottomToTop, [0.0, 0.0]), [0, 4, 3, 1, 5, 2]);
}

#[test]
fn passes_follow_the_tools_pass_depth() {
    // Near enough to one pass is one pass, up to 1% over.
    assert_eq!(passes_for(10.0, 10.0, false), [10.0]);
    assert_eq!(passes_for(10.05, 10.0, false), [10.05]);
    assert_eq!(passes_for(10.2, 10.0, false), [10.2], "too little left over to be worth a second pass");
    // Up to a tenth of a pass left over is shared out, not given a pass of its own.
    assert_eq!(passes_for(20.5, 10.0, false).len(), 2);
    assert_eq!(passes_for(21.5, 10.0, false).len(), 3);
    // Keeping exactly to the pass depth leaves the rest for a short last pass.
    assert_eq!(passes_for(21.5, 10.0, true), [10.0, 20.0, 21.5]);
    assert_eq!(passes_for(20.05, 10.0, true).len(), 2, "under 1% left over isn't worth a pass");
    assert_eq!(passes_for(5.0, 0.0, false), [5.0]);
}

#[test]
fn a_last_pass_thickness_is_left_for_the_end() {
    assert_eq!(passes_with_last(21.0, 10.0, 1.0), [10.0, 20.0, 21.0]);
    assert_eq!(passes_with_last(5.0, 10.0, 8.0), [5.0], "more than the whole depth");
    // As thick as the whole depth: no pass at the top that would cut nothing.
    assert_eq!(passes_with_last(1.0, 2.0, 1.0), [1.0], "the whole depth");
    assert_eq!(passes_with_last(21.5, 10.0, 0.0).len(), 3);
}

#[test]
fn a_grid_goes_on_to_the_nearest_cell_each_time() {
    // The rows are further apart than the columns, so it goes along one and back along the next.
    let mut o = op(OpKind::Profile, squares(&[[2.0, 2.0], [4.0, 2.0], [6.0, 2.0], [2.0, 5.0], [4.0, 5.0], [6.0, 5.0]]));
    o.cut_depth = 0.1;
    o.side = Side::On;
    o.order_choices = Some(OrderChoices { selection: false, left_to_right: false, bottom_to_top: false, grid: true, shortest: false });
    let c = cuts(&generate(&o, M, &J, None).unwrap());
    let mut seq: Vec<(i64, i64)> = Vec::new();
    for p in c {
        let k = ((p[0] / 2.0).round() as i64, (p[1] / 2.5).round() as i64);
        if seq.last() != Some(&k) {
            seq.push(k);
        }
    }
    assert_eq!(seq, [(1, 1), (2, 1), (3, 1), (3, 2), (2, 2), (1, 2)]);
}

#[test]
fn the_start_can_go_to_any_point_on_a_loop() {
    let path = rect([5.0, 5.0], 4.0, 2.0, 0.0);
    let mut near = path.clone();
    start_loop_near_point(&mut near, spot_on_box(&path, 0).unwrap());
    assert_eq!(near[0], [3.0, 6.0], "top left");
    let mut mid = path.clone();
    start_loop_near_point(&mut mid, spot_on_box(&path, 5).unwrap());
    assert_eq!(mid[0], [5.0, 4.0], "middle of the bottom, a new point on the side");
    assert_eq!(mid.len(), 5);
}

#[test]
fn a_worked_out_loop_starts_level_with_the_start_of_its_shape() {
    // A shape drawn from the middle of its right side, cut outside it.
    let mut shape = rect([50.0, 50.0], 40.0, 40.0, 0.0);
    start_loop_near_point(&mut shape, [70.0, 50.0]);
    assert_eq!(shape[0], [70.0, 50.0]);
    let mut o = op(OpKind::Profile, vec![Path::closed(shape)]);
    o.tool.pass_depth = 10.0;
    o.cut_depth = 0.1;
    o.side = Side::Outside;
    o.start_at = StartAt::Keep;
    let first = cuts(&generate(&o, M, &J, None).unwrap())[0];
    assert!((first[0] - 70.125).abs() < 0.01 && (first[1] - 50.0).abs() < 1e-6, "{first:?}");
}

#[test]
fn sharp_corners_reach_the_true_corner_of_the_offset() {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([5.0, 5.0], 4.0, 4.0, 0.0))]);
    o.tool.pass_depth = 10.0;
    o.cut_depth = 0.25;
    o.side = Side::Outside;
    let far = |o: &Op| cuts(&generate(o, M, &J, None).unwrap()).iter().map(|p| (p[0] - 5.0).hypot(p[1] - 5.0)).fold(0.0, f64::max);
    let round = far(&o);
    o.sharp_corners = true;
    let sharp = far(&o);
    let corner = 2.125f64.hypot(2.125);
    assert!((sharp - corner).abs() < 1e-6, "{sharp} vs {corner}");
    assert!(round < corner - 0.02, "the tool's roundness otherwise: {round}");
    // Shapes inside each other keep the safe rounded way.
    o.paths.push(Path::closed(rect([5.0, 5.0], 1.0, 1.0, 0.0)));
    assert!(far(&o) < corner - 0.02);
}

#[test]
fn an_open_line_can_be_cut_there_and_back_without_lifting() {
    let line = vec![Path::open(vec![[2.0, 2.0], [8.0, 2.0]])];
    let mut o = op(OpKind::Profile, line);
    o.side = Side::On;
    o.tool.pass_depth = 0.25;
    o.cut_depth = 0.75;
    let start = |m: &[Move]| m.iter().filter(|m| !m.rapid && m.p[2] < -1e-9).map(|m| m.p).collect::<Vec<_>>();
    let one_way = generate(&o, M, &J, None).unwrap();
    let (first, last) = (start(&one_way)[0], *start(&one_way).last().unwrap());
    assert!((first[0] - last[0]).abs() > 5.0, "each pass goes the same way: {first:?} {last:?}");
    assert!(one_way.iter().filter(|m| m.rapid).count() > 4, "and lifts to go back");

    o.zigzag_open = true;
    let both = generate(&o, M, &J, None).unwrap();
    let cuts = start(&both);
    let at_depth = |z: f64| cuts.iter().filter(|p| (p[2] - z).abs() < 1e-9).map(|p| p[0]).collect::<Vec<_>>();
    assert_eq!(*at_depth(-0.25).last().unwrap(), 8.0);
    assert_eq!(*at_depth(-0.5).last().unwrap(), 2.0, "the second pass comes back");
    assert_eq!(*at_depth(-0.75).last().unwrap(), 8.0);
    // Nothing fast between the first cut and the last.
    let a = both.iter().position(|m| !m.rapid && m.p[2] < -1e-9).unwrap();
    let b = both.iter().rposition(|m| !m.rapid && m.p[2] < -1e-9).unwrap();
    assert!(both[a..=b].iter().all(|m| !m.rapid), "{:?}", &both[a..=b]);
}

#[test]
fn a_closed_shape_is_not_cut_there_and_back() {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([5.0, 5.0], 4.0, 4.0, 0.0))]);
    o.side = Side::Outside;
    o.tool.pass_depth = 0.25;
    o.cut_depth = 0.75;
    let plain = generate(&o, M, &J, None).unwrap();
    o.zigzag_open = true;
    assert_eq!(generate(&o, M, &J, None).unwrap(), plain);
}

#[test]
fn a_tab_keeps_its_whole_length_after_the_width_of_the_tool() {
    let mut o = ring_op();
    o.start_at = StartAt::Keep;
    o.cut_depth = 0.5;
    o.tabs = true;
    o.tab_count = 4;
    o.tab_length = 0.5;
    o.tab_thickness = 0.1;
    let moves = generate(&o, M, &J, None).unwrap();
    let top = -(o.cut_depth - o.tab_thickness);
    // The lengths the tool travels at the top of a tab.
    let (mut spans, mut run) = (Vec::new(), 0.0);
    for w in moves.windows(2) {
        if !w[1].rapid && (w[0].p[2] - top).abs() < 1e-9 && (w[1].p[2] - top).abs() < 1e-9 {
            run += (w[0].p[0] - w[1].p[0]).hypot(w[0].p[1] - w[1].p[1]);
        } else {
            if run > 0.0 {
                spans.push(run);
            }
            run = 0.0;
        }
    }
    assert_eq!(spans.len(), 4, "{spans:?}");
    for s in &spans {
        assert!((s - (o.tab_length + o.tool.dia)).abs() < 1e-6, "{spans:?}");
    }
}

#[test]
fn ramps_and_overcuts_leave_the_tabs_standing() {
    for kind in [RampKind::Smooth, RampKind::ZigZag, RampKind::Spiral] {
        let mut o = ring_op();
        o.start_at = StartAt::Keep;
        o.cut_depth = 0.5;
        o.tabs = true;
        o.tab_count = 4;
        o.tab_length = 0.5;
        o.tab_thickness = 0.1;
        o.ramp = true;
        o.ramp_kind = kind;
        o.ramp_distance = 100.0;
        o.overcut = 100.0;
        let c = cuts(&generate(&o, M, &J, None).unwrap());
        // A square of 4 from its corner, with a tab in the middle of each side.
        let spot = |p: &[f64; 3]| {
            let (dx, dy) = ((p[0] - 5.0).abs(), (p[1] - 5.0).abs());
            (dx.max(dy) - 2.0).abs() < 1e-6 && dx.min(dy) < 0.25 - 1e-6
        };
        let bad: Vec<_> = c.iter().filter(|p| spot(p) && in_a_tab(p, &o)).collect();
        assert!(bad.is_empty(), "{kind:?} went through a tab: {bad:?}");
        assert!(c.iter().any(|p| (p[2] + 0.5).abs() < 1e-9), "{kind:?} still reaches full depth");
    }
}

/// Ramps in passes: the tool never leaves the loop's line between passes; a straight ramp's next pass ramps on
/// from where the last ended; a zig-zag goes along the loop and back; a spiral comes down with
/// no lap between depths and one at the bottom.
#[test]
fn ramps_stay_on_the_loop_and_follow_on_from_pass_to_pass() {
    let on_square = |p: &[f64; 3]| {
        let (dx, dy) = ((p[0] - 5.0).abs(), (p[1] - 5.0).abs());
        (dx.max(dy) - 2.0).abs() < 1e-6
    };
    let length = |c: &[[f64; 3]]| c.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum::<f64>();
    for kind in [RampKind::Smooth, RampKind::ZigZag, RampKind::Spiral] {
        let mut o = ring_op();
        o.start_at = StartAt::Keep;
        o.tool.pass_depth = 1.0;
        o.cut_depth = 3.0;
        o.ramp = true;
        o.ramp_kind = kind;
        o.ramp_distance = 5.0;
        o.overcut = 0.0;
        let c = cuts(&generate(&o, M, &J, None).unwrap());
        // Every point on the square, and every move along one of its sides.
        assert!(c.iter().all(on_square), "{kind:?} left the loop");
        assert!(c.windows(2).all(|w| (w[0][0] - w[1][0]).abs() < 1e-9 || (w[0][1] - w[1][1]).abs() < 1e-9), "{kind:?} cut across");
        let expected = match kind {
            // Each pass a ramp of 5 then a lap of 16.
            RampKind::Smooth => 3.0 * (5.0 + 16.0),
            // Each pass 5 there and 5 back, then a lap.
            RampKind::ZigZag => 3.0 * (10.0 + 16.0),
            // Three laps down, one at the bottom.
            RampKind::Spiral => 4.0 * 16.0,
        };
        assert!((length(&c) - expected).abs() < 1e-6, "{kind:?}: {} against {expected}", length(&c));
    }
}

/// Tabs put on the drawing stand where they were put, centred on the loop at the place
/// nearest each, tab length plus the tool's width long; a loop starting on one comes down
/// only to its top there.
#[test]
fn tabs_put_on_the_drawing_stand_where_they_were_put() {
    let mut o = ring_op();
    o.start_at = StartAt::Keep;
    o.cut_depth = 0.5;
    o.tabs = true;
    o.tab_length = 0.5;
    o.tab_thickness = 0.1;
    o.tab_spots = vec![[5.0, 3.0], [3.0, 3.2]];
    let c = cuts(&generate(&o, M, &J, None).unwrap());
    let up: Vec<&[f64; 3]> = c.iter().filter(|p| (p[2] + 0.4).abs() < 1e-9).collect();
    assert!(!up.is_empty());
    let tab_reach = o.tab_length + o.tool.dia;
    for p in &up {
        let near_first = (p[1] - 3.0).abs() < 1e-9 && (p[0] - 5.0).abs() <= tab_reach / 2.0 + 1e-9;
        let near_second = (p[0] - 3.0).abs() < 1e-9 && (p[1] - 3.2).abs() <= tab_reach / 2.0 + 1e-9
            || (p[1] - 3.0).abs() < 1e-9 && p[0] <= 3.0 + tab_reach / 2.0;
        assert!(near_first || near_second, "up at {p:?}, away from the tabs put");
    }
    // Down to full depth elsewhere.
    assert!(c.iter().any(|p| (p[2] + 0.5).abs() < 1e-9 && (p[1] - 7.0).abs() < 1e-9));
}

#[test]
fn square_corners_give_way_where_they_would_cut_into_the_part() {
    // A notch 0.1 wide, in a shape cut with a 0.25 tool.
    let notched = vec![[3.0, 3.0], [7.0, 3.0], [7.0, 7.0], [5.05, 7.0], [5.05, 5.0], [4.95, 5.0], [4.95, 7.0], [3.0, 7.0]];
    let mut o = op(OpKind::Profile, vec![Path::closed(notched)]);
    o.tool.pass_depth = 10.0;
    o.cut_depth = 0.25;
    o.side = Side::Outside;
    o.sharp_corners = true;
    let c = cuts(&generate(&o, M, &J, None).unwrap());
    for p in &c {
        assert!(distance_to_path([p[0], p[1]], &o.paths[0]) > 0.125 - 0.01, "into the part at {p:?}");
    }
    // A neighbour too close is the same.
    let mut o = op(OpKind::Profile, squares(&[[3.0, 3.0], [3.7, 3.0]]));
    o.tool.pass_depth = 10.0;
    o.cut_depth = 0.25;
    o.side = Side::Outside;
    o.sharp_corners = true;
    let c = cuts(&generate(&o, M, &J, None).unwrap());
    for p in &c {
        for s in &o.paths {
            assert!(distance_to_path([p[0], p[1]], s) > 0.125 - 0.01, "into a neighbour at {p:?}");
        }
    }
}

#[test]
fn holes_are_cut_before_the_part_around_them() {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([5.0, 5.0], 6.0, 6.0, 0.0)), Path::closed(rect([5.0, 5.0], 1.0, 1.0, 0.0))]);
    o.tool.pass_depth = 10.0;
    o.cut_depth = 0.25;
    o.side = Side::On;
    let c = cuts(&generate(&o, M, &J, None).unwrap());
    let near_middle = |p: &[f64; 3]| (p[0] - 5.0).abs() < 1.0 && (p[1] - 5.0).abs() < 1.0;
    assert!(near_middle(&c[0]), "the hole first: {:?}", c[0]);
    assert!(!near_middle(c.last().unwrap()));
    // Whatever order the shapes are chosen in.
    o.order_choices = Some(OrderChoices { selection: true, left_to_right: false, bottom_to_top: false, grid: false, shortest: false });
    let c = cuts(&generate(&o, M, &J, None).unwrap());
    assert!(near_middle(&c[0]));
}

#[test]
fn worked_out_outlines_follow_the_order_shapes_were_clicked() {
    let mut o = op(OpKind::Profile, squares(&[[8.0, 5.0], [2.0, 5.0], [5.0, 5.0]]));
    o.tool.pass_depth = 10.0;
    o.cut_depth = 0.25;
    o.side = Side::Outside;
    o.order_choices = Some(OrderChoices { selection: true, left_to_right: false, bottom_to_top: false, grid: false, shortest: false });
    let c = cuts(&generate(&o, M, &J, None).unwrap());
    let mut seq: Vec<i64> = Vec::new();
    for p in c {
        let k = (p[0] / 3.0).round() as i64;
        if seq.last() != Some(&k) {
            seq.push(k);
        }
    }
    assert_eq!(seq, [3, 1, 2]);
}

#[test]
fn the_time_follows_acceleration() {
    let mut tool = default_tools().remove(0);
    tool.feed = 600.0;
    tool.plunge = 600.0;
    let mv = |x: f64, y: f64| Move { p: [x, y, -1.0], rapid: false, join: false };
    // A straight 100 long at 10 a second: 10 s, plus the time to speed up and slow down.
    let straight = [mv(0.0, 0.0), mv(50.0, 0.0), mv(100.0, 0.0)];
    let t = estimate_moving(&straight, &tool, 6000.0, 0.0, 100.0, 0.0, None);
    assert!((t - (10.0 + 10.0 / 100.0)).abs() < 1e-6, "{t}");
    // A square: it stops at each corner, so it takes longer than its length alone.
    let square = [mv(0.0, 0.0), mv(25.0, 0.0), mv(25.0, 25.0), mv(0.0, 25.0), mv(0.0, 0.0)];
    let t2 = estimate_moving(&square, &tool, 6000.0, 0.0, 100.0, 0.0, None);
    assert!((t2 - (10.0 + 4.0 * 0.1)).abs() < 1e-6, "{t2}");
    // A gentle curve keeps its speed.
    let curve: Vec<Move> = (0..=100)
        .map(|k| {
            let a = k as f64 / 100.0 * 0.5;
            mv(100.0 * a.cos(), 100.0 * a.sin())
        })
        .collect();
    let len: f64 = curve.windows(2).map(|w| (w[1].p[0] - w[0].p[0]).hypot(w[1].p[1] - w[0].p[1])).sum();
    let t3 = estimate_moving(&curve, &tool, 6000.0, 0.0, 100.0, 0.0, None);
    assert!(t3 < len / 10.0 + 0.2, "{t3} vs {}", len / 10.0);
    // A machine slower than the feed caps it.
    let t4 = estimate_moving(&straight, &tool, 6000.0, 300.0, 100.0, 0.0, None);
    assert!((t4 - (20.0 + 5.0 / 100.0)).abs() < 1e-6, "{t4}");
}

#[test]
fn small_holes_on_a_big_sheet_are_all_cut() {
    // A 4 wide hole with a 3.125 tool leaves it very little room, 1100 away from the others.
    let holes: Vec<Path> = [[40.0, 140.0], [190.0, 140.0], [40.0, 670.0], [120.0, 700.0], [40.0, 1185.0], [73.0, 1185.0]]
        .iter()
        .map(|c| circle_at(*c, 2.0))
        .collect();
    let mut o = op(OpKind::Profile, holes.clone());
    o.tool.dia = 3.125;
    o.tool.pass_depth = 100.0;
    o.cut_depth = 3.0;
    o.side = Side::Inside;
    let c = cuts(&generate(&o, M, &J, None).unwrap());
    for h in &holes {
        let b = bbox([h]).unwrap();
        let (x, y) = ((b.0[0] + b.1[0]) / 2.0, (b.0[1] + b.1[1]) / 2.0);
        let near: Vec<_> = c.iter().filter(|p| (p[0] - x).hypot(p[1] - y) < 3.0).collect();
        assert!(!near.is_empty(), "the hole at {x},{y} was lost");
        for p in near {
            assert!(((p[0] - x).hypot(p[1] - y) - (2.0 - 3.125 / 2.0)).abs() < 0.03, "{p:?}");
        }
    }
}

#[test]
fn a_long_slot_barely_wider_than_the_tool_is_still_cut() {
    let slot = Path::closed(rect([50.0, 400.0], 3.3, 513.0, 0.0));
    let far = Path::closed(rect([190.0, 900.0], 3.3, 513.0, 0.0));
    let mut o = op(OpKind::Pocket, vec![slot, far]);
    o.tool.dia = 3.125;
    o.tool.pass_depth = 100.0;
    o.cut_depth = 3.0;
    let c = cuts(&generate(&o, M, &J, None).unwrap());
    for (x, y) in [(50.0, 400.0), (190.0, 900.0)] {
        let along: Vec<_> = c.iter().filter(|p| (p[0] - x).abs() < 0.2).collect();
        let top = along.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
        let bottom = along.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
        assert!((top - (y + 256.5 - 3.125 / 2.0)).abs() < 0.2, "{top} for the slot at {x}");
        assert!((bottom - (y - 256.5 + 3.125 / 2.0)).abs() < 0.2, "{bottom} for the slot at {x}");
    }
}

#[test]
fn inside_means_the_material_between_a_shape_and_a_far_hole_within_it() {
    // A plate with a hole far from its edge. Inside the plate means outside the hole.
    let (plate, hole) = (Path::closed(rect([500.0, 500.0], 900.0, 900.0, 0.0)), circle_at([500.0, 500.0], 5.0));
    let mut o = op(OpKind::Profile, vec![plate, hole]);
    o.tool.dia = 2.0;
    o.tool.pass_depth = 100.0;
    o.cut_depth = 1.0;
    o.side = Side::Inside;
    let c = cuts(&generate(&o, M, &J, None).unwrap());
    let around: Vec<_> = c.iter().filter(|p| (p[0] - 500.0).hypot(p[1] - 500.0) < 50.0).collect();
    assert!(!around.is_empty());
    for p in around {
        assert!(((p[0] - 500.0).hypot(p[1] - 500.0) - 6.0).abs() < 0.03, "{p:?}");
    }
    assert!(c.iter().any(|p| (p[0] - 949.0).abs() < 0.02), "and inside the plate's edge");
    o.side = Side::Outside;
    let c = cuts(&generate(&o, M, &J, None).unwrap());
    let around: Vec<_> = c.iter().filter(|p| (p[0] - 500.0).hypot(p[1] - 500.0) < 50.0).collect();
    for p in around {
        assert!(((p[0] - 500.0).hypot(p[1] - 500.0) - 4.0).abs() < 0.03, "{p:?}");
    }
}

#[test]
fn close_neighbours_still_share_their_outline() {
    let (a, b) = (Path::closed(rect([100.0, 100.0], 10.0, 10.0, 0.0)), Path::closed(rect([110.0, 100.0], 10.0, 10.0, 0.0)));
    let mut o = op(OpKind::Profile, vec![a, b]);
    o.tool.dia = 2.0;
    o.tool.pass_depth = 100.0;
    o.cut_depth = 1.0;
    o.side = Side::Outside;
    // Only one run around both, not one around each.
    let moves = generate(&o, M, &J, None).unwrap();
    let plunges = moves.windows(2).filter(|w| w[0].rapid && !w[1].rapid).count();
    assert_eq!(plunges, 1);
}

#[test]
fn on_a_closed_line_turns_with_the_cut_direction() {
    for drawn_reversed in [false, true] {
        let mut pts = rect([5.0, 5.0], 4.0, 4.0, 0.0);
        if drawn_reversed {
            pts.reverse();
        }
        let mut o = op(OpKind::Profile, vec![Path::closed(pts)]);
        o.tool.pass_depth = 10.0;
        o.cut_depth = 0.1;
        o.side = Side::On;
        let turning = |o: &Op| {
            let c = cuts(&generate(o, M, &J, None).unwrap());
            signed_area(&c.iter().map(|p| [p[0], p[1]]).collect::<Vec<_>>()) > 0.0
        };
        o.climb = true;
        assert!(!turning(&o), "climb goes clockwise as on the outside");
        o.climb = false;
        assert!(turning(&o));
    }
}

/// A round pocket's last ring, a few tenths across at its middle, is still cut:
/// the saved lock pockets, a 29 mm hole with a 3.175 mm tool at 40%, end with a circle of
/// 0.2125 mm round the middle.
#[test]
fn a_round_pocket_ends_with_its_small_middle_ring() {
    let c = [50.0, 50.0];
    let ring: Vec<P> = (0..256)
        .map(|k| {
            let a = std::f64::consts::TAU * k as f64 / 256.0;
            [c[0] + 14.5 * a.cos(), c[1] + 14.5 * a.sin()]
        })
        .collect();
    let o = pocket_of(vec![Path::closed(ring)], 3.175, 0.4);
    let moves = generate(&o, M, &J, None).unwrap();
    let near: Vec<f64> =
        moves.iter().filter(|m| !m.rapid && m.p[2] < -1e-6).map(|m| (m.p[0] - c[0]).hypot(m.p[1] - c[1])).filter(|d| *d < 1.0).collect();
    assert!(near.iter().any(|d| (d - 0.2125).abs() < 0.03), "no ring 0.21 from the middle: {:?}", &near[..near.len().min(8)]);
}

/// Raster rows end right on the outline they're clipped to, the tool's radius and the raster
/// allowance in, as the saved raster pockets' do, not up to a grid cell short or past it.
#[test]
fn raster_rows_end_exactly_on_their_outline() {
    let mut o = pocket_of(vec![Path::closed(rect([50.0, 50.0], 40.0, 30.0, 0.0))], 3.175, 0.88);
    o.raster = true;
    o.profile_pass = ProfilePass::Last;
    o.raster_allowance = 0.56;
    let moves = generate(&o, M, &J, None).unwrap();
    let clear = 3.175 / 2.0 + 0.56;
    let (left, right) = (30.0 + clear, 70.0 - clear);
    // Every end of a row across (a cut along x at depth) on the left or right of the clipped box.
    let mut ends = 0;
    // (The last pass round the wall, the tool's radius in, isn't a row.)
    let wall = |y: f64| (y - (35.0 + 3.175 / 2.0)).abs() < 1e-6 || (y - (65.0 - 3.175 / 2.0)).abs() < 1e-6;
    for w in moves.windows(2).filter(|w| {
        !w[1].rapid && (w[0].p[1] - w[1].p[1]).abs() < 1e-9 && !wall(w[0].p[1]) && (w[1].p[0] - w[0].p[0]).abs() > 5.0 && w[1].p[2] < 0.0
    }) {
        for x in [w[0].p[0], w[1].p[0]] {
            assert!((x - left).abs() < 2e-3 || (x - right).abs() < 2e-3, "a row ends at {x:.4}, not {left:.4} or {right:.4}");
            ends += 1;
        }
    }
    assert!(ends >= 8, "{ends}");
}

/// A circular lead of a large radius is drawn within `ARC_SAG_MM` of its arc (the panels' 25 mm
/// leads strayed 0.07 mm with steps of 0.15 radians).
#[test]
fn a_wide_circular_lead_stays_on_its_arc() {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([100.0, 100.0], 80.0, 60.0, 0.0))]);
    o.side = Side::Outside;
    o.lead = true;
    o.lead_circular = true;
    o.lead_radius = 25.0;
    o.lead_distance = 25.0;
    let t = [1.0, 0.0];
    let pts = lead_points_for([0.0, 0.0], t, 1.0, &o, true, 25.0);
    let mut prev = [0.0, 0.0];
    for q in pts {
        // The arc's centre is 25 to the side of the start, away from the part.
        let mid = [(prev[0] + q[0]) / 2.0, (prev[1] + q[1]) / 2.0];
        let c = [0.0, -25.0];
        let off = 25.0 - (mid[0] - c[0]).hypot(mid[1] - c[1]);
        assert!(off.abs() <= crate::geom::ARC_SAG_MM + 1e-9, "a step strays {off:.4}");
        prev = q;
    }
}

/// A round lead in an inch job is drawn as closely as the same lead in millimetres: within
/// 0.005 mm of its arc, in as many steps. Taken as it stands in inches, the tolerance let a step
/// stray 0.127 mm.
#[test]
fn a_circular_lead_in_inches_is_as_close_to_its_arc_as_in_millimetres() {
    let lead = |tool: Tool, r: f64| {
        let mut o = blank_op(OpKind::Profile, "t".into(), tool, 0.5, vec![Path::closed(rect([10.0 * r, 10.0 * r], 8.0 * r, 6.0 * r, 0.0))]);
        (o.side, o.lead, o.lead_circular, o.lead_radius, o.lead_distance) = (Side::Outside, true, true, r, r);
        lead_points_for([0.0, 0.0], [1.0, 0.0], 1.0, &o, true, r)
    };
    let inch = tool("End Mill (0.25 inch)");
    let (in_inches, in_mm) = (lead(inch.clone(), 4.0), lead(inch.in_units(true), 4.0 * 25.4));
    assert_eq!(in_inches.len(), in_mm.len());
    let mut prev = [0.0, 0.0];
    for q in in_inches {
        let mid = [(prev[0] + q[0]) / 2.0, (prev[1] + q[1]) / 2.0];
        let off = (4.0 - mid[0].hypot(mid[1] + 4.0)) * 25.4;
        assert!((0.0..=crate::geom::ARC_SAG_MM + 1e-9).contains(&off), "a step strays {off:.5} mm");
        prev = q;
    }
}

/// A round hole hardly wider than the tool, pocketed: its one ring, the tool's radius in, is
/// the whole pocket and is cut (the saved lock pockets: a 3.6 mm hole, a 3.175 mm tool, a
/// circle of 0.21 mm at each depth).
#[test]
fn a_hole_hardly_wider_than_the_tool_gets_its_one_ring() {
    let c = [20.0, 20.0];
    let ring: Vec<P> = (0..64)
        .map(|k| {
            let a = std::f64::consts::TAU * k as f64 / 64.0;
            [c[0] + 1.8 * a.cos(), c[1] + 1.8 * a.sin()]
        })
        .collect();
    let o = pocket_of(vec![Path::closed(ring)], 3.175, 0.4);
    let moves = generate(&o, M, &J, None).unwrap();
    let cut: Vec<[f64; 3]> = moves.iter().filter(|m| !m.rapid && m.p[2] < -1e-6).map(|m| m.p).collect();
    let far = cut.iter().map(|p| (p[0] - c[0]).hypot(p[1] - c[1])).fold(0.0, f64::max);
    assert!((far - 0.2125).abs() < 0.03, "the furthest cut is {far:.3} from the middle: {:?}", &cut[..cut.len().min(6)]);
}

/// Where a ring along the outline meets one round an island, the corner is sharp, as exact
/// offsets make it: the person's islands job, a 90 by 70 pocket with a round
/// island of radius 10 at (40, 50), the ring 12.6 in meets the island's at (37, 27.6).
#[test]
fn a_ring_meets_an_islands_ring_at_a_sharp_corner() {
    let outer = Path::closed(rect([60.0, 50.0], 90.0, 70.0, 0.0));
    let island = Path::closed(circle([40.0, 50.0], 10.0));
    let o = pocket_of(vec![outer, island], 6.0, 0.4);
    let moves = generate(&o, M, &J, None).unwrap();
    let near = moves.iter().filter(|m| !m.rapid).map(|m| (m.p[0] - 37.0).hypot(m.p[1] - 27.6)).fold(f64::MAX, f64::min);
    assert!(near < 0.05, "the corner is cut {near} short");
}

/// A wide stepover leaves the corners between rings: each ring after the first reaches into
/// its corners, out to where the ring before stopped clearing, as the saved slot pockets do
/// (a 94% stepover with a 3.175 mm tool: ears 1.96 mm long, their tips 3.18 from the walls).
#[test]
fn a_wide_stepover_reaches_into_the_corners() {
    let mut o = pocket_of(vec![Path::closed(rect([50.0, 50.0], 40.0, 20.0, 0.0))], 3.175, 0.94);
    o.cut_depth = 1.0;
    let moves = generate(&o, M, &J, None).unwrap();
    let r = 3.175 / 2.0;
    let step = 3.175 * 0.94;
    // The corner of the second ring, and where its ear ends: 3.18 in from both walls.
    let tip = [30.0 + 2.0 * r, 40.0 + 2.0 * r];
    let near = moves.iter().filter(|m| !m.rapid).map(|m| (m.p[0] - tip[0]).hypot(m.p[1] - tip[1])).fold(f64::MAX, f64::min);
    assert!(near < 0.02, "the ear ends {near} from where it should");
    let corner = [30.0 + r + step, 40.0 + r + step];
    assert!(moves.iter().any(|m| !m.rapid && (m.p[0] - corner[0]).hypot(m.p[1] - corner[1]) < 0.02));
}

/// What the ring before leaves and the next ring's reach misses, in a lobe the next ring
/// doesn't go into, is cut along its middle: a slot whose end narrows to a point beyond a
/// round part, with a 94% stepover.
#[test]
fn a_lobe_the_next_ring_misses_is_cut_along_its_middle() {
    // A wide body with a narrow nose at its right: the second ring stays in the body.
    let shape = vec![[0.0, 0.0], [30.0, 0.0], [30.0, 2.0], [45.0, 6.0], [30.0, 10.0], [30.0, 12.0], [0.0, 12.0]];
    let mut o = pocket_of(vec![Path::closed(shape.clone())], 3.175, 0.94);
    o.cut_depth = 1.0;
    let moves = generate(&o, M, &J, None).unwrap();
    let field = Field::build(&o.paths, o.tool.dia, 400).unwrap();
    let r = 3.175 / 2.0;
    // Somewhere in the nose further from the walls than the first ring's reach is reached.
    let reach = |q: P| {
        moves
            .windows(2)
            .filter(|w| !w[1].rapid)
            .any(|w| crate::geom::dist2_seg(q, [w[0].p[0], w[0].p[1]], [w[1].p[0], w[1].p[1]]) <= r * r * 1.0001)
    };
    let spots: Vec<P> = (0..300).map(|k| [30.0 + k as f64 * 0.05, 6.0]).filter(|q| field.sample(q[0], q[1]) > 2.0 * r + 0.05).collect();
    assert!(!spots.is_empty());
    assert!(spots.iter().all(|q| reach(*q)), "left in the nose: {:?}", spots.iter().find(|q| !reach(**q)));
}

/// A little step in a ring's side, which goes on straight either side of it, gets no ear.
#[test]
fn a_step_in_a_straight_side_gets_no_ear() {
    let mut ring = vec![[0.0, 0.0], [20.0, 0.0], [20.0, 0.3], [40.0, 0.3], [40.0, 10.0], [0.0, 10.0]];
    let mut pieces = Vec::new();
    let out = with_corner_ears(std::mem::take(&mut ring), 0.4, &[], &mut pieces, 1.6, 0.05);
    // The four corners of the box get ears (two points each); the step's two corners none.
    assert_eq!(out.len(), 6 + 4 * 2, "{out:?}");
}

/// Tabs go with their shapes: moved, a tab stays at the same place along its shape; with
/// more points, at the same share of the way round.
#[test]
fn tabs_go_where_their_shapes_go() {
    let square = Path::closed(vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]);
    let moved = Path::closed(square.pts.iter().map(|q| [q[0] + 5.0, q[1] * 2.0]).collect());
    let tabs = carry_tabs(std::slice::from_ref(&square), &[moved], &[[10.0, 4.0], [3.0, 0.0]]);
    assert!((tabs[0][0] - 15.0).abs() < 1e-9 && (tabs[0][1] - 8.0).abs() < 1e-9, "{tabs:?}");
    assert!((tabs[1][0] - 8.0).abs() < 1e-9 && tabs[1][1].abs() < 1e-9, "{tabs:?}");
    // Drawn again with a point more: a quarter of the way round stays a quarter of the way.
    let more = Path::closed(vec![[0.0, 0.0], [5.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]);
    let tabs = carry_tabs(&[square], &[more], &[[10.0, 0.0]]);
    assert!((tabs[0][0] - 10.0).abs() < 1e-9 && tabs[0][1].abs() < 1e-9, "{tabs:?}");
}

/// A V-bit V-carve with a flat depth and a clearing tool: the ring where the V meets the flat
/// goes round the shape and round its hole too, and the flat itself is left to the clearing
/// tool, as on the person's plates (a 90 degree V-bit, 1 mm flat: 28 traces, 1,766 mm, against
/// 31 and 1,765 saved, where Burin swept in levels before: 361 and 37.9 m).
#[test]
fn a_v_bit_with_a_clearing_tool_rings_the_flat_and_its_holes() {
    let outer = Path::closed(rect([50.0, 50.0], 40.0, 30.0, 0.0));
    let hole = Path::closed(rect([50.0, 50.0], 10.0, 8.0, 0.0));
    let mut o = op(OpKind::VCarve, vec![outer, hole]);
    o.tool.kind = ToolKind::VBit;
    o.tool.angle = 90.0;
    o.tool.dia = 22.0;
    o.tool.stepover = 0.04;
    o.tool.pass_depth = 1.0;
    o.flat_depth = 1.0;
    let mut clear = o.tool.clone();
    clear.kind = ToolKind::EndMill;
    clear.angle = 0.0;
    clear.dia = 3.175;
    o.clearance_tool = Some(clear);
    let moves = generate(&o, M, &THICK, None).unwrap();
    let cut: Vec<&Move> = moves.iter().filter(|m| !m.rapid).collect();
    // Round the hole, 1 mm out from it (the V's offset at the flat depth).
    let passes_by = |q: P| {
        moves.windows(2).any(|w| {
            !w[1].rapid
                && (w[1].p[2] + 1.0).abs() < 1e-6
                && crate::geom::dist2_seg(q, [w[0].p[0], w[0].p[1]], [w[1].p[0], w[1].p[1]]) < 0.05 * 0.05
        })
    };
    assert!(passes_by([44.0, 50.0]), "no ring round the hole");
    // Nothing in the middle of the flat, which is the clearing tool's.
    assert!(!cut.iter().any(|m| (m.p[0] - 37.0).abs() < 1.0 && (m.p[1] - 50.0).abs() < 1.0), "the flat was swept");
}

/// The person's flat V-Carve test (a 90° V-bit, a flat bottom, no clearing tool): the outer ring
/// is cut at the flat and the trips up into the corners as one cut, the tool going
/// out along the middle line and back onto the ring without lifting. The flat is still ringed
/// all the way in.
#[test]
fn a_flat_v_carve_goes_into_the_corners_from_its_outer_ring() {
    let outer = Path::closed(rect([50.0, 50.0], 40.0, 30.0, 0.0));
    let mut o = op(OpKind::VCarve, vec![outer]);
    o.tool.kind = ToolKind::VBit;
    o.tool.angle = 90.0;
    o.tool.dia = 31.75;
    o.tool.stepover = 0.4 / 31.75;
    o.tool.pass_depth = 12.7;
    o.flat_depth = 5.0;
    let moves = generate(&o, M, &THICK, None).unwrap();
    let mut traces: Vec<Vec<[f64; 3]>> = Vec::new();
    for w in moves.windows(2) {
        if w[1].rapid {
            continue;
        }
        if w[0].rapid || traces.is_empty() {
            traces.push(vec![w[0].p]);
        }
        traces.last_mut().unwrap().push(w[1].p);
    }
    let flat = |p: &[f64; 3]| (p[2] + 5.0).abs() < 1e-6;
    // Each corner is reached (nearly to the outline, so nearly to the top)...
    for c in [[30.0, 35.0], [70.0, 35.0], [70.0, 65.0], [30.0, 65.0]] {
        assert!(moves.iter().any(|m| !m.rapid && (m.p[0] - c[0]).hypot(m.p[1] - c[1]) < 1.0 && m.p[2] > -1.0), "corner {c:?} not reached");
    }
    // ...from a cut that also runs along the flat: no corner trip is a cut of its own.
    for t in &traces {
        if t.iter().any(|p| p[2] > -1.0) {
            assert!(t.iter().filter(|p| flat(p)).count() > 10, "a corner trip on its own");
        }
    }
    // The middle of the flat is cut.
    assert!(
        moves.windows(2).any(|w| !w[1].rapid
            && flat(&w[0].p)
            && flat(&w[1].p)
            && crate::geom::dist2_seg([50.0, 50.0], [w[0].p[0], w[0].p[1]], [w[1].p[0], w[1].p[1]]) < 1.0),
        "the middle of the flat was left"
    );
}

/// Without a clearing tool the flat of a letter is ringed in one go: from ring to ring the tool
/// stays down while the way stays in the flat (the person's test: 14 cuts for "test").
/// An L shape's two arms meet at a corner where the rings split.
#[test]
fn a_flat_v_carve_rings_its_flat_without_lifting() {
    let l = Path::closed(vec![[20.0, 20.0], [100.0, 20.0], [100.0, 50.0], [50.0, 50.0], [50.0, 100.0], [20.0, 100.0]]);
    let mut o = op(OpKind::VCarve, vec![l]);
    o.tool.kind = ToolKind::VBit;
    o.tool.angle = 90.0;
    o.tool.dia = 31.75;
    o.tool.stepover = 1.0 / 31.75;
    o.tool.pass_depth = 12.7;
    o.flat_depth = 5.0;
    let moves = generate(&o, M, &THICK, None).unwrap();
    let lifts = moves.windows(2).filter(|w| w[1].rapid && !w[0].rapid).count();
    let flat_cut: f64 = moves
        .windows(2)
        .filter(|w| !w[1].rapid && (w[0].p[2] + 5.0).abs() < 1e-6 && (w[1].p[2] + 5.0).abs() < 1e-6)
        .map(|w| (w[1].p[0] - w[0].p[0]).hypot(w[1].p[1] - w[0].p[1]))
        .sum();
    assert!(flat_cut > 500.0, "{flat_cut}");
    assert!(lifts <= 3, "{lifts} lifts");
}

/// A waist between two holes of a letter, narrower than the flat's ring (the person's 80 cm plates'
/// 8-like letters): the walk goes through it, above the flat, though it never reaches the
/// letter's outer outline; with a clearing tool the corners still aren't walked.
#[test]
fn a_waist_between_two_holes_is_carved() {
    let outer = Path::closed(rect([50.0, 50.0], 30.0, 50.0, 0.0));
    let low = Path::closed(rect([50.0, 39.3], 14.0, 20.0, 0.0));
    let high = Path::closed(rect([50.0, 60.7], 14.0, 20.0, 0.0));
    let mut o = op(OpKind::VCarve, vec![outer, low, high]);
    o.tool.kind = ToolKind::VBit;
    o.tool.angle = 90.0;
    o.tool.dia = 22.0;
    o.tool.stepover = 0.04;
    o.tool.pass_depth = 3.0;
    o.flat_depth = 1.0;
    let mut clear = o.tool.clone();
    clear.kind = ToolKind::EndMill;
    clear.angle = 0.0;
    clear.dia = 3.175;
    o.clearance_tool = Some(clear);
    let moves = generate(&o, M, &THICK, None).unwrap();
    // The holes are 1.4 apart: the waist's middle is 0.7 from each, so cut 0.7 deep there.
    assert!(
        moves.iter().any(|m| !m.rapid && (m.p[1] - 50.0).abs() < 0.3 && (m.p[0] - 50.0).abs() < 5.0 && m.p[2] > -0.99),
        "the waist wasn't carved"
    );
    // No trip into the outer corners.
    assert!(!moves.iter().any(|m| !m.rapid && (m.p[0] - 35.0).abs() < 0.8 && (m.p[1] - 25.0).abs() < 0.8), "a corner was walked");
}

/// A stroke's trip into a corner is made once, though both sides of the loop land on it.
#[test]
fn a_trip_made_twice_is_made_once() {
    let pts = vec![[0.0, 0.0], [0.0, 5.0], [1.0, 6.0], [0.0, 5.0], [1.0, 6.0], [0.0, 5.0], [-1.0, 6.0], [0.0, 5.0]];
    assert_eq!(without_repeats(pts, 0.01), vec![[0.0, 0.0], [0.0, 5.0], [1.0, 6.0], [0.0, 5.0], [-1.0, 6.0], [0.0, 5.0]]);
}

/// Where a pocket is exactly twice a ring's level wide, that ring has no width and isn't cut:
/// the person's islands job, two bars 30 high joined by a 7 wide neck, cut with a 6 mm tool at
/// 40%: the ring 15 in is only the bump at the neck, not the whole middle of each bar.
#[test]
fn a_ring_with_no_width_is_not_cut() {
    let shape = vec![
        [120.0, 15.0],
        [185.0, 15.0],
        [185.0, 45.0],
        [156.0, 45.0],
        [156.0, 55.0],
        [185.0, 55.0],
        [185.0, 85.0],
        [120.0, 85.0],
        [120.0, 55.0],
        [149.0, 55.0],
        [149.0, 45.0],
        [120.0, 45.0],
    ];
    let o = pocket_of(vec![Path::closed(shape)], 6.0, 0.4);
    let moves = generate(&o, M, &J, None).unwrap();
    let along_middle = moves.windows(2).filter(|w| !w[1].rapid).filter(|w| {
        let mid = [(w[0].p[0] + w[1].p[0]) / 2.0, (w[0].p[1] + w[1].p[1]) / 2.0];
        (w[0].p[1] - w[1].p[1]).abs() < 0.01
            && ((mid[1] - 30.0).abs() < 0.05 || (mid[1] - 70.0).abs() < 0.05)
            && (mid[0] < 145.0 || mid[0] > 160.0)
    });
    let found: Vec<_> = along_middle.map(|w| (w[0].p, w[1].p)).collect();
    assert!(found.is_empty(), "nothing along the bars' middle lines away from the neck: {found:?}");
    // The bump at the neck is still cut.
    assert!(moves.iter().any(|m| !m.rapid && (m.p[1] - 30.4).abs() < 0.1 && (m.p[0] - 152.5).abs() < 0.5));
}

/// A ring pocket starts on the side where its shape starts, as the saved jobs do: the innermost
/// ring at its point nearest the shape's start carried in ring by ring, and the rings around it
/// from where the tool comes out, so the plunge moves with the shape's first point.
#[test]
fn a_ring_pocket_starts_on_the_side_of_the_shape_start() {
    let first_cut = |pts: Vec<P>| {
        let o = pocket_of(vec![Path::closed(pts)], 3.0, 0.4);
        let moves = generate(&o, M, &J, None).unwrap();
        let c = cuts(&moves);
        c[0]
    };
    // From the bottom right corner, then the same rectangle from its top left.
    let a = first_cut(vec![[40.0, 0.0], [40.0, 20.0], [0.0, 20.0], [0.0, 0.0]]);
    let b = first_cut(vec![[0.0, 20.0], [0.0, 0.0], [40.0, 0.0], [40.0, 20.0]]);
    assert!(a[0] > 20.0 && a[1] <= 10.0 + 1e-6, "{a:?}");
    assert!(b[0] < 20.0 && b[1] >= 10.0 - 1e-6, "{b:?}");
}

#[test]
fn a_pocket_leaves_nothing_a_tool_could_reach() {
    let star: Vec<P> = (0..10)
        .map(|k| {
            let a = k as f64 / 10.0 * std::f64::consts::TAU;
            let r = if k % 2 == 0 { 30.0 } else { 12.0 };
            [50.0 + r * a.cos(), 50.0 + r * a.sin()]
        })
        .collect();
    let triangle = vec![[0.0, 0.0], [60.0, 0.0], [5.0, 40.0]];
    for (name, path) in
        [("bend", bent_band(5.5)), ("wide bend", bent_band(9.0)), ("star", Path::closed(star)), ("triangle", Path::closed(triangle))]
    {
        for stepover in [0.4, 0.6, 0.9] {
            let o = pocket_of(vec![path.clone()], 3.175, stepover);
            let moves = generate(&o, M, &J, None).unwrap();
            let left = left_in(&o, &moves);
            assert!(left.is_empty(), "{name} at {stepover}: {} spots such as {:?}", left.len(), left.first());
        }
    }
}

#[test]
fn the_spots_cut_stay_clear_of_the_walls_at_every_depth() {
    let mut o = pocket_of(vec![bent_band(9.0)], 3.175, 0.9);
    o.cut_depth = 3.0;
    o.tool.pass_depth = 1.0;
    let moves = generate(&o, M, &J, None).unwrap();
    for m in moves.iter().filter(|m| !m.rapid) {
        let d = distance_to_path([m.p[0], m.p[1]], &o.paths[0]);
        assert!(d >= 3.175 / 2.0 - 0.03, "into the wall at {:?}: {d}", m.p);
        assert!(inside_even_odd(&o.paths, [m.p[0], m.p[1]]));
    }
    assert!(left_in(&o, &moves).is_empty());
    let levels: std::collections::BTreeSet<i64> = moves.iter().filter(|m| !m.rapid).map(|m| (m.p[2] * 100.0).round() as i64).collect();
    assert_eq!(levels.len(), 3, "{levels:?}");
}

#[test]
fn nothing_extra_is_cut_where_the_passes_already_cleared_everything() {
    // A plain square with an ordinary stepover: rings alone, and no plunges added.
    let o = pocket_of(vec![Path::closed(rect([30.0, 30.0], 40.0, 40.0, 0.0))], 3.175, 0.4);
    let field = Field::build_to(&o.paths, o.tool.dia, 900, o.tool.dia / 64.0).unwrap();
    let mut e = Emit { moves: Vec::new(), m: M, project: None, top: 0.0, same_spot: SAME_SPOT_MM };
    let mut level = o.tool.dia / 2.0;
    while !field.contours(level).is_empty() {
        for pts in field.contours(level) {
            e.go_to(pts[0][0], pts[0][1], -1.0);
            walk(&mut e, &pts, true, -1.0, &o, None, None);
        }
        level += step_of(&o);
    }
    let spots = leftovers(&field, o.tool.dia / 2.0, o.tool.dia / 2.0, 0.0, &e.moves);
    assert!(spots.is_empty(), "{spots:?}");
}

#[test]
fn a_pocket_for_the_rest_of_a_larger_tool_adds_nothing() {
    let mut o = pocket_of(vec![bent_band(9.0)], 3.175, 0.9);
    o.rest_only = true;
    let moves = generate(&o, M, &J, None).unwrap();
    let plunges = moves.windows(2).filter(|w| w[0].rapid && !w[1].rapid).count();
    assert_eq!(plunges, 1, "only the wall");
}

#[test]
fn long_slanted_slots_beside_each_other_each_get_a_fine_grid() {
    // Their boxes all overlap, but their lines are far apart.
    let slot = |x: f64| Path::closed(vec![[x, 0.0], [x + 400.0, 300.0], [x + 396.0, 305.0], [x - 4.0, 5.0]]);
    let paths = vec![slot(0.0), slot(40.0), slot(80.0)];
    assert_eq!(regions(&paths, 7.0, true).len(), 3);
    let o = pocket_of(paths, 3.175, 0.9);
    let moves = generate(&o, M, &J, None).unwrap();
    assert!(left_in(&o, &moves).is_empty());
    // An island in the middle of a pocket stays with it, whatever the distance.
    let plate = Path::closed(rect([100.0, 100.0], 180.0, 180.0, 0.0));
    let island = Path::closed(circle([100.0, 100.0], 5.0));
    assert_eq!(regions(&[plate.clone(), island.clone()], 7.0, true).len(), 1);
    let o = pocket_of(vec![plate, island], 3.175, 0.4);
    let moves = generate(&o, M, &J, None).unwrap();
    for m in moves.iter().filter(|m| !m.rapid) {
        assert!((m.p[0] - 100.0).hypot(m.p[1] - 100.0) >= 5.0 + 3.175 / 2.0 - 0.05, "into the island at {:?}", m.p);
    }
}

#[test]
fn even_a_thin_sliver_in_a_bend_is_cleared() {
    // A curved band a little wider than two widths of the tool, passes far apart: what is left
    // between them in the bend is thin, and shows on the real part.
    let curve = |r: f64, a: f64| [50.0 + r * a.cos(), 50.0 + r * a.sin()];
    let mut outline: Vec<P> = (0..=90).map(|k| curve(30.0, k as f64 / 90.0 * std::f64::consts::FRAC_PI_2)).collect();
    outline.extend((0..=90).rev().map(|k| curve(30.0 - 6.6, k as f64 / 90.0 * std::f64::consts::FRAC_PI_2)));
    let o = pocket_of(vec![Path::closed(outline)], 3.175, 0.94);
    let moves = generate(&o, M, &J, None).unwrap();
    let field = Field::build_to(&o.paths, o.tool.dia, 900, o.tool.dia / 64.0).unwrap();
    let cuts: Vec<P> = moves
        .windows(2)
        .filter(|w| !w[1].rapid)
        .flat_map(|w| {
            let (a, b) = (w[0].p, w[1].p);
            let n = (((b[0] - a[0]).hypot(b[1] - a[1]) / 0.1).ceil() as usize).max(1);
            (0..=n).map(move |k| {
                let t = k as f64 / n as f64;
                [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
            })
        })
        .collect();
    // The middle of the band, all along it: the tool's edge passed over each point.
    for k in 12..78 {
        let p = curve(30.0 - 3.3, k as f64 / 90.0 * std::f64::consts::FRAC_PI_2);
        assert!(field.sample(p[0], p[1]) > 3.0);
        let nearest = cuts.iter().map(|c| (c[0] - p[0]).hypot(c[1] - p[1])).fold(f64::MAX, f64::min);
        assert!(nearest <= 3.175 / 2.0 + 0.03, "{p:?} is {nearest} from any pass");
    }
}

#[test]
fn a_ramp_by_angle_stops_at_its_longest() {
    let mut o = ring_op();
    o.cut_depth = 0.5;
    o.ramp = true;
    o.ramp_by_angle = true;
    o.ramp_angle = 5.0;
    // At 5 degrees, half an inch down takes over five inches. A straight ramp isn't limited.
    let whole = 0.5 / 5f64.to_radians().tan();
    o.ramp_angle_limit = 2.0;
    assert!((ramp_distance(&o, 0.0, -0.5) - whole).abs() < 1e-9);
    // A zig-zag stays within the limit by going there and back more times.
    o.ramp_kind = RampKind::ZigZag;
    let each = 2.0 * 2.0 * 5f64.to_radians().tan();
    let times = (0.5 / each) as usize;
    let times = if 0.5 - times as f64 * each > each * 0.1 { times + 1 } else { times };
    assert_eq!(zig_zag(&o, 0.5), (2.0, times));
    assert!(times > 1);
    // A steeper one, within the limit, drops half the depth on each leg.
    o.ramp_angle = 45.0;
    let (leg, times) = zig_zag(&o, 0.5);
    assert!((leg - 0.25).abs() < 1e-9 && times == 1, "{leg} {times}");
    // An angle that makes no sense counts as 45 degrees.
    o.ramp_angle = 120.0;
    assert_eq!(zig_zag(&o, 0.5), (leg, 1));
}

#[test]
fn peck_depths_round_to_the_nearest_count_and_share_evenly() {
    assert_eq!(peck_depths(0.0, 10.0, 5.0), [-5.0, -10.0]);
    // 10.4 / 5 rounds to 2, but what's left is over 1% of a peck, so one more.
    assert_eq!(peck_depths(0.0, 10.4, 5.0).len(), 3);
    // 12.6 / 5 rounds up to 3, so nothing is left.
    assert_eq!(peck_depths(0.0, 12.6, 5.0).len(), 3);
    // Measured from the start depth.
    assert_eq!(peck_depths(2.0, 6.0, 2.0), [-4.0, -6.0]);
}

#[test]
fn a_circular_lead_turns_at_most_a_quarter_of_the_way_round() {
    let mut o = lead_op(Side::Outside);
    o.lead_circular = true;
    o.lead_radius = 1.0;
    o.lead_distance = 100.0;
    let far = |points: Vec<P>| points.iter().map(|q| q[0].hypot(q[1])).fold(0.0, f64::max);
    // A quarter turn of radius 1 ends the square root of 2 away.
    assert!((far(lead_points([0.0, 0.0], [1.0, 0.0], 1.0, &o, false)) - 2f64.sqrt()).abs() < 1e-9);
    // A straight one at a meaningless angle comes in square.
    o.lead_circular = false;
    o.lead_distance = 2.0;
    o.lead_angle = 120.0;
    let start = lead_points([0.0, 0.0], [1.0, 0.0], 1.0, &o, false)[0];
    assert!(start[0].abs() < 1e-9 && (start[1].abs() - 2.0).abs() < 1e-9, "{start:?}");
}

/// A circular lead set by its turn: 60 degrees on a radius of 2 ends where a 60 degree arc
/// does (a chord of 2), whatever length was typed; past a quarter turn it stops at a quarter.
#[test]
fn a_circular_lead_can_be_set_by_how_far_it_turns() {
    let mut o = lead_op(Side::Outside);
    (o.lead_circular, o.lead_radius, o.lead_distance, o.lead_by_angle, o.lead_sweep) = (true, 2.0, 0.1, true, 60.0);
    assert!((o.lead_length() - 2.0 * 60f64.to_radians()).abs() < 1e-12);
    let far = |o: &Op| lead_points([0.0, 0.0], [1.0, 0.0], 1.0, o, false)[0];
    let start = far(&o);
    assert!((start[0].hypot(start[1]) - 2.0).abs() < 1e-9, "a chord as long as the radius: {start:?}");
    o.lead_sweep = 150.0;
    let start = far(&o);
    assert!((start[0].hypot(start[1]) - 2.0 * 2f64.sqrt()).abs() < 1e-9, "a quarter turn at most");
    // Set by length again, the typed length counts.
    o.lead_by_angle = false;
    assert_eq!(o.lead_length(), 0.1);
}

#[test]
fn the_real_depth_is_measured_from_the_cutting_moves() {
    let m = |z: f64, rapid: bool| Move { p: [0.0, 0.0, z], rapid, join: false };
    assert_eq!(deepest_move(&[m(5.0, true), m(-3.0, false), m(-1.0, false), m(-9.0, true)]), 3.0, "a rapid is no cut");
    assert_eq!(deepest_move(&[m(5.0, true)]), 0.0);
}

#[test]
fn with_several_orders_ticked_the_travel_is_short() {
    let mut o = op(OpKind::Profile, scattered());
    o.tool.dia = 2.0;
    o.tool.pass_depth = 10.0;
    o.cut_depth = 1.0;
    o.side = Side::On;
    o.order_choices = Some(OrderChoices { selection: false, left_to_right: true, bottom_to_top: false, grid: false, shortest: false });
    let left_to_right = rapid_travel(&generate(&o, M, &J, None).unwrap());
    o.order_choices = Some(OrderChoices::default());
    let several = rapid_travel(&generate(&o, M, &J, None).unwrap());
    assert!(several < left_to_right * 0.6, "{several} against {left_to_right}");
    // Each block is finished before going on to the next, near enough a tour of the four.
    assert!(several < 1900.0, "{several}");
}

#[test]
fn a_single_order_ticked_is_kept_to() {
    let mut o = op(OpKind::Profile, scattered());
    o.tool.dia = 2.0;
    o.tool.pass_depth = 10.0;
    o.cut_depth = 1.0;
    o.side = Side::On;
    o.order_choices = Some(OrderChoices { selection: false, left_to_right: true, bottom_to_top: false, grid: false, shortest: false });
    let starts: Vec<f64> = generate(&o, M, &J, None).unwrap().windows(2).filter(|w| w[0].rapid && !w[1].rapid).map(|w| w[1].p[0]).collect();
    assert!(starts.windows(2).all(|w| w[1] >= w[0] - 6.1), "left to right, whatever the travel: {starts:?}");
}

#[test]
fn the_shortest_path_is_the_best_loop_back_to_the_start() {
    let length = |list: &[usize], spots: &[P], from: P| {
        let mut at = from;
        let mut sum = 0.0;
        for k in list {
            sum += (spots[*k][0] - at[0]).hypot(spots[*k][1] - at[1]);
            at = spots[*k];
        }
        sum + (from[0] - at[0]).hypot(from[1] - at[1])
    };
    // Along a line and back.
    let line: Vec<P> = [10.0, -11.0, 22.0, -24.0, 40.0, -44.0, 70.0, -80.0].iter().map(|x: &f64| [*x, 0.0]).collect();
    let way = shortest_tour(&line, [0.0, 0.0]);
    assert!((length(&way, &line, [0.0, 0.0]) - 300.0).abs() < 1e-6, "{way:?}");
    // Round a ring, however the spots were listed.
    let ring: Vec<P> =
        (0..60).map(|i| (i * 37 % 60) as f64 * std::f64::consts::TAU / 60.0).map(|a: f64| [100.0 * a.cos(), 100.0 * a.sin()]).collect();
    let way = shortest_tour(&ring, [100.0, 0.0]);
    let mut seen = way.clone();
    seen.sort();
    assert_eq!(seen, (0..60).collect::<Vec<_>>());
    assert!(length(&way, &ring, [100.0, 0.0]) < std::f64::consts::TAU * 100.0 * 1.001);
    // Fewer than three are left as they came.
    assert_eq!(shortest_tour(&[[9.0, 9.0], [1.0, 1.0]], [0.0, 0.0]), [0, 1]);
}

#[test]
fn the_way_back_counts_when_choosing_between_orders() {
    // Four on a line, and the tool in line with them.
    let spots: Vec<Placed> =
        [[5.0, 0.0], [1.0, 0.0], [3.0, 0.0], [7.0, 0.0]].iter().map(|s: &P| Placed { start: *s, end: *s, lo: *s, hi: *s }).collect();
    let level = [0, 1, 2, 3];
    let selection = OrderChoices { selection: true, left_to_right: false, bottom_to_top: false, grid: false, shortest: true };
    // As chosen: 5 + 4 + 2 + 4 + 7 = 22; the best loop there and back is 14.
    assert_eq!(order_level(&spots, &level, selection, [0.0, 0.0]).len(), 4);
    assert_ne!(order_level(&spots, &level, selection, [0.0, 0.0]), level);
}

#[test]
fn deeper_shapes_are_ordered_from_a_fixed_point_with_the_inside_cut_first() {
    // A plate holding a frame holding two holes.
    let shape = |c: P, side: f64| (rect(c, side, side, 0.0), true);
    let items = vec![shape([50.0, 50.0], 90.0), shape([50.0, 50.0], 40.0), shape([45.0, 50.0], 4.0), shape([55.0, 50.0], 4.0)];
    let order = sequence_order(&items, OrderChoices::default(), [0.0, 0.0, 0.0]);
    assert_eq!(order[2..], [1, 0], "each after what it holds");
    assert!(order[..2].contains(&2) && order[..2].contains(&3));
}

#[test]
fn crossings_are_undone_in_the_way_round() {
    // Nearest-first alone goes along a line and has to come all the way back.
    let spots: Vec<(Vec<P>, bool)> =
        [10.0, -11.0, 22.0, -24.0, 40.0, -44.0, 70.0, -80.0].iter().map(|x: &f64| (vec![[*x, 0.0]], false)).collect();
    let way = shortest_way(spots, [0.0, 0.0]);
    let travel = way.windows(2).map(|w| (w[1].0[0][0] - end_of(&w[0])[0]).hypot(w[1].0[0][1] - end_of(&w[0])[1])).sum::<f64>();
    // The best goes all the way to one end and back to the other.
    assert!(travel <= 70.0 * 2.0 + 80.0 + 1e-6, "{travel}");
}

#[test]
fn what_is_inside_another_stays_first_however_short_the_way() {
    let mut paths = scattered();
    let plate = Path::closed(rect([35.0, 35.0], 70.0, 70.0, 0.0));
    paths.push(plate);
    let mut o = op(OpKind::Profile, paths);
    o.tool.dia = 2.0;
    o.tool.pass_depth = 10.0;
    o.cut_depth = 1.0;
    o.side = Side::On;
    let moves = generate(&o, M, &J, None).unwrap();
    let starts: Vec<[f64; 3]> = moves.windows(2).filter(|w| w[0].rapid && !w[1].rapid).map(|w| w[1].p).collect();
    // The plate's outline is cut after all sixteen squares it holds.
    let plate_at = starts.iter().position(|p| (p[0] - 35.0).abs() > 34.9 || (p[1] - 35.0).abs() > 34.9).unwrap();
    let held_before = starts[..plate_at].iter().filter(|p| p[0] < 70.0 && p[1] < 70.0).count();
    assert_eq!(held_before, 16);
}

#[test]
fn a_pocket_stays_down_from_ring_to_ring_and_within_its_walls() {
    let mut o = pocket_of(vec![Path::closed(rect([50.0, 50.0], 60.0, 40.0, 0.0))], 3.175, 0.4);
    o.cut_depth = 2.0;
    o.tool.pass_depth = 1.0;
    // One way down for each of the two depths, not one for each ring; staying down from one
    // depth to the next, only the first comes from above.
    o.fewer_lifts = false;
    let lifting = generate(&o, M, &J, None).unwrap();
    assert_eq!(lifting.windows(2).filter(|w| w[0].rapid && !w[1].rapid).count(), 2);
    o.fewer_lifts = true;
    let moves = generate(&o, M, &J, None).unwrap();
    let plunges = moves.windows(2).filter(|w| w[0].rapid && !w[1].rapid).count();
    assert_eq!(plunges, 1);
    for m in moves.iter().filter(|m| !m.rapid) {
        let d = distance_to_path([m.p[0], m.p[1]], &o.paths[0]);
        assert!(d >= 3.175 / 2.0 - 0.03, "into the wall at {:?}: {d}", m.p);
    }
    assert!(left_in(&o, &moves).is_empty());
}

#[test]
fn a_pocket_lifts_rather_than_cross_an_island() {
    // Two lobes joined by a neck narrower than the tool: nothing can pass between them.
    let shape = vec![
        [0.0, 0.0],
        [40.0, 0.0],
        [40.0, 18.5],
        [60.0, 18.5],
        [60.0, 0.0],
        [100.0, 0.0],
        [100.0, 40.0],
        [60.0, 40.0],
        [60.0, 21.5],
        [40.0, 21.5],
        [40.0, 40.0],
        [0.0, 40.0],
    ];
    let o = pocket_of(vec![Path::closed(shape)], 6.0, 0.4);
    let moves = generate(&o, M, &J, None).unwrap();
    for w in moves.windows(2).filter(|w| !w[1].rapid) {
        let mid = [(w[0].p[0] + w[1].p[0]) / 2.0, (w[0].p[1] + w[1].p[1]) / 2.0];
        assert!(distance_to_path(mid, &o.paths[0]) >= 3.0 - 0.05, "cutting into the neck at {mid:?}");
    }
}

#[test]
fn an_optimised_start_is_the_point_of_the_loop_nearest_the_tool() {
    // The corners, not a point part way along a side.
    let mut pts = rect([50.0, 50.0], 80.0, 20.0, 0.0);
    start_near(&mut pts, [100.0, 0.0]);
    assert_eq!(pts[0], [90.0, 40.0]);
    let mut pts = rect([50.0, 50.0], 80.0, 20.0, 0.0);
    start_near(&mut pts, [0.0, 100.0]);
    assert_eq!(pts[0], [10.0, 60.0]);
    // On a round shape, whichever of its quarter points is nearest.
    let mut round = circle([50.0, 50.0], 10.0);
    start_near(&mut round, [200.0, 50.0]);
    assert!((round[0][0] - 60.0).abs() < 1e-9 && (round[0][1] - 50.0).abs() < 1e-9, "{:?}", round[0]);
    let mut round = circle([50.0, 50.0], 10.0);
    start_near(&mut round, [0.0, 70.0]);
    assert!((round[0][0] - 40.0).abs() < 1e-9 && (round[0][1] - 50.0).abs() < 1e-9, "the left one, not the nearest point: {:?}", round[0]);
}

#[test]
fn each_chosen_point_moves_the_start_of_a_shape() {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([50.0, 50.0], 80.0, 20.0, 0.0))]);
    o.tool.pass_depth = 10.0;
    o.cut_depth = 0.1;
    o.side = Side::On;
    let spots = [[10.0, 60.0], [50.0, 60.0], [90.0, 60.0], [90.0, 50.0], [90.0, 40.0], [50.0, 40.0], [10.0, 40.0], [10.0, 50.0]];
    for (i, spot) in spots.iter().enumerate() {
        o.start_at = StartAt::Near(i as u8);
        let first = cuts(&generate(&o, M, &J, None).unwrap())[0];
        assert!((first[0] - spot[0]).abs() < 1e-6 && (first[1] - spot[1]).abs() < 1e-6, "{i}: {first:?}");
    }
}

#[test]
fn an_open_line_starts_from_the_end_nearer_the_chosen_point() {
    let mut o = op(OpKind::Profile, vec![Path { pts: vec![[10.0, 10.0], [90.0, 10.0]], closed: false }]);
    o.tool.pass_depth = 10.0;
    o.cut_depth = 0.1;
    o.side = Side::On;
    o.start_at = StartAt::Near(7);
    assert!((cuts(&generate(&o, M, &J, None).unwrap())[0][0] - 10.0).abs() < 1e-6, "left");
    o.start_at = StartAt::Near(3);
    assert!((cuts(&generate(&o, M, &J, None).unwrap())[0][0] - 90.0).abs() < 1e-6, "right");
}

#[test]
fn leads_leave_the_start_where_it_is_unless_a_point_is_chosen() {
    let path = rect([50.0, 50.0], 80.0, 20.0, 0.0);
    let mut o = op(OpKind::Profile, vec![Path::closed(path.clone())]);
    o.tool.pass_depth = 10.0;
    o.cut_depth = 0.1;
    o.side = Side::On;
    o.lead = true;
    o.lead_distance = 1.0;
    o.start_at = StartAt::Optimize;
    let optimised = generate(&o, M, &J, None).unwrap();
    o.start_at = StartAt::Keep;
    assert_eq!(cuts(&optimised), cuts(&generate(&o, M, &J, None).unwrap()));
    o.start_at = StartAt::Near(5);
    assert_ne!(cuts(&optimised), cuts(&generate(&o, M, &J, None).unwrap()));
}

#[test]
fn a_file_only_goes_home_at_its_very_start_and_end() {
    let o = |at: P| {
        let mut o = op(OpKind::Profile, vec![Path::closed(rect(at, 1.0, 1.0, 0.0))]);
        o.tool.pass_depth = 10.0;
        o.cut_depth = 0.1;
        o.side = Side::On;
        o
    };
    let moves = generate(&o([5.0, 5.0]), M, &J, None).unwrap();
    assert_eq!(moves[0].p, M.home(), "a toolpath on its own starts at home");
    assert_eq!(moves[moves.len() - 1].p, M.home(), "and ends there");
    let working = working_moves(&moves);
    assert!(working.iter().all(|m| m.p != M.home()), "the trip is left out");
    let new_home = [40.0, 30.0, 0.8];
    let (first, _) = route_in_file(&moves, None, new_home, true, false);
    assert_eq!(first[0].p, new_home, "the home position as it is now, not when calculated");
    assert_ne!(first[first.len() - 1].p, new_home);
    let (middle, _) = route_in_file(&moves, None, new_home, false, false);
    assert_eq!(middle.as_slice(), working);
    let (last, _) = route_in_file(&moves, None, new_home, false, true);
    assert_ne!(last[0].p, new_home);
    assert_eq!(last[last.len() - 1].p, new_home);
}

/// Burin's own G-code changes tools at the home position, not above the last cut, and gives the
/// spindle time to reach its speed each time it starts, before the tool moves off: at the first
/// start of the file too. Two toolpaths with one tool follow on with neither.
#[test]
fn a_tool_is_changed_at_home_and_the_spindle_given_time_to_start() {
    let o = |at: P, tool: Tool| {
        let mut o = op(OpKind::Profile, vec![Path::closed(rect(at, 1.0, 1.0, 0.0))]);
        (o.tool, o.cut_depth, o.side) = (Tool { pass_depth: 10.0, ..tool }, 0.1, Side::On);
        o
    };
    let (quarter, eighth) = (tool("End Mill (0.25 inch)"), tool("End Mill (0.125 inch)"));
    let ops = [o([2.0, 2.0], quarter.clone()), o([5.0, 5.0], quarter), o([8.0, 2.0], eighth)];
    let home = [1.0, 0.5, 0.8];
    let m = M.with_home(home);
    let routes: Vec<Vec<Move>> = ops
        .iter()
        .enumerate()
        .map(|(k, o)| route_in_file(&generate(o, m, &J, None).unwrap(), None, home, k == 0, k + 1 == ops.len()).0)
        .collect();
    let paths: Vec<PostPath> = ops
        .iter()
        .zip(&routes)
        .map(|(o, moves)| PostPath { name: "p", tool: &o.tool, moves, dwell: 0.0, steps: None, notes: "", slow: None })
        .collect();
    let settings = |spin_up: f64| PostSettings {
        inches: true,
        job_metric: false,
        origin: [1.0, 0.0],
        z_shift: 0.5,
        scale: 1.0,
        arcs: None,
        blend: None,
        home,
        spin_up,
    };
    let text = gcode(&paths, &settings(SPIN_UP_SECONDS));
    let lines: Vec<&str> = text.lines().collect();
    // Home as the file states it: less the origin, raised by the Z shift.
    let at_home = "X0.0000 Y0.5000 Z1.3000";
    let stops: Vec<usize> = (0..lines.len()).filter(|i| lines[*i].starts_with("M0 ")).collect();
    assert_eq!(stops.len(), 2, "one stop to fit each tool, none between two toolpaths with one tool:\n{text}");
    // The first start: the spindle, the wait, and only then the first move.
    let first = stops[0];
    assert_eq!(&lines[first - 1..first + 4], ["M5", lines[first], "S18000 M3", "G4 P3.00", &format!("G0 {at_home}")], "{text}");
    // The change: home first, then the spindle stops; after it starts, the wait, then on to the cut.
    let change = stops[1];
    assert_eq!(&lines[change - 2..change + 3], [&format!("G0 {at_home}"), "M5", lines[change], "S18000 M3", "G4 P3.00"], "{text}");
    assert!(lines[change + 3].starts_with("G0 X") && lines[change + 3] != format!("G0 {at_home}"), "{text}");
    // The moves read back are the routes with the trip home at the change, nothing else.
    assert_eq!(text.matches(at_home).count(), 3, "home at the start, at the change and at the end:\n{text}");
    // With no wait asked for, none is written; the trip home stays.
    let plain = gcode(&paths, &settings(0.0));
    assert!(!plain.contains("G4"), "{plain}");
    assert_eq!(plain.lines().count() + 2, lines.len());
    // A route that already ends at home is not sent there twice.
    let (ended, _) = route_in_file(&generate(&ops[1], m, &J, None).unwrap(), None, home, false, true);
    let mut twice = paths.clone();
    twice[1].moves = &ended;
    assert_eq!(gcode(&twice, &settings(0.0)).matches(at_home).count(), 3);
}

#[test]
fn a_raster_pocket_goes_row_to_row_without_lifting() {
    let mut o = op(OpKind::Pocket, vec![Path::closed(rect([20.0, 20.0], 30.0, 30.0, 0.0))]);
    o.tool.pass_depth = 10.0;
    o.cut_depth = 0.25;
    o.raster = true;
    o.raster_angle = 0.0;
    o.profile_pass = ProfilePass::None;
    let moves = generate(&o, M, &J, None).unwrap();
    let cut_rows: Vec<&Move> = moves.iter().filter(|m| !m.rapid).collect();
    let first_cut = moves.iter().position(|m| !m.rapid).unwrap();
    let first_lift = moves[first_cut..].iter().position(|m| m.rapid).unwrap() + first_cut;
    // Every row on the way, in one go down.
    let ys: std::collections::BTreeSet<i64> = moves[first_cut..first_lift].iter().map(|m| (m.p[1] * 1000.0).round() as i64).collect();
    assert!(ys.len() > 10, "{} rows before lifting, of {} cuts", ys.len(), cut_rows.len());
    // Nothing cut is closer to the wall than the tool's radius.
    let r = o.tool.dia / 2.0;
    assert!(moves[first_cut..first_lift]
        .iter()
        .all(|m| m.p[0] >= 5.0 + r - 0.05 && m.p[0] <= 35.0 - r + 0.05 && m.p[1] >= 5.0 + r - 0.05 && m.p[1] <= 35.0 - r + 0.05));
}

#[test]
fn a_tie_between_ways_round_goes_to_the_one_starting_nearest_the_tool() {
    // Four shapes one above the other, the tool above them: the same loop either way round.
    let shapes: Vec<(Vec<P>, bool)> = (0..4).map(|k| (rect([700.0, 550.0 + 180.0 * k as f64], 400.0, 170.0, 0.0), true)).collect();
    let choices = OrderChoices { selection: false, left_to_right: true, bottom_to_top: true, grid: true, shortest: false };
    let order = sequence_order(&shapes, choices, [940.0, 1240.0, 50.0]);
    assert_eq!(order, vec![3, 2, 1, 0], "from the top, nearest the tool");
}

#[test]
fn pocket_rows_cover_the_box_from_below_its_corner() {
    let rows = pocket_rows([0.0, 0.0], [30.0, 40.0], 0.0, 2.0);
    // Half the diagonal is 25, and they reach 5% past that all round.
    let reach = 25.0 * 1.05;
    // Half a step in: the middle of the first band.
    assert!((rows[0].0[0] - (15.0 - reach)).abs() < 1e-9 && (rows[0].0[1] - (20.0 - reach + 1.0)).abs() < 1e-9);
    assert_eq!(rows[0].1, [1.0, 0.0]);
    assert_eq!(rows.len(), 27);
    assert!((rows[1].0[1] - rows[0].0[1] - 2.0).abs() < 1e-9);
    assert!(rows.last().unwrap().0[1] >= 40.0, "up past the top");
}

#[test]
fn raster_rows_stop_short_of_the_outline_pass_by_the_allowance() {
    let extent = |allowance: f64, pass: ProfilePass| {
        let mut o = op(OpKind::Pocket, vec![Path::closed(rect([20.0, 20.0], 30.0, 30.0, 0.0))]);
        o.tool.pass_depth = 10.0;
        o.cut_depth = 0.25;
        o.raster = true;
        o.raster_angle = 0.0;
        o.profile_pass = pass;
        o.raster_allowance = allowance;
        let moves = generate(&o, M, &J, None).unwrap();
        // The first cut along a row, before any outline.
        let w =
            moves.windows(2).find(|w| !w[1].rapid && (w[1].p[0] - w[0].p[0]).abs() > 1.0 && (w[1].p[1] - w[0].p[1]).abs() < 1e-9).unwrap();
        w[0].p[0].min(w[1].p[0])
    };
    let none = extent(0.0, ProfilePass::None);
    assert!((extent(1.0, ProfilePass::Last) - none - 1.0).abs() < 0.1, "stops 1 further in");
    assert!((extent(1.0, ProfilePass::None) - none).abs() < 1e-6, "with no outline to finish, it goes to the wall");
}

#[test]
fn a_raster_pocket_lifts_rather_than_cross_an_island() {
    let mut o =
        op(OpKind::Pocket, vec![Path::closed(rect([20.0, 20.0], 30.0, 30.0, 0.0)), Path::closed(rect([20.0, 20.0], 10.0, 10.0, 0.0))]);
    o.tool.pass_depth = 10.0;
    o.cut_depth = 0.25;
    o.raster = true;
    o.raster_angle = 0.0;
    o.profile_pass = ProfilePass::None;
    let moves = generate(&o, M, &J, None).unwrap();
    let r = o.tool.dia / 2.0;
    let in_island = |p: [f64; 3]| (p[0] - 20.0).abs() < 5.0 + r - 0.05 && (p[1] - 20.0).abs() < 5.0 + r - 0.05;
    for w in moves.windows(2).filter(|w| !w[1].rapid && w[1].p[2] < 0.0) {
        for k in 0..=20 {
            let t = k as f64 / 20.0;
            let q = [w[0].p[0] + (w[1].p[0] - w[0].p[0]) * t, w[0].p[1] + (w[1].p[1] - w[0].p[1]) * t, 0.0];
            assert!(!in_island(q), "{:?} to {:?}", w[0].p, w[1].p);
        }
    }
}

#[test]
fn a_new_depth_keeps_the_way_passes_were_set_up() {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([20.0, 20.0], 30.0, 30.0, 0.0))]);
    o.tool.pass_depth = 2.0;
    o.cut_depth = 5.0;
    // A list for another depth doesn't count, but what was asked for does.
    o.passes = vec![2.0, 3.0];
    o.last_thickness = 1.0;
    assert_eq!(pass_list(&o), [2.0, 4.0, 5.0]);
    o.last_thickness = 0.0;
    o.keep_exact = true;
    o.cut_depth = 5.0;
    assert_eq!(pass_list(&o), [2.0, 4.0, 5.0]);
    o.keep_exact = false;
    assert_eq!(pass_list(&o).len(), 3);
    // A saved list for this very depth is used as it stands.
    o.last_thickness = 1.0;
    o.passes = vec![1.5, 5.0];
    assert_eq!(pass_list(&o), [1.5, 5.0]);
}

#[test]
fn going_to_where_the_tool_already_is_does_not_lift_it() {
    let mut e = Emit { moves: Vec::new(), m: M, project: None, top: 0.0, same_spot: SAME_SPOT_MM };
    e.feed(5.0, 5.0, -0.25);
    e.go_to(5.0, 5.0, -0.5);
    assert_eq!(e.moves.len(), 2);
    assert!(!e.moves[1].rapid && e.moves[1].p[2] == -0.5);
    e.go_to(5.0, 5.0, -0.5);
    assert_eq!(e.moves.len(), 2, "already there");
    // Anywhere else, up and across.
    e.go_to(9.0, 5.0, -0.5);
    assert!(e.moves[2].rapid && e.moves[2].p == [5.0, 5.0, M.safe_z()]);
}

#[test]
fn names_never_put_one_comment_inside_another() {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([10.0, 10.0], 4.0, 4.0, 0.0))]);
    o.tool.name = "End Mill (6 mm)".into();
    o.name = "Outside (top)".into();
    let moves = generate(&o, M, &J, None).unwrap();
    let path = PostPath { name: &o.name, tool: &o.tool, moves: &moves, dwell: 0.0, steps: None, notes: "", slow: None };
    let text = gcode(
        &[path],
        &PostSettings {
            inches: true,
            job_metric: false,
            origin: [0.0, 0.0],
            z_shift: 0.0,
            scale: 1.0,
            arcs: None,
            blend: None,
            home: M.home(),
            spin_up: 0.0,
        },
    );
    for line in text.lines() {
        let mut open = 0;
        for c in line.chars() {
            match c {
                '(' => open += 1,
                ')' => open -= 1,
                _ => {}
            }
            assert!((0..=1).contains(&open), "{line}");
        }
        assert_eq!(open, 0, "{line}");
    }
    assert!(text.contains("(Tool: End Mill [6 mm])"), "{text}");
}

#[test]
fn a_separate_last_pass_finishes_each_shape_before_the_next() {
    let squares = vec![Path::closed(rect([10.0, 10.0], 4.0, 4.0, 0.0)), Path::closed(rect([30.0, 10.0], 4.0, 4.0, 0.0))];
    let mut o = op(OpKind::Profile, squares);
    o.side = Side::Outside;
    o.tool.pass_depth = 0.25;
    o.cut_depth = 0.75;
    o.last_pass = true;
    o.last_allowance = 0.05;
    let moves = generate(&o, M, &J, None).unwrap();
    let cuts: Vec<[f64; 3]> = moves.iter().filter(|m| !m.rapid && m.p[2] < -1e-9).map(|m| m.p).collect();
    let shape = |p: &[f64; 3]| if p[0] < 20.0 { 0 } else { 1 };
    // All of one shape, then all of the other.
    let turns = cuts.windows(2).filter(|w| shape(&w[0]) != shape(&w[1])).count();
    assert_eq!(turns, 1, "{cuts:?}");
    // The rough loop stops a depth short: the last depth is only cut on the finish loop.
    let r = o.tool.dia / 2.0;
    let mut links = 0;
    for p in &cuts {
        let c = if shape(p) == 0 { 10.0 } else { 30.0 };
        // Distance from the square itself, so the rounded corners count the same as the sides.
        let off = ((p[0] - c).abs() - 2.0).max(0.0).hypot(((p[1] - 10.0).abs() - 2.0).max(0.0));
        if (p[2] + 0.75).abs() < 1e-9 {
            assert!((off - r).abs() < 0.02, "bottom only at the finish: {p:?} {off}");
        } else if (off - r).abs() < 0.02 {
            // The one move across to the finish loop, still at the height above it.
            links += 1;
        } else {
            assert!((off - r - 0.05).abs() < 0.02, "above that with the allowance: {p:?} {off}");
        }
    }
    assert_eq!(links, 2);
}

#[test]
fn the_finish_follows_the_rough_loop_without_a_lift() {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([10.0, 10.0], 4.0, 4.0, 0.0))]);
    o.side = Side::Outside;
    o.tool.pass_depth = 0.25;
    o.cut_depth = 0.75;
    o.last_pass = true;
    o.last_allowance = 0.05;
    let moves = generate(&o, M, &J, None).unwrap();
    let first = moves.iter().position(|m| !m.rapid && m.p[2] < -1e-9).unwrap();
    let bottom = moves.iter().position(|m| (m.p[2] + 0.75).abs() < 1e-9).unwrap();
    assert!(moves[first..bottom].iter().all(|m| !m.rapid && m.p[2] < -1e-9), "stays in the cut: {:?}", &moves[first..=bottom]);
    // Across at the height it was at, and only then down.
    assert!((moves[bottom - 1].p[2] + 0.5).abs() < 1e-9);
    assert_eq!(moves[bottom - 1].p[..2], moves[bottom].p[..2]);
    assert!(moves[bottom..].iter().skip_while(|m| !m.rapid).all(|m| m.rapid || m.p[2] > -1e-9));

    // A ramp or a lead brings its own way in, so the tool lifts first.
    o.ramp = true;
    o.ramp_distance = 0.5;
    let moves = generate(&o, M, &J, None).unwrap();
    let bottom = moves.iter().position(|m| (m.p[2] + 0.75).abs() < 1e-9).unwrap();
    assert!(moves[..bottom].iter().rev().take_while(|m| m.p[2] < 1e-9).count() < bottom);
    assert!(moves[..bottom].iter().rev().any(|m| m.rapid));
}

#[test]
fn the_finish_starts_where_the_tool_is_and_can_run_the_other_way() {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([10.0, 10.0], 4.0, 4.0, 0.0))]);
    o.side = Side::Outside;
    o.tool.pass_depth = 0.25;
    o.cut_depth = 0.5;
    o.last_pass = true;
    o.last_allowance = 0.05;
    let area = |moves: &[Move], at_bottom: bool| {
        let pts: Vec<[f64; 3]> =
            moves.iter().filter(|m| !m.rapid && ((m.p[2] + 0.5).abs() < 1e-9) == at_bottom && m.p[2] < -1e-9).map(|m| m.p).collect();
        (0..pts.len()).map(|i| pts[i][0] * pts[(i + 1) % pts.len()][1] - pts[(i + 1) % pts.len()][0] * pts[i][1]).sum::<f64>()
    };
    let same = generate(&o, M, &J, None).unwrap();
    assert!(area(&same, false) * area(&same, true) > 0.0, "same way round");
    // The way across is no longer than the allowance plus the gap to the nearest corner point.
    let bottom = same.iter().position(|m| (m.p[2] + 0.5).abs() < 1e-9).unwrap();
    let (a, b) = (same[bottom - 2].p, same[bottom - 1].p);
    assert!((a[0] - b[0]).hypot(a[1] - b[1]) < 0.2, "{a:?} {b:?}");
    o.last_reverse = true;
    let back = generate(&o, M, &J, None).unwrap();
    assert!(area(&back, false) * area(&back, true) < 0.0, "the other way round");
}

#[test]
fn a_whole_way_ramp_takes_the_rough_loop_to_the_last_depth_too() {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([10.0, 10.0], 4.0, 4.0, 0.0))]);
    o.side = Side::Outside;
    o.tool.pass_depth = 0.25;
    o.cut_depth = 0.5;
    o.last_pass = true;
    o.last_allowance = 0.05;
    o.ramp = true;
    o.ramp_kind = RampKind::Spiral;
    let moves = generate(&o, M, &J, None).unwrap();
    let r = o.tool.dia / 2.0;
    let gap = |p: &[f64; 3]| ((p[0] - 10.0).abs() - 2.0).max(0.0).hypot(((p[1] - 10.0).abs() - 2.0).max(0.0)) - r;
    let at_bottom: Vec<f64> = moves.iter().filter(|m| !m.rapid && (m.p[2] + 0.5).abs() < 1e-9).map(|m| gap(&m.p)).collect();
    assert!(at_bottom.iter().any(|g| (g - 0.05).abs() < 0.02), "rough at the last depth");
    assert!(at_bottom.iter().any(|g| g.abs() < 0.02), "finish at the last depth");
}

#[test]
fn no_allowance_means_no_separate_last_pass() {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([10.0, 10.0], 4.0, 4.0, 0.0))]);
    o.side = Side::Outside;
    o.tool.pass_depth = 0.25;
    o.cut_depth = 0.5;
    let plain = generate(&o, M, &J, None).unwrap();
    o.last_pass = true;
    o.last_allowance = 0.0;
    assert_eq!(generate(&o, M, &J, None).unwrap().len(), plain.len());
}

#[test]
fn with_one_pass_a_separate_last_pass_changes_nothing() {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([10.0, 10.0], 4.0, 4.0, 0.0))]);
    o.side = Side::Outside;
    o.tool.pass_depth = 10.0;
    o.cut_depth = 0.25;
    let plain = generate(&o, M, &J, None).unwrap();
    o.last_pass = true;
    o.last_allowance = 0.05;
    assert_eq!(generate(&o, M, &J, None).unwrap(), plain);
}

#[test]
fn a_single_pass_with_a_separate_last_pass_is_just_the_finish() {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([10.0, 10.0], 4.0, 4.0, 0.0))]);
    o.side = Side::Outside;
    o.tool.pass_depth = 10.0;
    o.cut_depth = 0.25;
    o.last_pass = true;
    o.last_allowance = 0.05;
    let moves = generate(&o, M, &J, None).unwrap();
    let r = o.tool.dia / 2.0;
    assert!(moves.iter().filter(|m| !m.rapid && m.p[2] < -1e-9).all(|m| (((m.p[0] - 10.0).abs() - 2.0)
        .max(0.0)
        .hypot(((m.p[1] - 10.0).abs() - 2.0).max(0.0))
        - r)
        .abs()
        < 0.02));
}

#[test]
fn a_kept_start_point_stays_kept() {
    let path = rect([50.0, 50.0], 80.0, 20.0, 0.0);
    let mut o = op(OpKind::Profile, vec![Path::closed(path.clone())]);
    o.tool.pass_depth = 10.0;
    o.cut_depth = 0.1;
    o.side = Side::On;
    o.start_at = StartAt::Keep;
    let first = cuts(&generate(&o, M, &J, None).unwrap())[0];
    assert!(path.iter().any(|p| (p[0] - first[0]).abs() < 1e-9 && (p[1] - first[1]).abs() < 1e-9), "{first:?}");
}

#[test]
fn tight_corners_are_cut_slower_and_long_sides_are_not() {
    // A 10 × 10 square at one depth, cut with a 0.25 tool.
    let mut moves = vec![Move { p: [0.0, 0.0, 0.2], rapid: true, join: false }, cut([0.0, 0.0, -0.1])];
    for p in [[10.0, 0.0], [10.0, 10.0], [0.0, 10.0], [0.0, 0.0]] {
        moves.push(cut([p[0], p[1], -0.1]));
    }
    let (out, slow) = slow_corners(&moves, 0.25, 0.5, 1.0);
    assert!(out.len() > moves.len(), "long sides split near the corners");
    let slowed: Vec<&Move> = out.iter().filter(|m| SlowMoves::share_at(Some(&slow), m.p) < 1.0).collect();
    assert!(slowed.iter().any(|m| m.p[0] == 10.0 && m.p[1] == 0.0), "the corner itself");
    // Each slow piece lies within one diameter of a corner.
    for w in out.windows(2) {
        if SlowMoves::share_at(Some(&slow), w[1].p) < 1.0 {
            let mid = [(w[0].p[0] + w[1].p[0]) / 2.0, (w[0].p[1] + w[1].p[1]) / 2.0];
            let near =
                [[10.0, 0.0], [10.0, 10.0], [0.0, 10.0]].iter().any(|c: &[f64; 2]| (mid[0] - c[0]).hypot(mid[1] - c[1]) <= 0.25 + 1e-9);
            assert!(near, "{mid:?}");
        }
    }
    // The plunge keeps its own rate, and the path is the same shape.
    assert!(SlowMoves::share_at(Some(&slow), [0.0, 0.0, -0.1]) == 1.0 || out[1].p == [0.0, 0.0, -0.1]);
    assert_eq!(out.last().unwrap().p, [0.0, 0.0, -0.1]);
}

#[test]
fn wide_curves_keep_their_rate_and_tight_ones_slow_down() {
    let ring = |r: f64| {
        let mut m = vec![Move { p: [r, 0.0, 0.2], rapid: true, join: false }, cut([r, 0.0, -0.1])];
        for k in 1..=72 {
            let a = std::f64::consts::TAU * k as f64 / 72.0;
            m.push(cut([r * a.cos(), r * a.sin(), -0.1]));
        }
        m
    };
    let (_, wide) = slow_corners(&ring(5.0), 0.25, 0.5, 1.0);
    assert!(wide.ends.is_empty(), "a 5 inch circle has no tight corner");
    let (_, tight) = slow_corners(&ring(0.15), 0.25, 0.5, 1.0);
    assert!(tight.ends.len() > 30, "a curve barely wider than the tool is slowed: {}", tight.ends.len());
}

#[test]
fn the_machine_file_lowers_the_rate_near_corners() {
    let t = default_tools().into_iter().next().unwrap();
    let mut moves = vec![Move { p: [0.0, 0.0, 0.2], rapid: true, join: false }, cut([0.0, 0.0, -0.1])];
    for p in [[4.0, 0.0], [4.0, 4.0]] {
        moves.push(cut([p[0], p[1], -0.1]));
    }
    let (moves, slow) = slow_corners(&moves, t.dia, 0.5, 1.0);
    let text = gcode(
        &[PostPath { name: "p", tool: &t, moves: &moves, dwell: 0.0, steps: None, notes: "", slow: Some(&slow) }],
        &PostSettings {
            inches: true,
            job_metric: false,
            origin: [0.0, 0.0],
            z_shift: 0.0,
            scale: 1.0,
            arcs: None,
            blend: None,
            home: M.home(),
            spin_up: 0.0,
        },
    );
    assert!(text.contains(&format!("F{:.1}", t.feed * 0.5)), "{text}");
    assert!(text.contains(&format!("F{:.1}", t.feed)));
}

#[test]
fn the_estimate_counts_slower_corners() {
    let t = default_tools().into_iter().next().unwrap();
    let mut moves = vec![cut([0.0, 0.0, -0.1])];
    for p in [[4.0, 0.0], [4.0, 4.0], [0.0, 4.0], [0.0, 0.0]] {
        moves.push(cut([p[0], p[1], -0.1]));
    }
    let plain = estimate_seconds(&moves, &t, 200.0, 0.0);
    let (split, slow) = slow_corners(&moves, t.dia, 0.5, 1.0);
    assert!((estimate_with(&split, &t, 200.0, 0.0, None) - plain).abs() <= 1.0, "splitting alone changes nothing");
    assert!(estimate_with(&split, &t, 200.0, 0.0, Some(&slow)) > plain);
}

#[test]
fn squared_distances_are_exact() {
    let (nx, ny) = (7, 5);
    let mut marked = vec![false; nx * ny];
    marked[2 * nx + 3] = true;
    let d = squared_distances(&marked, nx, ny);
    assert_eq!(d[2 * nx + 3], 0.0);
    assert_eq!(d[2 * nx + 6], 9.0);
    assert_eq!(d[4 * nx], 13.0);
}

#[test]
fn the_small_tool_clears_what_the_large_one_could_not_reach() {
    // A wide room with a narrow slot off it: 0.5 wide, too narrow for a 1 inch tool, wide
    // enough for a quarter inch tool to need more than its wall pass.
    let shape = Path::closed(vec![[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [2.25, 4.0], [2.25, 7.0], [1.75, 7.0], [1.75, 4.0], [0.0, 4.0]]);
    let mut o = op(OpKind::Pocket, vec![shape]);
    o.tool.dia = 0.125;
    o.rest_only = true;
    let mut big = o.tool.clone();
    big.dia = 1.0;
    o.clearance_tool = Some(big);
    let with_rest = generate(&o, M, &J, None).unwrap().to_vec();
    o.clearance_tool = None;
    let wall_only = generate(&o, M, &J, None).unwrap().to_vec();
    // The slot's middle line: the wall pass alone stays 0.0625 from the walls and can't reach it.
    let near_mid = |moves: &[Move]| moves.iter().any(|m| !m.rapid && (m.p[0] - 2.0).abs() < 0.12 && m.p[1] > 4.8 && m.p[1] < 6.5);
    assert!(!near_mid(&wall_only));
    assert!(near_mid(&with_rest), "the slot is cleared");
    // The open room, which the large tool reaches, isn't cut again in its middle.
    assert!(!with_rest.iter().any(|m| !m.rapid && (m.p[0] - 2.0).abs() < 0.5 && (m.p[1] - 2.0).abs() < 0.5));
}

/// Several clearing tools, largest first: each smaller one clears only what the one before it
/// couldn't reach, and the toolpath's own tool only what the smallest couldn't.
#[test]
fn a_chain_of_clearing_tools_leaves_each_only_what_the_one_before_missed() {
    let shape = Path::closed(vec![[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [2.25, 4.0], [2.25, 7.0], [1.75, 7.0], [1.75, 4.0], [0.0, 4.0]]);
    let mut o = op(OpKind::Pocket, vec![shape]);
    o.tool.dia = 0.125;
    let tool = |dia: f64| Tool { dia, ..o.tool.clone() };
    // Out of order, one too big, one smaller than the toolpath's own tool, one twice.
    o.clearance_tool = Some(tool(1.0));
    o.more_clearance = vec![tool(0.0625), tool(0.375), tool(1.5), tool(0.375)];
    let chain: Vec<f64> = o.clearing_chain().iter().map(|t| t.dia).collect();
    assert_eq!(chain, vec![1.0, 0.375], "largest first, only those in between");
    assert_eq!(o.last_clearance().map(|t| t.dia), Some(0.375));
    // The middle tool, after the big one: it clears the slot. A cut runs along the slot's
    // middle when a cutting move near x = 2 passes through its middle stretch.
    let near_mid = |moves: &[Move]| {
        moves.windows(2).any(|w| {
            let (p, q) = (w[0].p, w[1].p);
            !w[1].rapid
                && q[2] < 0.0
                && (p[0] - 2.0).abs() < 0.12
                && (q[0] - 2.0).abs() < 0.12
                && p[1].min(q[1]) < 6.5
                && p[1].max(q[1]) > 4.8
        })
    };
    let mut middle = o.clone();
    (middle.tool, middle.clearance_tool, middle.more_clearance, middle.rest_only) = (tool(0.375), Some(tool(1.0)), Vec::new(), true);
    assert!(near_mid(&generate(&middle, M, &J, None).unwrap()), "the middle tool clears the slot");
    // The toolpath's own tool after both: the slot is already cleared, so only its wall.
    o.rest_only = true;
    assert!(!near_mid(&generate(&o, M, &J, None).unwrap()), "the small tool leaves the slot's middle alone");
    // With only the big one before it, the small tool would clear the slot itself.
    o.more_clearance.clear();
    assert!(near_mid(&generate(&o, M, &J, None).unwrap()));
}

#[test]
fn adaptive_clearing_clears_the_pocket_without_heavy_bites() {
    let mut o = op(OpKind::Pocket, vec![Path::closed(rect([5.0, 5.0], 3.0, 2.0, 0.0))]);
    o.tool.dia = 0.25;
    o.adaptive = true;
    let moves = generate(&o, M, &J, None).unwrap().to_vec();
    let cut = cuts(&moves);
    // It reaches the whole floor: every point well inside is passed near by the cutter.
    for (x, y) in [(5.0, 5.0), (4.0, 4.4), (6.2, 5.6), (3.8, 5.7), (6.3, 4.3)] {
        assert!(cut.iter().any(|p| p[2] < 0.0 && (p[0] - x).hypot(p[1] - y) < 0.13), "({x}, {y}) is left");
    }
    // Never closer to the wall than the cutter's radius.
    assert!(cut
        .iter()
        .filter(|p| p[2] < 0.0)
        .all(|p| (p[0] - 5.0).abs() <= 1.5 - 0.125 + 1e-3 && (p[1] - 5.0).abs() <= 1.0 - 0.125 + 1e-3));
    // Few lifts: most hops from one stretch to the next stay down.
    let lifts = moves.windows(2).filter(|w| w[1].rapid && w[1].p[2] > w[0].p[2] && w[0].p[2] < 0.0).count();
    assert!(lifts < 12, "{lifts} lifts");
    // Many small steps rather than a few rings.
    let plain = {
        let mut q = o.clone();
        q.adaptive = false;
        cuts(&generate(&q, M, &J, None).unwrap()).len()
    };
    assert!(cut.len() > plain);
}

#[test]
fn adaptive_clearing_comes_down_in_a_helix_with_ramping_on() {
    let mut o = op(OpKind::Pocket, vec![Path::closed(rect([5.0, 5.0], 3.0, 2.0, 0.0))]);
    o.tool.dia = 0.25;
    o.adaptive = true;
    o.ramp = true;
    o.ramp_kind = RampKind::Spiral;
    let moves = generate(&o, M, &J, None).unwrap().to_vec();
    // The first cut into the material, at each depth, goes down sideways round the helix.
    let downs: Vec<&[Move]> = moves.windows(2).filter(|w| !w[1].rapid && w[1].p[2] < w[0].p[2] - 1e-9 && w[1].p[2] < -1e-9).collect();
    let first = downs.first().unwrap();
    assert!((first[1].p[0] - first[0].p[0]).hypot(first[1].p[1] - first[0].p[1]) > 1e-6, "not a straight plunge");
    let sideways = downs.iter().filter(|w| (w[1].p[0] - w[0].p[0]).hypot(w[1].p[1] - w[0].p[1]) > 1e-6).count();
    assert!(sideways >= 48, "{sideways}");
}

#[test]
fn open_lines_start_from_the_nearer_end_when_either_way_is_ticked() {
    let lines = vec![Path::open(vec![[1.0, 1.0], [4.0, 1.0]]), Path::open(vec![[8.0, 2.0], [4.0, 2.0]])];
    let mut o = op(OpKind::Profile, lines);
    o.side = Side::On;
    o.order = Order::AsDrawn;
    o.order_choices = None;
    o.tool.pass_depth = 10.0;
    // Between the lines: the trips out from home and back left out.
    let travel = |o: &Op| rapid_travel(working_moves(&generate(o, M, &J, None).unwrap()));
    let drawn = travel(&o);
    o.open_either_way = true;
    let moves = generate(&o, M, &J, None).unwrap();
    let second_start = moves.iter().filter(|m| !m.rapid && m.p[2] < 0.0 && (m.p[1] - 2.0).abs() < 1e-9).map(|m| m.p[0]).next().unwrap();
    assert!((second_start - 4.0).abs() < 1e-9, "the second line from its end at x = 4, not 8: {second_start}");
    assert!(travel(&o) < drawn - 3.0, "{} against {drawn}", travel(&o));
    // Off, nothing changes: the second line from where it was drawn to start.
    o.open_either_way = false;
    assert!((travel(&o) - drawn).abs() < 1e-12);
}

#[test]
fn a_moulding_finds_its_profile_whatever_order_the_shapes_were_picked_in() {
    let profile = Path::open(vec![[0.0, 0.0], [0.3, 0.2], [0.6, 0.25]]);
    let rail = Path::closed(rect([5.0, 5.0], 6.0, 4.0, 0.0));
    let mut o = op(OpKind::Moulding, vec![profile.clone(), rail.clone()]);
    assert!(o.moulding_auto, "on for a new moulding");
    let (found, rails) = moulding_parts(&o).unwrap();
    assert_eq!(found.pts, profile.pts);
    assert_eq!(rails.len(), 1);
    // Off: the last picked is the profile, as in files from before.
    o.moulding_auto = false;
    assert_eq!(moulding_parts(&o).unwrap().0.pts, rail.pts);
    o.moulding_auto = true;
    // Picked the usual way round, the same moves either way.
    o.paths = vec![rail, profile];
    let auto = generate(&o, M, &J, None).unwrap();
    o.moulding_auto = false;
    assert_eq!(generate(&o, M, &J, None).unwrap(), auto);
    // The strip: the rail's two edges, half the profile's 0.6 width either side.
    let band = moulding_band(&o);
    assert_eq!(band.len(), 1);
    for (side, x) in band[0].iter().zip([2.0 + 0.3, 2.0 - 0.3]) {
        assert!(side.iter().any(|q| (q[0] - x).abs() < 1e-9), "{side:?}");
    }
}

/// Times an offset pocket and a raster pocket on a large invented plate with holes. Run with
/// `cargo test --release time_a_large_pocket -- --ignored --nocapture`.
#[test]
#[ignore = "timing probe: prints durations, run by hand"]
fn time_a_large_pocket() {
    let mut shapes = vec![Path::closed(rect([6.0, 4.0], 12.0, 8.0, 0.0))];
    for i in 0..4 {
        for j in 0..3 {
            shapes.push(Path::closed(circle([1.8 + i as f64 * 2.8, 1.5 + j as f64 * 2.5], 0.6)));
        }
    }
    for raster in [false, true] {
        let mut o = op(OpKind::Pocket, shapes.clone());
        o.raster = raster;
        let start = std::time::Instant::now();
        let moves = generate(&o, M, &J, None).unwrap();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for m in &moves {
            std::hash::Hash::hash(&m.p.map(f64::to_bits), &mut h);
        }
        eprintln!(
            "POCKET raster={raster} {:.3} s, {} moves, {:x}",
            start.elapsed().as_secs_f64(),
            moves.len(),
            std::hash::Hasher::finish(&h)
        );
    }
}

/// How long toolpaths on many small shapes take:
/// `cargo test --release time_many_shapes -- --ignored --nocapture`.
#[test]
#[ignore = "timing probe: prints durations, run by hand; BURIN_SIDE=<n> sets how many shapes a side"]
fn time_many_shapes() {
    let side = std::env::var("BURIN_SIDE").ok().and_then(|v| v.parse().ok()).unwrap_or(20);
    let mut shapes = Vec::new();
    for i in 0..side * side {
        let c = [0.25 + (i % side) as f64 * 0.5, 0.25 + (i / side) as f64 * 0.5];
        shapes.push(Path::closed(circle(c, 0.2)));
    }
    let big = JobSize::new(side as f64 * 0.5, side as f64 * 0.5, 0.5);
    for kind in [OpKind::Profile, OpKind::Pocket, OpKind::VCarve, OpKind::Drill] {
        let mut o = op(kind, shapes.clone());
        o.tool.dia = 0.125;
        o.stepover = 0.05;
        if kind == OpKind::VCarve {
            o.tool.kind = ToolKind::VBit;
            o.tool.angle = 90.0;
        }
        let start = std::time::Instant::now();
        match generate(&o, M, &big, None) {
            Ok(moves) => eprintln!("{kind:?}, {} shapes: {:.3} s, {} moves", shapes.len(), start.elapsed().as_secs_f64(), moves.len()),
            Err(e) => eprintln!("{kind:?}: {e}"),
        }
    }
}

#[test]
fn settings_change_unit_length_by_length() {
    let before = op_with_every_field_set();
    let k = 1.0 / 25.4;
    let mut after = before.clone();
    after.change_units(k, false);
    let (was, is) = (fields(&before), fields(&after));
    // A field kept out of the saved form when empty would escape the checks below.
    assert_eq!(was.len(), 91, "set every field in `op_with_every_field_set`, and say here whether a new one is a length");
    assert_eq!(is.len(), was.len());
    for (name, old) in &was {
        let new = &is[name];
        let expected = match name.as_str() {
            // Exactly the old number times k: nothing more is done to a length.
            n if LENGTHS.contains(&n) => {
                assert_ne!(every_number_times(old, 2.0), *old, "{name} holds no length to check");
                every_number_times(old, k)
            }
            // Tools turn into the job's unit by their own rule, whichever unit they were in.
            "tool" => serde_json::to_value(before.tool.in_units(false)).unwrap(),
            "clearance_tool" => serde_json::to_value(before.clearance_tool.as_ref().map(|t| t.in_units(false))).unwrap(),
            "more_clearance" => serde_json::to_value(before.more_clearance.iter().map(|t| t.in_units(false)).collect::<Vec<_>>()).unwrap(),
            "selector" => {
                let mut f = before.selector.clone().unwrap();
                (f.diameter, f.tolerance) = (f.diameter * k, f.tolerance * k);
                serde_json::to_value(f).unwrap()
            }
            "photo" => {
                let mut p = before.photo.clone().unwrap();
                (p.at, p.size) = ([p.at[0] * k, p.at[1] * k], [p.size[0] * k, p.size[1] * k]);
                serde_json::to_value(p).unwrap()
            }
            // Angles, shares, seconds, counts, choices, names and typed sums stay.
            _ => old.clone(),
        };
        assert_eq!(*new, expected, "{name}");
    }
    assert!(!after.tool.metric && !after.more_clearance[1].metric);
    assert_eq!(after.more_clearance[1], before.more_clearance[1], "a tool already in the new unit is left alone");
    assert!((after.thread_pitch - 1.5 / 25.4).abs() < 1e-12 && (after.tab_spots[1][0] - 25.0 / 25.4).abs() < 1e-12);
}

#[test]
fn settings_come_back_from_the_other_unit() {
    let mut start = op_with_every_field_set();
    // Tools in the job's unit, as they are in a job: one in another unit would rightly stay converted.
    start.more_clearance[1] = start.more_clearance[1].in_units(true);
    let mut back = start.clone();
    back.change_units(1.0 / 25.4, false);
    assert!((back.cut_depth - 7.0 / 25.4).abs() < 1e-12);
    back.change_units(25.4, true);
    close(&serde_json::to_value(&start).unwrap(), &serde_json::to_value(&back).unwrap(), "op");
}

// ----- What every toolpath must hold to -----

#[test]
fn the_checker_sees_each_kind_of_fault() {
    let t = tool("End Mill (0.25 inch)");
    let limits = Limits { m: M, tool: &t, deepest: 0.5, on_model: false };
    let fast = |p: [f64; 3]| Move { p, rapid: true, join: false };
    let cut = |p: [f64; 3]| Move { p, rapid: false, join: false };
    let good =
        vec![fast(M.home()), fast([1.0, 1.0, 0.2]), cut([1.0, 1.0, -0.5]), cut([2.0, 1.0, -0.5]), fast([2.0, 1.0, 0.2]), fast(M.home())];
    assert_eq!(faults(&good, &limits), Vec::<String>::new());
    let with = |k: usize, m: Move| {
        let mut bad = good.clone();
        bad[k] = m;
        faults(&bad, &limits).join("; ")
    };
    assert!(with(2, cut([1.0, 1.0, -0.6])).contains("deeper"));
    assert!(with(3, cut([2.0, f64::NAN, -0.5])).contains("not a place"));
    assert!(with(4, fast([3.0, 1.0, 0.2])).contains("sideways"));
    assert!(with(1, fast([1.0, 1.0, 0.1])).contains("sideways"));
    assert!(with(5, fast([0.0, 0.0, 0.0])).contains("home"));
    let mut low = good.clone();
    low.insert(2, fast([1.0, 1.0, -0.1]));
    assert!(faults(&low, &limits).join("; ").contains("into the material"));
    let mut stays = good.clone();
    stays.remove(4);
    assert!(faults(&stays, &limits).join("; ").contains("below the safe height"));
    let still = Tool { feed: 0.0, ..t.clone() };
    assert!(faults(&good, &Limits { tool: &still, ..limits }).join("; ").contains("rate"));
}

// ----- Profiles: leads on open lines, ramps on leads, loops with no size -----

/// An open line has no waste side to fit a lead to: the lead comes in square on the right of the
/// way it is cut, whole, and goes out the same side, at every pass.
#[test]
fn an_open_line_is_led_into_and_out_of_at_every_pass() {
    let mut o = op(OpKind::Profile, vec![Path::open(vec![[2.0, 5.0], [8.0, 5.0]])]);
    (o.side, o.cut_depth) = (Side::On, 0.25);
    (o.lead, o.lead_distance, o.lead_circular, o.lead_angle, o.lead_out) = (true, 0.5, false, 90.0, true);
    let passes = runs(&safe(&o));
    assert_eq!(passes.len(), pass_count(0.0, 0.25, o.tool.pass_depth), "one stretch of cutting for each pass");
    for (run, z) in passes.iter().zip([-0.125, -0.25]) {
        let mut flat: Vec<P> = run.iter().map(|p| [p[0], p[1]]).collect();
        flat.dedup();
        assert_eq!(flat, vec![[2.0, 4.5], [2.0, 5.0], [8.0, 5.0], [8.0, 4.5]], "in by the lead, along the line, out by the lead");
        assert!(run.iter().all(|p| (p[2] - z).abs() < 1e-9), "the whole pass at {z}: {run:?}");
    }
    // Cut there and back, a line with leads still starts every pass from its lead.
    o.zigzag_open = true;
    let back = runs(&safe(&o));
    assert!(back.len() == 2 && back.iter().all(|run| run[0][0] == 2.0 && run[0][1] == 4.5), "{back:?}");
}

/// A zig-zag down a round lead: from the lead's far end straight to the point 95% of the way
/// along its arc, half way down, back to the far end at depth, then round the arc to the cut.
#[test]
fn a_zig_zag_goes_down_a_round_lead_and_then_follows_its_arc() {
    let mut o = lead_op(Side::Outside);
    (o.ramp, o.ramp_on_lead, o.ramp_kind) = (true, true, RampKind::ZigZag);
    (o.lead_circular, o.lead_radius, o.lead_distance) = (true, 0.5, 0.75);
    let c = cuts(&safe(&o));
    // The cut starts at the middle of the top side; the arc's centre is its radius further out.
    let reach = c.iter().position(|p| (p[0] - 5.0).abs() < 1e-9 && (p[1] - 7.125).abs() < 1e-9).expect("the start of the cut");
    let from_centre = |p: &[f64; 3]| (p[0] - 5.0).hypot(p[1] - 7.625);
    assert!(reach >= 5, "a lead of several points: {reach}");
    assert!(c[0][2].abs() < 1e-9, "starts at the surface: {:?}", c[0]);
    assert!((c[1][2] + 0.125).abs() < 1e-9, "half way down at the turn: {:?}", c[1]);
    assert!((from_centre(&c[1]) - 0.5).abs() < 2e-3, "the turn is on the arc: {}", from_centre(&c[1]));
    // The arc is 0.75 long and the turn 95% of the way along it: 0.0375 short of the cut.
    let short = (c[1][0] - 5.0).hypot(c[1][1] - 7.125);
    assert!((short - 0.0375).abs() < 1e-3, "{short}");
    assert!(
        (c[2][0] - c[0][0]).abs() < 1e-9 && (c[2][1] - c[0][1]).abs() < 1e-9 && (c[2][2] + 0.25).abs() < 1e-9,
        "back at depth: {:?}",
        c[2]
    );
    for p in &c[2..=reach] {
        assert!((from_centre(p) - 0.5).abs() < 1e-6 && (p[2] + 0.25).abs() < 1e-9, "round the arc at depth: {p:?}");
    }
    assert!(c[2..=reach].windows(2).all(|w| w[1][0] > w[0][0]), "towards the cut all the way");
}

/// A closed shape with no size (three points a fraction of a thousandth of a millimetre apart)
/// has no direction to set off in, so no lead can be turned to it: like a shape whose points are
/// all the same one, it is cut where it is, to its depth, by a plunge on the spot. A lead a part
/// of its length, pointing wherever so small a shape happens to, would be worse than none.
#[test]
fn a_loop_with_no_size_is_cut_where_it_is() {
    let dots = [2e-10, 2e-9, 0.0].map(|s| vec![[5.0, 5.0], [5.0 + s, 5.0], [5.0, 5.0 + s]]);
    for (dot, out) in dots.into_iter().flat_map(|d| [(d.clone(), false), (d, true)]) {
        let said = format!("{dot:?}, lead out {out}");
        let mut o = op(OpKind::Profile, vec![Path::closed(dot)]);
        (o.side, o.cut_depth) = (Side::On, 0.25);
        (o.lead, o.lead_distance, o.lead_circular, o.lead_angle, o.lead_out) = (true, 0.5, false, 90.0, out);
        let cut = cuts(&safe(&o));
        let far = cut.iter().map(|p| (p[0] - 5.0).hypot(p[1] - 5.0)).fold(0.0, f64::max);
        assert!(far < 1e-8, "{said}: no lead, yet the tool cuts {far} away");
        assert!((cut.iter().map(|p| p[2]).fold(0.0, f64::min) + 0.25).abs() < 1e-9, "{said}: to its depth");
    }
}

/// A ramp the whole way round has no way round on an open line: it goes down along the whole
/// line and back, half the depth each way, then cuts the line at depth.
#[test]
fn a_whole_way_ramp_on_an_open_line_goes_down_there_and_back() {
    let mut o = op(OpKind::Profile, vec![Path::open(vec![[2.0, 5.0], [8.0, 5.0]])]);
    (o.side, o.cut_depth, o.tool.pass_depth) = (Side::On, 0.25, 10.0);
    (o.ramp, o.ramp_kind) = (true, RampKind::Spiral);
    let passes = runs(&safe(&o));
    assert_eq!(passes.len(), 1);
    let mut c = passes[0].clone();
    c.dedup();
    let expected = [[2.0, 5.0, 0.0], [8.0, 5.0, -0.125], [2.0, 5.0, -0.25], [8.0, 5.0, -0.25]];
    assert!(c.len() == 4 && c.iter().zip(expected).all(|(a, b)| near(*a, b)), "{c:?}");
}

/// A lead whose very first stretch crosses another loop of the toolpath is left out: the cut
/// then starts on its own loop.
#[test]
fn a_lead_with_another_loop_right_beside_it_is_left_out() {
    // Two squares 0.3 apart, cut outside with a 0.25 tool: their loops pass 0.05 from each other.
    let squares = vec![Path::closed(rect([3.0, 5.0], 2.0, 2.0, 0.0)), Path::closed(rect([5.3, 5.0], 2.0, 2.0, 0.0))];
    let mut o = op(OpKind::Profile, squares);
    (o.tool.pass_depth, o.cut_depth) = (10.0, 0.25);
    (o.lead, o.lead_distance, o.lead_circular, o.lead_angle) = (true, 0.5, false, 90.0);
    // Every loop starts at the middle of its right side: the first square's faces the second.
    o.start_at = StartAt::Near(3);
    let passes = runs(&safe(&o));
    assert_eq!(passes.len(), 2, "one stretch for each square");
    let left = passes.iter().find(|run| run.iter().all(|p| p[0] < 4.15)).expect("the first square's loop keeps to its own side");
    assert!((left[0][0] - 4.125).abs() < 1e-6 && (left[0][1] - 5.0).abs() < 1e-6, "it starts on its loop, with no lead: {:?}", left[0]);
    let right = passes.iter().find(|run| run.iter().any(|p| p[0] > 6.0)).unwrap();
    assert!((right[0][0] - 6.925).abs() < 1e-6, "the other square's lead has room and is whole: {:?}", right[0]);
    // The tool's edge never comes inside either square.
    for p in passes.iter().flatten() {
        let off = |cx: f64| ((p[0] - cx).abs() - 1.0).max(0.0).hypot(((p[1] - 5.0).abs() - 1.0).max(0.0));
        assert!(off(3.0) >= 0.125 - 1e-3 && off(5.3) >= 0.125 - 1e-3, "{p:?}");
    }
}

// ----- Adaptive pockets: grids, places with no room, jumps -----

/// On a field of more than three million cells the material is kept on a coarser grid, and the
/// steps are then a cell of that grid long. Every point still leaves the cutter clear of the walls.
/// (No pocket made by `generate` has such a field: it holds about 900 by 900 cells at most.)
#[test]
fn an_adaptive_pocket_on_a_very_fine_field_works_on_a_coarser_grid() {
    let square = [Path::closed(rect([50.0, 50.0], 100.0, 100.0, 0.0))];
    let field = Field::build(&square, 1.0, 1800).unwrap();
    assert!(field.nx * field.ny > 3_000_000, "{} cells", field.nx * field.ny);
    let tool = 0.01;
    let paths = adaptive_paths(&field, (&square, 0.0), tool, tool, 0.008, true, None);
    let pts = &paths[0].0;
    assert!(pts.len() > 10, "{}", pts.len());
    for w in pts.windows(2) {
        let step = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        assert!((step - field.cell * 1.25).abs() < 1e-9, "a step of {step} on a field of cells {}", field.cell);
    }
    assert!(pts.iter().all(|p| field.sample(p[0], p[1]) >= tool), "inside, the tool's radius from the walls");
}

/// Where the cutter fits nowhere there is nothing to clear: no path, and the toolpath says why.
#[test]
fn an_adaptive_pocket_too_narrow_for_its_tool_is_refused() {
    let mut o = op(OpKind::Pocket, vec![Path::closed(rect([5.0, 5.0], 3.0, 0.2, 0.0))]);
    o.adaptive = true;
    assert!(adaptive_paths(&pocket_field(&o), walls_of(&o), 0.125, 0.125, 0.1, true, None).is_empty());
    assert!(generate(&o, M, &J, None).unwrap_err().contains("too wide"));
    // With an allowance that leaves no room either.
    o.paths = vec![Path::closed(rect([5.0, 5.0], 3.0, 0.3, 0.0))];
    o.allowance = 0.05;
    assert!(generate(&o, M, &J, None).unwrap_err().contains("too wide"));
}

/// A hole hardly wider than the tool: coming down in its middle takes all there is, so the
/// clearing stops there, and the toolpath is one plunge for each pass and the ring round the wall.
#[test]
fn an_adaptive_pocket_with_nothing_left_after_the_plunge_stops_there() {
    let mut o = op(OpKind::Pocket, vec![Path::closed(circle([5.0, 5.0], 0.135))]);
    o.adaptive = true;
    let paths = adaptive_paths(&pocket_field(&o), walls_of(&o), 0.125, 0.125, 0.1, true, None);
    assert_eq!(paths.iter().map(|p| p.0.len()).collect::<Vec<_>>(), vec![1], "one place to come down at");
    assert!((paths[0].0[0][0] - 5.0).hypot(paths[0].0[0][1] - 5.0) <= 0.01 + 1e-9);
    let moves = safe(&o);
    let cut = cuts(&moves);
    assert!(cut.iter().all(|p| (p[0] - 5.0).hypot(p[1] - 5.0) <= 0.01 + 1e-3), "the tool's middle stays within the hole's 0.01 of play");
    let levels = pass_list(&o);
    assert_eq!(levels.len(), 4);
    for d in levels {
        assert!(cut.iter().any(|p| (p[2] + d).abs() < 1e-9), "cut at {d}");
    }
}

/// Round an island the cutter can't always get to the next place with material by staying
/// down: it lifts, comes down there and goes on along the edge of what is left. Nothing it
/// cuts, joins between stretches included, comes nearer a wall than its radius.
#[test]
fn an_adaptive_pocket_lifts_to_go_round_an_island_and_carries_on() {
    let shapes = vec![Path::closed(rect([5.0, 5.0], 4.0, 3.0, 0.0)), Path::closed(rect([5.0, 5.0], 1.0, 2.2, 0.0))];
    let mut o = op(OpKind::Pocket, shapes);
    (o.adaptive, o.tool.pass_depth, o.cut_depth) = (true, 10.0, 0.25);
    let field = pocket_field(&o);
    let paths = adaptive_paths(&field, walls_of(&o), 0.125, 0.125, step_of(&o), o.climb, None);
    // Each stretch reached by lifting, with those that go on from it without lifting.
    let mut lifted: Vec<usize> = Vec::new();
    for (pts, stay_down) in &paths[1..] {
        if !stay_down {
            lifted.push(pts.len());
        } else if let Some(points) = lifted.last_mut() {
            *points += pts.len();
        }
    }
    assert!(!lifted.is_empty(), "some stretch is reached by lifting");
    assert!(lifted.iter().any(|points| *points >= 3), "and goes on from where the tool comes down: {lifted:?}");
    let moves = safe(&o);
    for w in moves.windows(2).filter(|w| !w[1].rapid && w[1].p[2] < 0.0) {
        let middle = [(w[0].p[0] + w[1].p[0]) / 2.0, (w[0].p[1] + w[1].p[1]) / 2.0];
        for q in [middle, [w[1].p[0], w[1].p[1]]] {
            assert!(field.sample(q[0], q[1]) >= 0.125 - 2.0 * field.cell, "{q:?} is {} from a wall", field.sample(q[0], q[1]));
        }
    }
    // Each lift between stretches comes down again at the depth, and everything is cleared.
    let lifts = moves.windows(2).filter(|w| w[1].rapid && !w[0].rapid).count();
    assert!(lifts > 2, "{lifts} lifts");
    assert!((deepest_move(&moves) - 0.25).abs() < 1e-9);
    let left = left_in(&o, &moves);
    assert!(left.is_empty(), "{} places left, the first {:?}", left.len(), left.first());
}

/// Tight round its deepest point, a pocket's helix down is smaller than half the cutter's
/// radius, and with no room at all the tool comes straight down.
#[test]
fn an_adaptive_pocket_comes_down_in_a_smaller_helix_where_it_is_tight() {
    let mut o = op(OpKind::Pocket, vec![Path::closed(rect([5.0, 5.0], 3.0, 0.3, 0.0))]);
    (o.adaptive, o.ramp, o.tool.pass_depth, o.cut_depth) = (true, true, 10.0, 0.25);
    // 0.15 from each wall at the most, the cutter's middle 0.125 from them: 0.025 of room.
    let (middle, helix) = adaptive_helix(&pocket_field(&o), &o.paths, 0.125, 0.125);
    assert!((helix - 0.025).abs() < 1e-6 && (middle[1] - 5.0).abs() < 1e-6, "{helix} round {middle:?}");
    let moves = safe(&o);
    let down: Vec<[f64; 3]> = cuts(&moves).into_iter().take_while(|p| p[2] > -0.25 + 1e-9).collect();
    assert!(down.len() >= 12, "down round a helix: {} moves", down.len());
    assert!(
        down.windows(2).all(|w| w[1][2] < w[0][2] && (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]) > 1e-6),
        "going down sideways all the way"
    );
    let (lo, hi) = down.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p[1]), hi.max(p[1])));
    assert!((hi - lo - 2.0 * helix).abs() < 1e-3, "a circle of that radius: {} across", hi - lo);
    // A slot just the tool's width: no helix, a plunge.
    o.paths = vec![Path::closed(rect([5.0, 5.0], 3.0, 0.2505, 0.0))];
    assert!(adaptive_helix(&pocket_field(&o), &o.paths, 0.125, 0.125).1 < pocket_field(&o).cell);
    let moves = safe(&o);
    assert_eq!(plunges(&moves), 1, "straight down, once");
}

/// The helix down must leave the cutter clear of the walls like every other cut.
#[test]
fn an_adaptive_pocket_helix_stays_clear_of_the_walls() {
    let mut o = op(OpKind::Pocket, vec![Path::closed(rect([5.0, 5.0], 3.0, 0.3, 0.0))]);
    (o.adaptive, o.ramp, o.tool.pass_depth, o.cut_depth) = (true, true, 10.0, 0.25);
    for p in cuts(&safe(&o)).iter().filter(|p| p[2] < 0.0) {
        assert!((p[1] - 5.0).abs() <= 0.025 + 1e-3 && (p[0] - 5.0).abs() <= 1.375 + 1e-3, "{p:?} is nearer a wall than the tool's radius");
    }
}

/// Slots from just wider than the tool to wide enough for the whole helix, level and turned,
/// wherever they lie on the grid, in inches and in millimetres, with and without an allowance:
/// the helix down is on the slot's middle line and as wide as the slot leaves room for, and no
/// cut of it comes nearer a wall than the tool's radius and the allowance.
#[test]
fn an_adaptive_pocket_helix_fits_slots_of_any_width_anywhere_on_the_grid() {
    let mut off_the_middle = 0.0f64;
    for metric in [false, true] {
        for (wide, leave) in [(1.03, 0.0), (1.08, 0.0), (1.2, 0.0), (1.45, 0.0), (1.7, 0.0), (1.1, 0.04), (1.3, 0.05)] {
            for part in [0.0, 0.3, 0.55, 0.8] {
                let level = helix_pocket(metric, leave, &[nicked_slot(wide, part / 12.0)]);
                let found = helix_faults(&level);
                assert!(found.is_empty(), "metric {metric}, {wide} wide, leaving {leave}, nick {part}: {}", found[0]);
                // On the middle line, with the room there is across the slot; over the nick there
                // is a little more, when the helix happens to be there.
                let d = level.tool.dia;
                let field = pocket_field(&level);
                let (middle, r) = adaptive_helix(&field, &level.paths, d / 2.0, d / 2.0 + leave * d);
                let fits = ((wide - 1.0) / 2.0 - leave).min(0.25) * d;
                let over_the_nick = part > 0.0 && (middle[0] - 15.15 * d).abs() < 0.5 * d;
                assert!(r > fits - 1e-5 * d, "metric {metric}, {wide} wide, nick {part}: a helix of {r}, {fits} fits");
                assert!(over_the_nick || r < fits + 1e-9 * d, "metric {metric}, {wide} wide, nick {part}: a helix of {r}, {fits} fits");
                assert!(over_the_nick || fits >= 0.25 * d || (middle[1] - 20.0 * d).abs() < 1e-5 * d, "{middle:?} is off the middle line");
                // Where the grid alone would have put it.
                if let Some((grid, _)) =
                    adaptive_paths(&field, walls_of(&level), d / 2.0, d / 2.0 + leave * d, step_of(&level), true, None).first()
                {
                    off_the_middle = off_the_middle.max((grid[0][1] - 20.0 * d).abs() / d);
                }
            }
            for angle in [0.4, 1.1] {
                let found = helix_faults(&helix_pocket(metric, leave, &[turned_slot(wide, angle)]));
                assert!(found.is_empty(), "metric {metric}, {wide} wide, leaving {leave}, turned {angle}: {}", found[0]);
            }
        }
    }
    // The slots tried do lie off the grid: its deepest point is up to half a cell from the middle.
    assert!(off_the_middle > 0.03, "the grid's deepest point is {off_the_middle} of the tool's size off the middle at most");
}

/// The same round an island: a channel of one width all round a rectangle and round a circle.
#[test]
fn an_adaptive_pocket_helix_stays_clear_of_an_island() {
    for metric in [false, true] {
        for (wide, leave) in [(1.08, 0.0), (1.2, 0.0), (1.6, 0.0), (1.3, 0.05)] {
            for part in [0.0, 0.4] {
                let grow = part / 12.0;
                let boxed = [rect([20.0, 20.0], 8.0 + grow, 6.0, 0.0), rect([20.0, 20.0], 8.0 + grow - 2.0 * wide, 6.0 - 2.0 * wide, 0.0)];
                let ring = [circle([20.0, 20.0], 3.0 + grow), circle([20.0, 20.0], 3.0 + grow - wide)];
                for (name, shapes) in [("a rectangle", boxed), ("a circle", ring)] {
                    let found = helix_faults(&helix_pocket(metric, leave, &shapes));
                    assert!(found.is_empty(), "metric {metric}, {wide} round {name}, leaving {leave}, grown {part}: {}", found[0]);
                }
            }
        }
    }
}

/// A step of an adaptive pocket ends where the tool may be, and the straight way there must not
/// pass nearer the corner of an island than the tool's radius and the allowance.
#[test]
fn an_adaptive_step_does_not_cut_across_the_corner_of_an_island() {
    let wide = 1.6;
    let o =
        helix_pocket(false, 0.01, &[rect([20.0, 20.0], 8.025, 6.0, 0.0), rect([20.0, 20.0], 8.025 - 2.0 * wide, 6.0 - 2.0 * wide, 0.0)]);
    let moves = safe(&o);
    let worst = moves.windows(2).map(|w| wall_shortfall(w[0].p, &w[1], &o.paths, o.tool.dia / 2.0 + o.allowance)).fold(0.0, f64::max);
    assert!(worst <= toolpath_tolerance(&o), "a cut {worst} nearer the island than the tool's radius and the allowance");
}

/// The strokes through places the passes of a pocket missed keep the tool's radius from the
/// walls like every other cut.
#[test]
#[ignore = "shows a bug: with a large tool a stroke through places the passes missed comes nearer a round island than the tolerance"]
fn strokes_through_missed_places_keep_off_a_round_island() {
    let mut o = helix_pocket(true, 0.0, &round_an_island(circle([0.0, 0.0], 2.5)));
    o.tool = tool_near(ToolKind::EndMill, 12.0, true);
    let d = o.tool.dia;
    o.paths =
        round_an_island(circle([0.0, 0.0], 2.5)).iter().map(|s| Path::closed(s.iter().map(|p| [p[0] * d, p[1] * d]).collect())).collect();
    (o.stepover, o.ramp, o.cut_depth, o.tool.pass_depth) = (0.1 * d, false, d / 2.0, d / 2.0);
    let (moves, _) = made_and_checked(&o, M, &J, None);
    let worst = moves.windows(2).map(|w| wall_shortfall(w[0].p, &w[1], &o.paths, d / 2.0)).fold(0.0, f64::max);
    assert!(worst <= toolpath_tolerance(&o), "a cut {worst} nearer the island than the tool's radius");
}

/// Round islands with sharp corners, square ones, blunt ones and none, and in a pocket whose own
/// outline has corners pointing inwards, with small and large tools in inches and in millimetres,
/// narrow and wide stepovers, with and without an allowance: no cut of an adaptive pocket comes
/// nearer a wall than the tool's radius and the allowance, and nothing in reach is left.
#[test]
fn an_adaptive_pocket_keeps_off_every_corner_of_its_walls_and_islands() {
    let here = [0.0, 0.0];
    let shapes: [(&str, Vec<Vec<P>>); 6] = [
        ("a sharp island", round_an_island(vec![[-3.0, -0.4], [3.0, 0.0], [-3.0, 0.4]]).to_vec()),
        ("a triangle", round_an_island(crate::geom::polygon(here, 2.5, 3)).to_vec()),
        ("a square", round_an_island(rect(here, 4.0, 3.0, 0.0)).to_vec()),
        ("a blunt island", round_an_island(crate::geom::polygon(here, 2.5, 8)).to_vec()),
        ("a round island", round_an_island(circle(here, 2.5)).to_vec()),
        ("a star with no island", vec![crate::geom::star([20.0, 20.0], 7.0, 3.0, 5)]),
    ];
    for (metric, sizes) in [(false, [0.125, 0.25, 0.5]), (true, [3.0, 6.0, 12.0])] {
        for (k, size) in sizes.into_iter().enumerate() {
            for (n, (name, shape)) in shapes.iter().enumerate() {
                // Each tool with each shape, the stepover, the allowance and the ramp taking turns.
                let turn = k + n;
                let mut o = helix_pocket(metric, [0.0, 0.02][turn % 2], shape);
                o.tool = tool_near(ToolKind::EndMill, size, metric);
                let d = o.tool.dia;
                o.paths = shape.iter().map(|s| Path::closed(s.iter().map(|p| [p[0] * d, p[1] * d]).collect())).collect();
                (o.stepover, o.ramp, o.cut_depth, o.tool.pass_depth) = ([0.1, 0.4, 0.7][turn % 3] * d, turn % 4 < 2, d / 2.0, d / 2.0);
                o.allowance = [0.0, 0.02][turn % 2] * d;
                let found = adaptive_faults(&o);
                assert!(found.is_empty(), "{name}, a tool of {d} (metric {metric}), stepover {}: {}", o.stepover, found[0]);
                let left = left_in(&o, &generate(&o, M, &J, None).unwrap());
                assert!(left.is_empty(), "{name}, a tool of {d} (metric {metric}): {} places left, the first {:?}", left.len(), left[0]);
            }
        }
    }
}

/// A large pocket for a small tool is seen on a grid of distances coarser than the tool's steps:
/// round the corner of an island the grid alone finds more room than there is, and the island's
/// own outline has the last word. (Here a small pocket on a grid made coarse on purpose.)
#[test]
fn an_adaptive_pocket_on_a_coarse_grid_keeps_off_the_corner_of_an_island() {
    let shapes = [Path::closed(rect([5.0, 5.0], 4.0, 3.0, 0.0)), Path::closed(vec![[4.0, 4.8], [6.2, 5.0], [4.0, 5.2]])];
    let field = Field::build(&shapes, 0.25, 110).unwrap();
    assert!(field.cell > 0.125 / 4.0, "a grid coarser than a step: {}", field.cell);
    let slack = 0.0002;
    let paths = adaptive_paths(&field, (&shapes, slack), 0.125, 0.125, 0.1, true, None);
    assert!(paths.iter().map(|(pts, _)| pts.len()).sum::<usize>() > 2000, "the pocket is cleared");
    let cut = |p: P| Move { p: [p[0], p[1], -1.0], rapid: false, join: false };
    let mut last: Option<P> = None;
    for (pts, stay_down) in &paths {
        let way: Vec<P> = last.filter(|_| *stay_down).into_iter().chain(pts.iter().copied()).collect();
        for w in way.windows(2) {
            let short = wall_shortfall(cut(w[0]).p, &cut(w[1]), &shapes, 0.125);
            assert!(short <= slack + 1e-9, "the step from {:?} to {:?} is {short} nearer a wall than the tool's radius", w[0], w[1]);
        }
        last = pts.last().copied();
    }
}

// ----- What is refused, and the smaller toolpaths' other ways -----

#[test]
fn settings_nothing_could_be_cut_with_are_refused() {
    let good = || op(OpKind::Profile, vec![Path::closed(rect([5.0, 5.0], 2.0, 2.0, 0.0))]);
    let refused = |change: &dyn Fn(&mut Op)| {
        let mut o = good();
        change(&mut o);
        generate(&o, M, &J, None).unwrap_err()
    };
    assert!(generate(&good(), M, &J, None).is_ok());
    assert!(refused(&|o| o.paths[0].pts[1][0] = f64::NAN).contains("impossible numbers"));
    assert!(refused(&|o| o.paths[0].pts[1][1] = 1e300).contains("impossible numbers"));
    assert!(refused(&|o| o.cut_depth = 1e12).contains("impossible numbers"));
    assert!(refused(&|o| o.tool.dia = 0.0).contains("diameter"));
    assert!(refused(&|o| o.tool.dia = -0.25).contains("diameter"));
    assert!(refused(&|o| o.tool.feed = 0.0).contains("feed and plunge"));
    assert!(refused(&|o| o.tool.plunge = -1.0).contains("feed and plunge"));
    assert!(refused(&|o| o.tool.rpm = -1.0).contains("spindle"));
    assert!(refused(&|o| (o.tabs, o.tab_length) = (true, 0.0)).contains("tabs"));
    assert!(refused(&|o| (o.kind, o.stepover) = (OpKind::Pocket, 0.3)).contains("stepover"));
    assert!(refused(&|o| (o.kind, o.start_depth) = (OpKind::Drill, 0.5)).contains("deeper"));
    assert!(refused(&|o| (o.kind, o.thread_pitch) = (OpKind::Thread, 0.0)).contains("pitch"));
    assert!(refused(&|o| (o.kind, o.thread_pitch, o.start_depth) = (OpKind::Thread, 0.05, 0.5)).contains("deeper"));
    // An end mill "V-carving" to no depth cuts nothing.
    assert!(refused(&|o| (o.kind, o.cut_depth, o.flat_depth) = (OpKind::VCarve, 0.0, 0.0)).contains("No path fits"));
}

/// Heights that would send fast moves through the material make no toolpath at all, whoever
/// asks: a clearance height not above the top of the material (heights count from the top,
/// wherever the file's Z zero is), a home position below the clearance height, or a number that
/// is none (a damaged or hand-edited file).
#[test]
fn heights_that_would_drag_through_the_material_are_refused() {
    let good = op(OpKind::Profile, vec![Path::closed(rect([5.0, 5.0], 2.0, 2.0, 0.0))]);
    assert!(generate(&good, M, &J, None).is_ok());
    assert!(M.height_faults().is_empty());
    // Home level with the clearance height is fine.
    let level = M.with_home([0.0, 0.0, M.safe_z()]);
    assert!(generate(&good, level, &J, None).is_ok());
    let refused = |m: Machine| generate(&good, m, &J, None).unwrap_err();
    assert!(refused(M.with_safe_z(0.0)).contains("clearance height is at or below"));
    assert!(refused(M.with_safe_z(-0.1)).contains("clearance height is at or below"));
    assert!(refused(M.with_home([0.0, 0.0, 0.1])).contains("home position is lower"));
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(refused(M.with_safe_z(bad)).contains("impossible number"));
        for axis in 0..3 {
            let mut home = M.home();
            home[axis] = bad;
            assert!(refused(M.with_home(home)).contains("impossible number"));
        }
        assert!(refused(M.with_plunge_gap(bad)).contains("impossible number"));
        assert!(refused(M.with_gap_below(Some(bad))).contains("impossible number"));
    }
    // Both are told when both are wrong.
    let both = M.with_safe_z(0.0).with_home([0.0, 0.0, -1.0]);
    assert_eq!(both.height_faults(), vec![HeightFault::ClearanceInMaterial, HeightFault::HomeBelowClearance]);
}

/// A stepover, pass depth, pitch or diameter of nothing or next to nothing, or a number that is
/// not one, is refused at once: counting rows, rings, passes or turns by it would never end. A
/// file changed by hand can hold any of them.
#[test]
fn numbers_the_work_would_never_end_with_are_refused_at_once() {
    // Worked out aside, so a calculation that doesn't end fails this test instead of stopping it.
    let answer = |o: Op| -> Result<usize, String> {
        let (tell, told) = std::sync::mpsc::channel();
        std::thread::spawn(move || tell.send(generate(&o, M, &J, None).map(|moves| moves.len())));
        told.recv_timeout(std::time::Duration::from_secs(20)).unwrap_or_else(|_| Err("still working after 20 seconds".into()))
    };
    let with = |kind: OpKind, side: f64, change: &dyn Fn(&mut Op)| {
        let mut o = op(kind, vec![Path::closed(rect([5.0, 5.0], side, side, 0.0))]);
        change(&mut o);
        answer(o)
    };
    let refused = |what: &str, kind: OpKind, change: &dyn Fn(&mut Op)| {
        let said = with(kind, 2.0, change).expect_err(what);
        assert!(said.contains("impossible numbers"), "{what}: {said}");
    };
    let none = [-0.4, 0.0, 1e-9, 0.004, f64::NAN, f64::INFINITY];
    for v in none {
        // The tool's stepover, in every way of clearing a pocket, and where rows or rings fill a shape.
        refused(&format!("pocket in rings, tool stepover {v}"), OpKind::Pocket, &|o| o.tool.stepover = v);
        refused(&format!("pocket in rows, tool stepover {v}"), OpKind::Pocket, &|o| (o.raster, o.tool.stepover) = (true, v));
        refused(&format!("adaptive pocket, tool stepover {v}"), OpKind::Pocket, &|o| (o.adaptive, o.tool.stepover) = (true, v));
        refused(&format!("engraving filled, tool stepover {v}"), OpKind::Engrave, &|o| {
            (o.fill, o.stepover, o.tool.stepover) = (true, 0.0, v)
        });
        refused(&format!("texture, tool stepover {v}"), OpKind::Texture, &|o| (o.stepover, o.tool.stepover) = (0.0, v));
        refused(&format!("moulding, tool stepover {v}"), OpKind::Moulding, &|o| (o.stepover, o.tool.stepover) = (0.0, v));
    }
    for v in [1e-9, 1e-5, f64::NAN, f64::INFINITY] {
        // The toolpath's own stepover, the pass depth and the pitch: a thousandth of the tool's diameter at least.
        refused(&format!("pocket, own stepover {v}"), OpKind::Pocket, &|o| o.stepover = v);
        refused(&format!("engraving filled, own stepover {v}"), OpKind::Engrave, &|o| (o.fill, o.stepover) = (true, v));
        refused(&format!("outline, pass depth {v}"), OpKind::Profile, &|o| o.tool.pass_depth = v);
        refused(&format!("pocket, pass depth {v}"), OpKind::Pocket, &|o| o.tool.pass_depth = v);
        refused(&format!("pecks, pass depth {v}"), OpKind::Drill, &|o| (o.peck, o.tool.pass_depth) = (true, v));
        refused(&format!("thread, pitch {v}"), OpKind::Thread, &|o| o.thread_pitch = v);
    }
    // More passes or turns than anything is cut in.
    refused("an outline a million deep", OpKind::Profile, &|o| o.cut_depth = 1e6);
    refused("a flat a million deep", OpKind::VCarve, &|o| o.flat_depth = 1e6);
    refused("a thread a million deep", OpKind::Thread, &|o| (o.thread_pitch, o.cut_depth) = (0.05, 1e6));
    // The tool itself, and its rates.
    for v in [f64::NAN, f64::INFINITY] {
        refused(&format!("diameter {v}"), OpKind::Profile, &|o| o.tool.dia = v);
        refused(&format!("feed {v}"), OpKind::Profile, &|o| o.tool.feed = v);
        refused(&format!("plunge rate {v}"), OpKind::Profile, &|o| o.tool.plunge = v);
        refused(&format!("spindle speed {v}"), OpKind::Profile, &|o| o.tool.rpm = v);
        refused(&format!("angle {v}"), OpKind::VCarve, &|o| o.tool.angle = v);
    }
    refused("a tool a hundredth of a thousandth of a millimetre across", OpKind::Pocket, &|o| o.tool.dia = 1e-5 / 25.4);
    refused("a point of 1000 degrees", OpKind::VCarve, &|o| o.tool.angle = 1000.0);
    // What is still cut: the finest stepover the tool list gives, a toolpath's own finer one, a
    // tool with no pass depth (one pass), and a tool with no stepover where nothing counts by it.
    let made = |what: &str, kind: OpKind, change: &dyn Fn(&mut Op)| {
        let moves = with(kind, 0.5, change).unwrap_or_else(|why| panic!("{what}: {why}"));
        assert!(moves > 4, "{what}: {moves} moves");
    };
    made("pocket, tool stepover of half a hundredth", OpKind::Pocket, &|o| o.tool.stepover = 0.005);
    made("pocket, own stepover finer than a tool can have", OpKind::Pocket, &|o| o.stepover = 0.001);
    made("outline, no pass depth", OpKind::Profile, &|o| o.tool.pass_depth = 0.0);
    for v in none.into_iter().filter(|v| v.is_finite()) {
        made(&format!("outline, tool stepover {v}"), OpKind::Profile, &|o| o.tool.stepover = v);
        made(&format!("hole, tool stepover {v}"), OpKind::Drill, &|o| o.tool.stepover = v);
        made(&format!("pocket with its own stepover, tool stepover {v}"), OpKind::Pocket, &|o| (o.stepover, o.tool.stepover) = (0.1, v));
    }
}

/// A flute round a closed shape goes once round it and back to where it began, easing in from
/// the surface and out to it.
#[test]
fn a_flute_round_a_closed_shape_comes_back_to_its_start() {
    let mut o = flute_op(FluteEnds::Both);
    o.paths = vec![Path::closed(circle([5.0, 5.0], 2.0)), Path::open(vec![[1.0, 1.0], [1.0, 1.0]])];
    let moves = safe(&o);
    let passes = runs(&moves);
    assert_eq!(passes.len(), 1, "the line with no length is left out");
    let c = &passes[0];
    let (first, last) = (c[0], c[c.len() - 1]);
    assert!((first[0] - last[0]).hypot(first[1] - last[1]) < 1e-9, "{first:?} {last:?}");
    assert!(first[2].abs() < 1e-9 && last[2].abs() < 1e-9, "at the surface at both ends");
    assert!((c.iter().map(|p| p[2]).fold(0.0, f64::min) + 0.2).abs() < 1e-9);
    assert!(c.iter().all(|p| ((p[0] - 5.0).hypot(p[1] - 5.0) - 2.0).abs() < 0.01), "on the circle");
    // Half way round it is at full depth.
    let opposite =
        c.iter().max_by(|a, b| (a[0] - first[0]).hypot(a[1] - first[1]).total_cmp(&(b[0] - first[0]).hypot(b[1] - first[1]))).unwrap();
    assert!((opposite[2] + 0.2).abs() < 1e-9, "{opposite:?}");
}

/// A thread's depth across can be given rather than worked out from the pitch: in a hole the
/// first pass then starts that far inside the outside diameter.
#[test]
fn a_thread_can_be_given_its_depth_across() {
    let mut o = blank_op(OpKind::Thread, "t".into(), tool("End Mill (0.125 inch)"), 0.25, vec![Path::closed(circle([5.0, 5.0], 0.25))]);
    o.tool.dia = 0.2;
    (o.thread_pitch, o.thread_passes, o.thread_inside) = (1.0 / 16.0, 2, true);
    assert!((thread_depth(&o) - 0.6134 / 16.0).abs() < 1e-12);
    o.thread_depth = 0.02;
    assert_eq!(thread_depth(&o), 0.02);
    let moves = safe(&o);
    let passes = runs(&moves);
    assert_eq!(passes.len(), 2);
    let widest = |run: &Vec<[f64; 3]>| run.iter().map(|p| (p[0] - 5.0).hypot(p[1] - 5.0)).fold(0.0, f64::max);
    // The outside diameter less the tool's radius, the first pass half the depth short of it.
    assert!((widest(&passes[0]) - (0.25 - 0.1 - 0.01)).abs() < 1e-9, "{}", widest(&passes[0]));
    assert!((widest(&passes[1]) - (0.25 - 0.1)).abs() < 1e-9, "{}", widest(&passes[1]));
}

/// Engraving filled without hatching: rings a stepover apart inside the shape, then its outline.
#[test]
fn an_engraving_can_be_filled_with_rings() {
    let mut o =
        blank_op(OpKind::Engrave, "t".into(), tool("End Mill (0.125 inch)"), 0.01, vec![Path::closed(rect([5.0, 5.0], 2.0, 1.0, 0.0))]);
    (o.fill, o.hatch, o.stepover) = (true, false, 0.1);
    let moves = safe(&o);
    let passes = runs(&moves);
    // Half the short side is 0.5: rings at 0.1, 0.2, 0.3, 0.4 inside, and the outline.
    assert_eq!(passes.len(), 5, "{}", passes.len());
    for (k, run) in passes[..4].iter().enumerate() {
        let inset = 0.1 * (k + 1) as f64;
        for p in run {
            let inside = (1.0 - (p[0] - 5.0).abs()).min(0.5 - (p[1] - 5.0).abs());
            assert!((inside - inset).abs() < 0.01 && (p[2] + 0.01).abs() < 1e-9, "ring {k}: {p:?} is {inside} inside");
        }
    }
    let outline = &passes[4];
    assert!(outline.iter().all(|p| ((1.0 - (p[0] - 5.0).abs()).min(0.5 - (p[1] - 5.0).abs())).abs() < 1e-9), "the outline last");
}

/// Holes with no order ticked are drilled in the order the toolpath names: left to right here.
#[test]
fn holes_are_drilled_left_to_right_when_that_is_the_order() {
    let centres = [[8.0, 2.0], [2.0, 8.0], [5.0, 1.0], [3.0, 3.0], [9.0, 9.0]];
    let mut o = op(OpKind::Drill, centres.iter().map(|c| Path::closed(circle(*c, 0.2))).collect());
    (o.order_choices, o.order) = (None, Order::LeftToRight);
    let xs: Vec<f64> = cuts(&safe(&o)).iter().map(|p| p[0]).collect();
    assert_eq!(xs.len(), 5);
    assert!(xs.windows(2).all(|w| w[0] < w[1]), "{xs:?}");
    // As drawn keeps the order they were picked in.
    o.order = Order::AsDrawn;
    let drawn: Vec<f64> = cuts(&safe(&o)).iter().map(|p| p[0]).collect();
    assert!(drawn.iter().zip(centres).all(|(x, c)| (x - c[0]).abs() < 1e-9), "{drawn:?}");
}

/// Separate pockets with no order ticked: the nearest to the tool first, or as drawn.
#[test]
fn separate_pockets_are_cleared_nearest_first_or_as_drawn() {
    let centres = [[8.0, 8.0], [2.0, 2.0], [5.0, 5.0]];
    let mut o = op(OpKind::Pocket, centres.iter().map(|c| Path::closed(rect(*c, 1.0, 1.0, 0.0))).collect());
    (o.tool.pass_depth, o.order_choices) = (10.0, None);
    let visits = |o: &Op| -> Vec<usize> {
        let mut seen = Vec::new();
        for p in cuts(&safe(o)) {
            let k = centres.iter().position(|c| (p[0] - c[0]).abs() < 0.5 && (p[1] - c[1]).abs() < 0.5).expect("inside one of the pockets");
            if seen.last() != Some(&k) {
                seen.push(k);
            }
        }
        seen
    };
    // From home at the corner: the pockets in order of how far they are.
    assert_eq!(visits(&o), vec![1, 2, 0]);
    o.order = Order::AsDrawn;
    assert_eq!(visits(&o), vec![0, 1, 2]);
    // As drawn wins over the orders ticked in the form, unless picking order is one of them.
    o.order_choices = Some(OrderChoices { selection: false, left_to_right: true, bottom_to_top: false, grid: false, shortest: false });
    assert_eq!(visits(&o), vec![0, 1, 2]);
}

/// 3D roughing with its outline first: the first cut goes once round the boundary, on the
/// model's surface there, before any row.
#[test]
fn three_d_roughing_can_go_round_its_boundary_first() {
    let model = dome();
    let mut o = op(OpKind::Rough3D, vec![Path::closed(circle([5.0, 5.0], 2.0))]);
    (o.z_level, o.boundary, o.allowance, o.profile_pass) = (false, Boundary::Model, 0.0, ProfilePass::First);
    let (moves, found) = made_and_checked(&o, M, &J, Some(&model));
    assert!(found.is_empty(), "{found:?}");
    let passes = runs(&moves);
    let from_middle = |p: &[f64; 3]| (p[0] - 5.0).hypot(p[1] - 5.0);
    assert!(passes[0].iter().all(|p| (from_middle(p) - 2.0).abs() < 0.05), "the first cut is the ring round the boundary");
    assert!(passes[1..].iter().flatten().any(|p| from_middle(p) < 0.5), "the rows come after it");
    o.profile_pass = ProfilePass::None;
    let without = runs(&generate(&o, M, &J, Some(&model)).unwrap());
    assert_eq!(without.len() + 1, passes.len(), "the ring is one more cut");
}

/// A photo carved from the 3D model seen from above: grooves no deeper than asked, inside the
/// chosen shape, each reached from above; and what it can't be carved with is said.
#[test]
fn a_photo_carving_keeps_to_its_depth_and_its_shape() {
    let model = dome();
    let mut vee = tool("End Mill (0.25 inch)");
    (vee.kind, vee.angle, vee.pass_depth) = (ToolKind::VBit, 90.0, 10.0);
    let mut o = blank_op(OpKind::Photo, "t".into(), vee, 0.05, vec![Path::closed(circle([5.0, 5.0], 2.5))]);
    o.photo = Some(crate::cam::photo::PhotoSource { from_model: true, ..crate::cam::photo::PhotoSource::default() });
    o.stepover = 0.1;
    let moves = generate(&o, M, &J, Some(&model)).unwrap();
    let limits = Limits { m: M, tool: &o.tool, deepest: 0.05, on_model: false };
    assert_eq!(faults(&moves, &limits), Vec::<String>::new());
    let cut = cuts(&moves);
    assert!(cut.len() > 100, "{}", cut.len());
    assert!(cut.iter().all(|p| (p[0] - 5.0).hypot(p[1] - 5.0) <= 2.5 + 0.05), "inside the circle");
    assert!(deepest_move(&moves) > 0.02, "the dark places are carved: {}", deepest_move(&moves));
    // Pencil strokes from the same model hold to the same limits.
    o.photo.as_mut().unwrap().sketch = true;
    let sketch = generate(&o, M, &J, Some(&model)).unwrap();
    assert_eq!(faults(&sketch, &limits), Vec::<String>::new());
    assert!(cuts(&sketch).iter().all(|p| (p[0] - 5.0).hypot(p[1] - 5.0) <= 2.5 + 0.05));
    o.photo.as_mut().unwrap().sketch = false;
    // What it needs.
    assert!(generate(&o, M, &J, None).unwrap_err().contains("3D shape"));
    let mut flat = o.clone();
    flat.tool.kind = ToolKind::EndMill;
    assert!(generate(&flat, M, &J, Some(&model)).unwrap_err().contains("V-bit"));
    let mut shallow = o.clone();
    shallow.start_depth = 0.05;
    assert!(generate(&shallow, M, &J, Some(&model)).unwrap_err().contains("deeper"));
    let mut none = o.clone();
    none.photo = None;
    assert!(generate(&none, M, &J, Some(&model)).unwrap_err().contains("picture"));
}

// ----- The invented jobs of tests/reference.rs, checked for what every toolpath must hold to -----

#[test]
fn every_invented_job_is_safe_to_run() {
    let mut wrong = Vec::new();
    for job in invented_jobs() {
        for o in &job.ops {
            let model = job.model.as_ref().filter(|_| o.kind.uses_model() || o.project);
            let (moves, found) = made_and_checked(o, job.machine, &job.size, model);
            assert!(moves.iter().any(|m| !m.rapid), "{}, {}: cuts nothing", job.name, o.name);
            if let Some(first) = found.first() {
                wrong.push(format!("{}, {}: {} faults, the first: {first}", job.name, o.name, found.len()));
            }
        }
    }
    assert!(wrong.is_empty(), "{} toolpaths are not safe:\n{}", wrong.len(), wrong.join("\n"));
}

/// A V-carve with no flat depth goes as deep as the width of its shapes asks of the bit's
/// angle, and no deeper than the material is thick. Here a star and a 60 degree bit 12 mm wide
/// in 12 mm material: the carving goes down 11.99 mm, past the 10.39 mm of the bit's own cone,
/// which is told of and no limit; in material 8 mm thick it stops at the bottom. (The 6 mm these
/// invented toolpaths carry as a cut depth is no limit: the V-carve form has no such field, so
/// nobody asked for it.)
#[test]
fn a_v_carve_with_no_flat_depth_keeps_to_its_material() {
    let job = invented_jobs().into_iter().find(|j| j.name == "carving").unwrap();
    let o = &job.ops[0];
    assert!(o.kind == OpKind::VCarve && o.flat_depth == 0.0);
    let moves = generate(o, job.machine, &job.size, None).unwrap();
    let deepest = deepest_move(&moves);
    let cone = o.tool.dia / 2.0 / (o.tool.angle.to_radians() / 2.0).tan();
    assert!(deepest <= job.size.thickness() + 1e-6, "{deepest} deep in material {} thick", job.size.thickness());
    // To the grid's fineness: the widest place lies between the points the tool walks through.
    let told = deepest_cut_in(o, job.size.thickness());
    assert!(told >= deepest && told - deepest < 0.05 && told <= job.size.thickness(), "the depth the program tells of is {told}");
    assert_eq!(carve_held(o, &moves, job.size.thickness()), None);
    assert!(carve_below_point(o, &moves).is_some_and(|(d, c)| d == deepest && (c - cone).abs() < 1e-9), "past the cone, {cone} high");
    let thin = job.size.with_thickness(8.0);
    let moves = generate(o, job.machine, &thin, None).unwrap();
    assert!((deepest_move(&moves) - 8.0).abs() < 1e-6, "{} deep in material 8 thick", deepest_move(&moves));
    assert!((deepest_cut_in(o, 8.0) - 8.0).abs() < 1e-9);
    assert_eq!((carve_held(o, &moves, 8.0), carve_below_point(o, &moves)), (Some(8.0), None));
}

/// Toolpaths merged into one, cut by cut in any order, hold to the same rules as each alone.
#[test]
fn merged_toolpaths_are_safe_to_run() {
    let ways = [
        (OrderChoices::default(), true),
        (OrderChoices { selection: true, left_to_right: false, bottom_to_top: false, grid: false, shortest: false }, false),
        (OrderChoices { selection: false, left_to_right: true, bottom_to_top: false, grid: false, shortest: true }, false),
    ];
    let mut wrong = Vec::new();
    for job in invented_jobs().into_iter().filter(|j| j.model.is_none()) {
        let made: Vec<Vec<Move>> = job.ops.iter().map(|o| generate(o, job.machine, &job.size, None).unwrap()).collect();
        let lists: Vec<&[Move]> = made.iter().map(|m| m.as_slice()).collect();
        let deepest = job.ops.iter().map(|o| deepest_allowed(o, &job.size)).fold(0.0, f64::max);
        let cutting = |moves: &[Move]| moves.iter().filter(|m| !m.rapid).count();
        for (choices, by_part) in ways {
            let merged = merged_moves(&lists, choices, by_part, job.machine, job.ops[0].tool.metric);
            // A cut that starts where the one before it ended, lower down, is joined to it by one more.
            assert!(cutting(&merged) >= made.iter().map(|m| cutting(m)).sum::<usize>(), "{}: every cutting move is kept", job.name);
            let limits = Limits { m: job.machine, tool: &job.ops[0].tool, deepest, on_model: false };
            let found = faults(&merged, &limits);
            if let Some(first) = found.first() {
                wrong.push(format!("{}, merged {choices:?} by part {by_part}: {} faults, the first: {first}", job.name, found.len()));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Merged into one, a peck drill still lifts fast between its pecks, whether it lifts by a gap,
/// back to the start depth, or out of the hole: no move goes up at the cutting rate, and the
/// cutting moves are the ones the toolpath had on its own.
#[test]
fn merged_peck_drilling_still_lifts_fast() {
    let holes = || vec![Path::closed(circle([2.0, 3.0], 0.2)), Path::closed(circle([7.0, 8.0], 0.2))];
    let ways = [
        (OrderChoices::default(), true),
        (OrderChoices::default(), false),
        (OrderChoices { selection: true, left_to_right: false, bottom_to_top: false, grid: false, shortest: false }, false),
        (OrderChoices { selection: false, left_to_right: true, bottom_to_top: false, grid: false, shortest: false }, true),
        (OrderChoices { selection: false, left_to_right: false, bottom_to_top: true, grid: false, shortest: false }, false),
        (OrderChoices { selection: false, left_to_right: false, bottom_to_top: false, grid: true, shortest: false }, false),
        (OrderChoices { selection: false, left_to_right: false, bottom_to_top: false, grid: false, shortest: true }, false),
    ];
    for (gap, to_start) in [(0.05, false), (0.05, true), (0.0, false)] {
        let mut o = op(OpKind::Drill, holes());
        (o.peck, o.retract_gap, o.retract_to_start, o.tool.pass_depth) = (true, gap, to_start, 0.125);
        let alone = safe(&o);
        let ring = safe(&op(OpKind::Profile, vec![Path::closed(rect([5.0, 5.0], 2.0, 2.0, 0.0))]));
        for (choices, by_part) in ways {
            let said = format!("gap {gap}, to the start {to_start}, {choices:?}, by part {by_part}");
            for lists in [vec![alone.as_slice()], vec![ring.as_slice(), alone.as_slice()]] {
                let merged = merged_moves(&lists, choices, by_part, M, false);
                let slow_lift = merged.windows(2).find(|w| !w[1].rapid && w[1].p[2] > w[0].p[2] + 1e-9 && w[0].p[..2] == w[1].p[..2]);
                assert!(slow_lift.is_none(), "{said}: lifts at the cutting rate, {slow_lift:?}");
                let (before, after) =
                    (lists.iter().fold([0; 5], |sum, l| std::array::from_fn(|k| sum[k] + kinds_of(l)[k])), kinds_of(&merged));
                for kind in [MoveKind::Cut, MoveKind::Plunge, MoveKind::Join] {
                    assert_eq!(after[kind as usize], before[kind as usize], "{said}: how many moves are a {kind:?}");
                }
                let limits = Limits { m: M, tool: &o.tool, deepest: 0.5, on_model: false };
                let found = faults(&merged, &limits);
                assert_eq!(found, Vec::<String>::new(), "{said}");
                // Each hole is still drilled from the top down, a peck at a time.
                for centre in [[2.0, 3.0], [7.0, 8.0]] {
                    let depths: Vec<f64> = cuts(&merged).iter().filter(|p| p[..2] == centre).map(|p| p[2]).collect();
                    assert_eq!(depths, [-0.125, -0.25, -0.375, -0.5], "{said}: the pecks at {centre:?}");
                }
            }
        }
    }
}

/// A ball nose stopped at a flat depth above its own radius touches the outline where the ball
/// is that wide: 0.6 in for a 2 mm ball 0.2 deep, and cuts no deeper anywhere.
#[test]
fn a_ball_nose_stopped_short_of_its_radius_keeps_to_the_flat_depth() {
    let mut o = op(OpKind::VCarve, vec![Path::closed(rect([15.0, 15.0], 6.0, 6.0, 0.0))]);
    (o.tool.kind, o.tool.dia, o.tool.angle, o.tool.stepover, o.tool.pass_depth) = (ToolKind::BallNose, 2.0, 0.0, 0.1, 1.5);
    o.flat_depth = 0.2;
    let moves = safe(&o);
    assert!((deepest_move(&moves) - 0.2).abs() < 1e-6, "{}", deepest_move(&moves));
    let at_depth: Vec<[f64; 3]> = cuts(&moves).into_iter().filter(|p| (p[2] + 0.2).abs() < 1e-6).collect();
    let inset = |p: &[f64; 3]| 3.0 - (p[0] - 15.0).abs().max((p[1] - 15.0).abs());
    let nearest = at_depth.iter().map(inset).fold(f64::MAX, f64::min);
    // sqrt(2 * 1.0 * 0.2 - 0.2 * 0.2) = 0.6
    assert!((nearest - 0.6).abs() < 0.03, "the ring nearest the outline is {nearest} in");
    assert!(at_depth.iter().any(|p| inset(p) > 2.5), "the flat is cleared to its middle");
}

/// Tabs not moved off the corners are spaced evenly round the loop from its start.
#[test]
fn tabs_left_where_they_fall_are_evenly_spaced() {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([5.0, 5.0], 4.0, 4.0, 0.0))]);
    (o.tool.pass_depth, o.tabs, o.tab_count, o.tab_length, o.tab_thickness, o.tabs_off_corners) = (10.0, true, 4, 0.3, 0.125, false);
    let even = cuts(&safe(&o));
    let on_tab = |c: &[[f64; 3]]| c.iter().filter(|p| (p[2] + 0.375).abs() < 1e-9).map(|p| [p[0], p[1]]).collect::<Vec<P>>();
    // Each tab top is a stretch at the tab's height: its two ends.
    let tops = on_tab(&even);
    assert_eq!(tops.len(), 8, "four tabs: {tops:?}");
    let middles: Vec<P> = tops.chunks(2).map(|t| [(t[0][0] + t[1][0]) / 2.0, (t[0][1] + t[1][1]) / 2.0]).collect();
    // A quarter of the way round a square loop is a quarter turn about its middle: each tab's
    // middle, turned a quarter turn, falls on another's.
    for m in &middles {
        let turned = [5.0 - (m[1] - 5.0), 5.0 + (m[0] - 5.0)];
        assert!(middles.iter().any(|q| (q[0] - turned[0]).hypot(q[1] - turned[1]) < 0.02), "{middles:?}");
    }
    let lowest = even.iter().map(|p| p[2]).fold(0.0, f64::min);
    assert!((lowest + 0.5).abs() < 1e-9, "full depth between the tabs");
}

/// A stray open line among a raster pocket's shapes: the rows still stop the tool's radius
/// short of the walls, and reach both sides of the pocket.
#[test]
fn a_raster_pocket_with_an_open_line_among_its_shapes_keeps_off_the_walls() {
    let shapes = vec![Path::closed(rect([5.0, 5.0], 4.0, 2.0, 0.0)), Path::open(vec![[1.0, 9.0], [2.0, 9.5]])];
    let mut o = op(OpKind::Pocket, shapes);
    (o.raster, o.tool.pass_depth) = (true, 10.0);
    let cut = cuts(&safe(&o));
    let inside: Vec<&[f64; 3]> = cut.iter().filter(|p| p[2] < 0.0).collect();
    assert!(inside.iter().all(|p| (p[0] - 5.0).abs() <= 1.875 + 0.01 && (p[1] - 5.0).abs() <= 0.875 + 0.01), "within the walls");
    assert!(inside.iter().any(|p| p[0] < 3.2) && inside.iter().any(|p| p[0] > 6.8), "from side to side");
    assert!(inside.iter().any(|p| p[1] < 4.2) && inside.iter().any(|p| p[1] > 5.8), "from bottom to top");
}

/// A project whose heights would drag the tool through the material still opens, so that the
/// person can see and mend them: reading takes any numbers, `height_faults` tells what is wrong,
/// and no toolpath is made meanwhile. Written back, it is the same text to the letter.
#[test]
fn a_machine_with_unsafe_heights_is_still_read_and_tells_its_faults() {
    let saved = r#"{"safe_z":0.0,"home":[0.0,0.0,-1.0],"plunge_gap":2.0,"gap_above":0.0,"gap_below":null}"#;
    let m: Machine = serde_json::from_str(saved).unwrap();
    assert_eq!(m.height_faults(), vec![HeightFault::ClearanceInMaterial, HeightFault::HomeBelowClearance]);
    let good = op(OpKind::Profile, vec![Path::closed(rect([5.0, 5.0], 2.0, 2.0, 0.0))]);
    assert!(generate(&good, m, &J, None).unwrap_err().contains("clearance height is at or below"));
    assert_eq!(serde_json::to_string(&m).unwrap(), saved);
    // Mended through the only way there is to change one, it cuts.
    let mended = m.with_safe_z(5.0).with_home([0.0, 0.0, 20.0]);
    assert!(mended.height_faults().is_empty() && generate(&good, mended, &J, None).is_ok());
    assert_eq!(
        serde_json::to_string(&mended).unwrap(),
        r#"{"safe_z":5.0,"home":[0.0,0.0,20.0],"plunge_gap":2.0,"gap_above":0.0,"gap_below":null}"#
    );
}

/// A machine saved before the plunge height and the model's gaps were kept gets the usual ones,
/// the same as `Machine::new` gives apart from the plunge height it is told.
#[test]
fn a_machine_saved_without_its_later_heights_gets_the_usual_ones() {
    let old: Machine = serde_json::from_str(r#"{"safe_z":5.0,"home":[1.0,2.0,20.0]}"#).unwrap();
    assert_eq!((old.safe_z(), old.home(), old.plunge_gap(), old.gap_above(), old.gap_below()), (5.0, [1.0, 2.0, 20.0], 0.2, 0.0, None));
    let made = Machine::new(5.0, [1.0, 2.0, 20.0], 0.2);
    assert_eq!(serde_json::to_string(&old).unwrap(), serde_json::to_string(&made).unwrap());
    // A copy with one height changed keeps the others.
    let other = made.with_gap_below(Some(0.1)).with_plunge_gap(1.0);
    assert_eq!(
        (other.safe_z(), other.home(), other.plunge_gap(), other.gap_above(), other.gap_below()),
        (5.0, [1.0, 2.0, 20.0], 1.0, 0.0, Some(0.1))
    );
    assert_eq!(THICK.with_thickness(6.0).thickness(), 6.0);
    assert_eq!((THICK.with_thickness(6.0).width(), THICK.with_thickness(6.0).height()), (THICK.width(), THICK.height()));
}
