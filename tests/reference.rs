//! The machine files of invented jobs, compared byte for byte with the ones kept in tests/golden:
//! a change that only moves code about must leave every one of them as it was.
//!
//! ```sh
//! cargo test --release --test reference                          # compares
//! BURIN_GOLDEN_UPDATE=1 cargo test --release --test reference    # writes them again, after a change meant to alter them
//! cargo test --release --test reference -- --ignored --nocapture # how long each kind of toolpath takes
//! ```

use burin::arcs::Step;
use burin::cam::photo::PhotoSource;
use burin::cam::planetcnc::{self, PlanetJob};
use burin::cam::postp::{self, PostDef, PostJob};
use burin::cam::toolpath::{
    self, blank_op, default_tools, generate, Boundary, FluteEnds, JobSize, Machine, Move, Op, OpKind, Order, OrderChoices, PostPath,
    PostSettings, ProfilePass, RampKind, Side, SlowMoves, StartAt, Tool,
};
use burin::geom::{circle, polygon, rect, star, Path, P};
use burin::model3d::relief::{Grid, ToolKind};
use std::collections::BTreeMap;
use std::f64::consts::TAU;

const MACHINE: Machine = Machine::new(5.0, [0.0, 0.0, 20.0], 2.0);
const JOB: JobSize = JobSize::new(300.0, 200.0, 18.0);

/// The tool of this kind nearest this diameter, in millimetres.
fn tool(kind: ToolKind, dia: f64) -> Tool {
    tool_in(kind, dia, true)
}

/// The tool of this kind nearest this diameter, among those of this unit.
fn tool_in(kind: ToolKind, dia: f64, metric: bool) -> Tool {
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

/// A closed outline that waves in and out.
fn wavy(c: P, r: f64, waves: f64, swing: f64) -> Path {
    let at = |k: usize| k as f64 / 240.0 * TAU;
    Path::closed(
        (0..240).map(|k| (at(k), r + swing * (waves * at(k)).sin())).map(|(a, r)| [c[0] + r * a.cos(), c[1] + r * a.sin()]).collect(),
    )
}

/// A bent open line.
fn bend() -> Path {
    Path::open((0..=60).map(|k| [30.0 + 4.0 * k as f64, 100.0 + 50.0 * (k as f64 / 9.0).sin()]).collect())
}

/// A plate with an island, a hole and a narrow slot.
fn plate() -> Vec<Path> {
    let mut all = vec![Path::closed(rect([150.0, 100.0], 220.0, 140.0, 0.0)), wavy([110.0, 100.0], 25.0, 5.0, 6.0)];
    all.push(Path::closed(circle([200.0, 120.0], 14.0)));
    all.push(Path::closed(rect([195.0, 70.0], 60.0, 9.0, 0.0)));
    all
}

/// Two rounded hills on a flat ground: each hill's centre, radius and height.
fn hills(job: &JobSize, points: usize, two: [[f64; 4]; 2]) -> Grid {
    let mut g = Grid::new(job.width(), job.height(), points, 0.0);
    for j in 0..g.ny {
        for i in 0..g.nx {
            let (x, y) = (i as f64 * g.cell, j as f64 * g.cell);
            let hill = |[cx, cy, r, h]: [f64; 4]| h * (1.0 - ((x - cx).hypot(y - cy) / r).powi(2)).max(0.0).sqrt();
            g.data[j * g.nx + i] = hill(two[0]).max(hill(two[1])) as f32;
        }
    }
    g
}

fn make(kind: OpKind, name: &str, tool: Tool, depth: f64, paths: Vec<Path>, change: impl Fn(&mut Op)) -> Op {
    let mut op = blank_op(kind, name.into(), tool, depth, paths);
    change(&mut op);
    op
}

// ----- The machine files kept in tests/golden -----

/// A job as the program knows it when it writes a machine file.
struct Job {
    name: &'static str,
    metric: bool,
    size: JobSize,
    machine: Machine,
    /// Where the machine's origin sits on the job.
    origin: [f64; 2],
    /// Height zero is the machine's bed rather than the top of the material.
    z_on_bed: bool,
    /// Slower near tight corners, at this share of the cutting rate.
    corner_share: Option<f64>,
    model: Option<Grid>,
    ops: Vec<Op>,
    /// Moves that don't come from a toolpath's own settings, by the toolpath's place in `ops`:
    /// several toolpaths merged into one, or a path kept with its true arcs.
    given: Vec<(usize, Vec<Move>, Option<Vec<Step>>)>,
    /// The ways it is written, among `WRITERS`.
    writers: &'static [&'static str],
}

/// Every shape of a small job, by its factor: 1 in millimetres on a 120 by 80 sheet.
struct Shapes(f64);

impl Shapes {
    fn at(&self, p: P) -> P {
        [p[0] * self.0, p[1] * self.0]
    }
    fn scaled(&self, pts: Vec<P>) -> Vec<P> {
        pts.into_iter().map(|p| self.at(p)).collect()
    }
    /// The outside of the plate, with rounded corners.
    fn outline(&self) -> Path {
        Path::closed(self.scaled(rect([60.0, 40.0], 90.0, 56.0, 8.0)))
    }
    /// A blob that waves in and out.
    fn blob(&self) -> Path {
        let mut p = wavy([42.0, 40.0], 12.0, 5.0, 2.5);
        p.pts = self.scaled(p.pts);
        p
    }
    fn hole(&self) -> Path {
        Path::closed(self.scaled(circle([82.0, 50.0], 7.0)))
    }
    fn slot(&self) -> Path {
        Path::closed(self.scaled(rect([80.0, 26.0], 30.0, 6.0, 0.0)))
    }
    fn five_sides(&self) -> Path {
        Path::closed(self.scaled(polygon([84.0, 44.0], 13.0, 5)))
    }
    fn star(&self) -> Path {
        Path::closed(self.scaled(star([40.0, 40.0], 16.0, 7.0, 5)))
    }
    /// An open line that bends.
    fn wave(&self) -> Path {
        Path::open(self.scaled((0..=24).map(|k| [20.0 + 3.5 * k as f64, 62.0 + 7.0 * (k as f64 / 4.0).sin()]).collect()))
    }
    fn straight(&self) -> Path {
        Path::open(self.scaled(vec![[18.0, 14.0], [70.0, 14.0], [104.0, 22.0]]))
    }
    /// Small circles, as holes to drill are drawn.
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

const SMALL: JobSize = JobSize::new(120.0, 80.0, 12.0);

fn small_job(name: &'static str, ops: Vec<Op>) -> Job {
    Job {
        name,
        metric: true,
        size: SMALL,
        machine: MACHINE,
        origin: [0.0, 0.0],
        z_on_bed: false,
        corner_share: None,
        model: None,
        ops,
        given: Vec::new(),
        writers: &WRITERS,
    }
}

/// Outlines cut every way: either side, tabs, leads, the three ramps, a last pass, open lines.
fn profiles() -> Job {
    let s = Shapes(1.0);
    let mill = || tool(ToolKind::EndMill, 3.0);
    let ops = vec![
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
    small_job("profiles", ops)
}

/// Areas cleared every way, the origin in the middle of the sheet and height zero on the bed.
fn pockets() -> Job {
    let s = Shapes(1.0);
    let mill = || tool(ToolKind::EndMill, 3.0);
    let big = || tool(ToolKind::EndMill, 6.0);
    let ops = vec![
        make(OpKind::Pocket, "Rings", mill(), 5.0, s.plate(), |_| {}),
        make(OpKind::Pocket, "Rings, ramp, a lift each depth", mill(), 5.0, vec![s.blob(), s.slot()], |o| {
            (o.ramp, o.ramp_distance, o.fewer_lifts) = (true, 6.0, false)
        }),
        make(OpKind::Pocket, "Rows at an angle", mill(), 3.0, s.plate(), |o| (o.raster, o.raster_angle) = (true, 30.0)),
        make(OpKind::Pocket, "Rows both ways, outline first", mill(), 3.0, vec![s.five_sides()], |o| {
            (o.raster, o.raster_second, o.profile_pass) = (true, true, ProfilePass::First)
        }),
        make(OpKind::Pocket, "Adaptive", mill(), 3.0, vec![s.star()], |o| (o.adaptive, o.ramp, o.ramp_distance) = (true, true, 5.0)),
        // A larger tool first, then the toolpath's own only where that one couldn't reach.
        make(OpKind::Pocket, "Star [Clear]", big(), 5.0, vec![s.outline(), s.star()], |_| {}),
        make(OpKind::Pocket, "Star", mill(), 5.0, vec![s.outline(), s.star()], |o| (o.rest_only, o.clearance_tool) = (true, Some(big()))),
    ];
    Job { origin: [60.0, 40.0], z_on_bed: true, ..small_job("pockets", ops) }
}

/// Holes: drilled in pecks with a pause at the bottom, and threads milled inside and outside.
fn holes() -> Job {
    let s = Shapes(1.0);
    let thin = || tool(ToolKind::EndMill, 2.0);
    let round = |c: P, r: f64| vec![Path::closed(circle(c, r))];
    let ops = vec![
        make(OpKind::Drill, "Drilled in pecks", tool(ToolKind::Drill, 6.0), 12.0, s.spots(), |o| {
            (o.peck, o.dwell, o.retract_gap) = (true, 0.5, 1.0)
        }),
        make(OpKind::Drill, "Drilled in one go", tool(ToolKind::Drill, 6.0), 4.0, vec![s.hole()], |_| {}),
        make(OpKind::Thread, "Thread in a hole", thin(), 8.0, round([40.0, 40.0], 5.0), |o| (o.thread_pitch, o.thread_passes) = (1.5, 2)),
        make(OpKind::Thread, "Left-hand thread round a post", thin(), 6.0, round([84.0, 40.0], 6.0), |o| {
            (o.thread_pitch, o.thread_passes, o.thread_inside, o.thread_left) = (1.0, 3, false, true)
        }),
    ];
    small_job("holes", ops)
}

/// What a V-bit and an engraving point do, with the cut slowed near tight corners.
fn carving() -> Job {
    let s = Shapes(1.0);
    let vee = || tool(ToolKind::VBit, 12.0);
    let point = || tool(ToolKind::Engraving, 0.5);
    let ops = vec![
        make(OpKind::VCarve, "V-carve", vee(), 6.0, vec![s.star(), s.slot()], |_| {}),
        make(OpKind::VCarve, "V-carve, flat bottom", vee(), 6.0, vec![s.five_sides()], |o| o.flat_depth = 2.0),
        make(OpKind::VCarve, "V-carve with an end mill", tool(ToolKind::EndMill, 2.0), 6.0, vec![s.blob()], |o| {
            (o.flat_depth, o.clear_flat) = (2.0, true)
        }),
        make(OpKind::Prism, "Prism", vee(), 8.0, vec![s.hole()], |_| {}),
        make(OpKind::Chamfer, "Chamfer", vee(), 3.0, vec![s.outline(), s.hole()], |o| (o.chamfer_width, o.chamfer_direction) = (2.0, true)),
        make(OpKind::Engrave, "Engraved lines", point(), 0.3, vec![s.wave(), s.straight()], |o| o.side = Side::On),
        make(OpKind::Engrave, "Engraved, hatched both ways", point(), 0.3, vec![s.slot()], |o| {
            (o.fill, o.hatch, o.cross_hatch, o.stepover) = (true, true, true, 0.8)
        }),
    ];
    Job { corner_share: Some(0.5), ..small_job("carving", ops) }
}

/// Cuts with a round-nosed tool along lines: flutes, a texture, a moulding.
fn strokes() -> Job {
    let s = Shapes(1.0);
    let ball = || tool(ToolKind::BallNose, 6.0);
    let ops = vec![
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
            tool(ToolKind::BallNose, 3.0),
            4.0,
            vec![s.wave(), Path::open(vec![[0.0, 0.0], [5.0, 3.0], [10.0, 0.0]])],
            |o| o.stepover = 1.0,
        ),
    ];
    small_job("strokes", ops)
}

/// A small 3D model roughed and finished every way, and an outline following its surface.
fn relief() -> Job {
    let s = Shapes(0.5);
    let size = JobSize::new(60.0, 40.0, 8.0);
    let mill = || tool(ToolKind::EndMill, 3.0);
    let ball = || tool(ToolKind::BallNose, 3.0);
    let ops = vec![
        make(OpKind::Rough3D, "Roughing by levels", mill(), 2.0, Vec::new(), |o| (o.z_level, o.boundary) = (true, Boundary::Material)),
        make(OpKind::Rough3D, "Roughing by levels, rows, each region to the bottom", mill(), 2.0, Vec::new(), |o| {
            (o.z_level, o.depth_first, o.boundary, o.raster) = (true, true, Boundary::Material, true)
        }),
        make(OpKind::Rough3D, "Roughing along the surface", mill(), 2.0, Vec::new(), |o| {
            (o.z_level, o.boundary) = (false, Boundary::Material)
        }),
        make(OpKind::Finish3D, "Finishing in rows", ball(), 2.0, Vec::new(), |o| {
            (o.raster, o.boundary, o.stepover) = (true, Boundary::Material, 0.8)
        }),
        make(OpKind::Finish3D, "Finishing in rings, inside a shape", ball(), 2.0, vec![s.outline()], |o| {
            (o.raster, o.boundary, o.stepover) = (false, Boundary::Model, 0.8)
        }),
        make(OpKind::Profile, "Outline following the model", mill(), 1.0, vec![s.outline()], |o| o.project = true),
    ];
    let model = hills(&size, 3_000, [[20.0, 18.0, 10.0, 2.0], [40.0, 22.0, 7.0, 1.2]]);
    Job {
        name: "relief",
        metric: true,
        size,
        machine: MACHINE,
        origin: [0.0, 0.0],
        z_on_bed: false,
        corner_share: None,
        model: Some(model),
        ops,
        given: Vec::new(),
        writers: &WRITERS,
    }
}

/// A job drawn in inches, on a sheet 4.8 by 3.2 and half an inch thick.
fn inches() -> Job {
    let s = Shapes(0.04);
    let mill = || tool_in(ToolKind::EndMill, 0.125, false);
    let ops = vec![
        make(OpKind::Pocket, "Pocket", mill(), 0.2, vec![s.blob(), s.slot()], |_| {}),
        make(OpKind::Drill, "Holes", tool_in(ToolKind::Drill, 0.25, false), 0.5, s.spots(), |o| (o.peck, o.dwell) = (true, 0.25)),
        make(OpKind::VCarve, "V-carve", tool_in(ToolKind::VBit, 0.5, false), 0.25, vec![s.five_sides()], |_| {}),
        make(OpKind::Chamfer, "Chamfer", tool_in(ToolKind::VBit, 0.5, false), 0.1, vec![s.hole()], |o| o.chamfer_width = 0.06),
        make(OpKind::Profile, "Cut out", tool_in(ToolKind::EndMill, 0.25, false), 0.5, vec![s.outline()], |o| {
            (o.tabs, o.tab_length, o.tab_thickness, o.tab_count) = (true, 0.3, 0.1, 3);
            (o.ramp, o.ramp_distance) = (true, 0.5);
        }),
        make(OpKind::Profile, "Round leads", mill(), 0.1, vec![s.outline()], |o| {
            (o.lead, o.lead_distance, o.lead_out, o.lead_circular, o.lead_radius) = (true, 0.5, true, true, 0.5)
        }),
    ];
    Job {
        name: "inches",
        metric: false,
        size: JobSize::new(4.8, 3.2, 0.5),
        machine: Machine::new(0.2, [0.0, 0.0, 0.8], 0.08),
        origin: [0.0, 0.0],
        z_on_bed: false,
        corner_share: None,
        model: None,
        ops,
        given: Vec::new(),
        writers: &WRITERS,
    }
}

/// An invented picture, 96 by 64: soft waves of grey with a dark ring, held as the file "waves".
fn hold_picture() -> &'static str {
    let picture = image::GrayImage::from_fn(96, 64, |x, y| {
        let (x, y) = (x as f64, y as f64);
        let waves = 0.5 + 0.5 * (x / 9.0).sin() * (y / 7.0).cos();
        let ring = (((x - 60.0).hypot(y - 30.0) - 18.0).abs() / 4.0).min(1.0);
        image::Luma([(255.0 * waves * ring) as u8])
    });
    let mut bytes = std::io::Cursor::new(Vec::new());
    picture.write_to(&mut bytes, image::ImageFormat::Png).expect("the picture as a file");
    burin::cam::photo::hold("waves", &std::sync::Arc::new(bytes.into_inner()));
    "waves"
}

/// Pictures carved with a V-bit: a picture as grooves and as pencil strokes, and the 3D model
/// seen from above the same two ways.
fn pictures() -> Job {
    let s = Shapes(1.0);
    let vee = || tool(ToolKind::VBit, 12.0);
    let file = hold_picture();
    let placed = |change: &dyn Fn(&mut PhotoSource)| {
        let mut src = PhotoSource { file: file.into(), at: [14.0, 12.0], size: [90.0, 60.0], ..PhotoSource::default() };
        change(&mut src);
        Some(src)
    };
    let of_model = |sketch: bool| Some(PhotoSource { from_model: true, sketch, ..PhotoSource::default() });
    let ops = vec![
        make(OpKind::Photo, "Picture in grooves", vee(), 1.5, Vec::new(), |o| o.photo = placed(&|_| {})),
        make(OpKind::Photo, "Picture turned, light parts deep, inside a shape", vee(), 1.0, vec![s.outline()], |o| {
            o.photo = placed(&|p| (p.angle, p.light_deep, p.contrast) = (20.0, true, 1.6));
            (o.raster_angle, o.stepover, o.start_depth) = (45.0, 2.0, 0.2);
        }),
        make(OpKind::Photo, "Picture as pencil strokes", vee(), 1.0, Vec::new(), |o| {
            o.photo = placed(&|p| (p.sketch, p.detail) = (true, 0.7))
        }),
        make(OpKind::Photo, "Model in grooves", vee(), 1.2, vec![s.outline()], |o| o.photo = of_model(false)),
        make(OpKind::Photo, "Model as pencil strokes", vee(), 1.0, Vec::new(), |o| o.photo = of_model(true)),
    ];
    let model = hills(&SMALL, 6_000, [[40.0, 40.0, 26.0, 6.0], [86.0, 44.0, 18.0, 4.0]]);
    Job { model: Some(model), ..small_job("pictures", ops) }
}

/// Toolpaths with one tool merged into one, cut by cut: part by part in the usual order, in
/// the order they were picked, and one toolpath taken up again from its fifth cut.
fn merged() -> Job {
    let s = Shapes(1.0);
    let mill = || tool(ToolKind::EndMill, 3.0);
    let parts = [
        make(OpKind::Profile, "Inside", mill(), 6.0, vec![s.hole(), s.slot()], |o| o.side = Side::Inside),
        make(OpKind::Pocket, "Pocket", mill(), 3.0, vec![s.blob()], |_| {}),
        make(OpKind::Drill, "Holes", mill(), 5.0, s.spots(), |o| o.peck = true),
        make(OpKind::Profile, "Outside", mill(), 12.0, vec![s.outline()], |o| {
            (o.tabs, o.tab_length, o.tab_thickness, o.tab_count) = (true, 6.0, 2.0, 4)
        }),
    ];
    let made: Vec<Vec<Move>> = parts.iter().map(|op| generate(op, MACHINE, &SMALL, None).expect("a part to merge")).collect();
    let lists: Vec<&[Move]> = made.iter().map(|m| m.as_slice()).collect();
    let picked = OrderChoices { selection: true, left_to_right: false, bottom_to_top: false, grid: false, shortest: false };
    let named = |name: &str| make(OpKind::Profile, name, mill(), 12.0, Vec::new(), |_| {});
    let ops = vec![named("Merged, part by part"), named("Merged, as picked"), named("Holes, from the fifth cut on")];
    let given = vec![
        (0, toolpath::merged_moves(&lists, OrderChoices::default(), true, MACHINE, true), None),
        (1, toolpath::merged_moves(&lists, picked, false, MACHINE, true), None),
        (2, toolpath::moves_from_cut(&made[2], 4, MACHINE, true), None),
    ];
    Job { given, ..small_job("merged", ops) }
}

/// A path kept with its true arcs, as a file from another program gives it: a slot with round
/// ends and a round hole, each curve also as a few straight sides. Files written with arcs take
/// the arcs as they are; the others follow the straight sides.
fn kept_arcs() -> Job {
    let (safe, z) = (MACHINE.safe_z(), -2.0);
    let fast = |x: f64, y: f64, z: f64| Move { p: [x, y, z], rapid: true, join: false };
    let cut = |x: f64, y: f64, z: f64| Move { p: [x, y, z], rapid: false, join: false };
    let mut moves = Vec::new();
    let mut steps = Vec::new();
    let straight = |moves: &mut Vec<Move>, steps: &mut Vec<Step>, m: Move| {
        moves.push(m);
        steps.push(Step::Straight(m));
    };
    // An arc about `centre` from where the path is, `turn` degrees round (anticlockwise above zero):
    // twelve straight sides in the moves, one arc in the steps.
    let arc = |moves: &mut Vec<Move>, steps: &mut Vec<Step>, centre: [f64; 2], turn: f64| {
        let from = moves[moves.len() - 1].p;
        let (r, a0) = ((from[0] - centre[0]).hypot(from[1] - centre[1]), (from[1] - centre[1]).atan2(from[0] - centre[0]));
        let at = |k: usize| {
            let a = a0 + turn.to_radians() * k as f64 / 12.0;
            [centre[0] + r * a.cos(), centre[1] + r * a.sin(), from[2]]
        };
        moves.extend((1..=12).map(|k| Move { p: at(k), rapid: false, join: false }));
        steps.push(Step::Arc { end: at(12), centre, counter_clockwise: turn > 0.0 });
    };
    let home = Move { p: MACHINE.home(), rapid: true, join: false };
    straight(&mut moves, &mut steps, home);
    // The slot, anticlockwise.
    straight(&mut moves, &mut steps, fast(20.0, 20.0, safe));
    straight(&mut moves, &mut steps, cut(20.0, 20.0, z));
    straight(&mut moves, &mut steps, cut(60.0, 20.0, z));
    arc(&mut moves, &mut steps, [60.0, 30.0], 180.0);
    straight(&mut moves, &mut steps, cut(20.0, 40.0, z));
    arc(&mut moves, &mut steps, [20.0, 30.0], 180.0);
    straight(&mut moves, &mut steps, fast(20.0, 20.0, safe));
    // The hole, clockwise, in two halves.
    straight(&mut moves, &mut steps, fast(98.0, 50.0, safe));
    straight(&mut moves, &mut steps, cut(98.0, 50.0, z));
    arc(&mut moves, &mut steps, [90.0, 50.0], -180.0);
    arc(&mut moves, &mut steps, [90.0, 50.0], -180.0);
    straight(&mut moves, &mut steps, fast(98.0, 50.0, safe));
    straight(&mut moves, &mut steps, home);
    let ops = vec![make(OpKind::Profile, "Kept with its arcs", tool(ToolKind::EndMill, 3.0), 2.0, Vec::new(), |_| {})];
    Job { given: vec![(0, moves, Some(steps))], ..small_job("kept-arcs", ops) }
}

/// A small job written one way only.
fn own_job(name: &'static str, ops: Vec<Op>) -> Job {
    Job { writers: OWN_ONLY, ..small_job(name, ops) }
}

/// Outlines: where they start and how they go down, in and out, and their tabs, passes and last pass.
fn entries() -> Job {
    let s = Shapes(1.0);
    let mill = || tool(ToolKind::EndMill, 3.0);
    let round = |c: P, r: f64| Path::closed(circle(c, r));
    // A round end on a narrow neck, drawn from the corner where the two meet.
    let keyhole = || {
        let mut pts: Vec<P> = (0..=40)
            .map(|k| k as f64 / 40.0 * 300.0 - 60.0)
            .map(|a| a.to_radians())
            .map(|a| [60.0 + 10.0 * a.cos(), 50.0 + 10.0 * a.sin()])
            .collect();
        pts.extend([[55.0, 20.0], [65.0, 20.0]]);
        Path::closed(pts)
    };
    let near = |place: u8| move |o: &mut Op| o.start_at = StartAt::Near(place);
    let ops = vec![
        make(OpKind::Profile, "From the corner's arc", mill(), 2.0, vec![keyhole()], |o| o.start_at = StartAt::Keep),
        make(OpKind::Profile, "From the corner's arc, inside", mill(), 2.0, vec![keyhole()], |o| {
            (o.start_at, o.side) = (StartAt::Keep, Side::Inside)
        }),
        make(OpKind::Profile, "From the top left", mill(), 2.0, vec![s.outline(), s.star()], near(0)),
        make(OpKind::Profile, "From the bottom right, lines too", mill(), 2.0, vec![s.hole(), s.wave(), s.straight()], near(4)),
        make(OpKind::Profile, "On closed lines", mill(), 2.0, vec![s.outline(), s.star()], |o| o.side = Side::On),
        make(OpKind::Profile, "Tabs and a ramp", mill(), 9.0, vec![s.outline()], |o| {
            (o.tabs, o.tab_length, o.tab_thickness, o.tab_count) = (true, 6.0, 4.0, 3);
            (o.ramp, o.ramp_distance) = (true, 20.0);
        }),
        make(OpKind::Profile, "Tabs on curves, a spiral ramp", mill(), 9.0, vec![s.blob()], |o| {
            (o.tabs, o.tab_length, o.tab_thickness, o.tab_count) = (true, 4.0, 4.0, 2);
            (o.ramp, o.ramp_kind) = (true, RampKind::Spiral);
        }),
        make(OpKind::Profile, "Tabs where they were put, one at the start", mill(), 6.0, vec![s.outline()], |o| {
            (o.tabs, o.tab_length, o.tab_thickness, o.start_at) = (true, 6.0, 2.0, StartAt::Near(6));
            o.tab_spots = vec![[15.0, 20.0], [60.0, 68.0], [105.0, 40.0], [60.0, 40.0]];
        }),
        make(OpKind::Profile, "Tabs, led in and run on", mill(), 6.0, vec![s.outline()], |o| {
            (o.tabs, o.tab_length, o.tab_thickness, o.tab_count, o.tabs_off_corners) = (true, 6.0, 2.0, 3, false);
            (o.lead, o.lead_distance, o.lead_out, o.overcut) = (true, 5.0, true, 60.0);
        }),
        make(OpKind::Profile, "Run on past the start", mill(), 2.0, vec![s.hole()], |o| (o.side, o.overcut) = (Side::Inside, 4.0)),
        make(OpKind::Profile, "Down the lead", mill(), 6.0, vec![s.outline()], |o| {
            (o.lead, o.lead_distance, o.lead_circular, o.lead_radius) = (true, 6.0, true, 5.0);
            (o.ramp, o.ramp_on_lead) = (true, true);
        }),
        make(OpKind::Profile, "There and back down the lead", mill(), 6.0, vec![s.outline()], |o| {
            (o.lead, o.lead_by_angle, o.lead_sweep, o.lead_circular, o.lead_radius) = (true, true, 60.0, true, 5.0);
            (o.ramp, o.ramp_on_lead, o.ramp_kind, o.lead_out) = (true, true, RampKind::ZigZag, true);
        }),
        make(
            OpKind::Profile,
            "Leads shortened between close shapes",
            mill(),
            2.0,
            vec![round([30.0, 40.0], 10.0), round([56.0, 40.0], 10.0)],
            |o| (o.lead, o.lead_distance, o.lead_angle) = (true, 12.0, 45.0),
        ),
        make(OpKind::Profile, "No room for a lead", mill(), 2.0, vec![round([30.0, 40.0], 10.0), round([54.0, 40.0], 10.0)], |o| {
            (o.lead, o.lead_distance, o.start_at) = (true, 20.0, StartAt::Near(3))
        }),
        make(OpKind::Profile, "Leads in narrow shapes", mill(), 2.0, vec![s.slot(), s.hole()], |o| {
            (o.side, o.lead, o.lead_distance) = (Side::Inside, true, 6.0)
        }),
        make(OpKind::Profile, "Lead into a circle of few points", mill(), 2.0, vec![Path::closed(polygon([60.0, 40.0], 12.0, 16))], |o| {
            (o.side, o.lead, o.lead_distance, o.start_at) = (Side::Inside, true, 4.0, StartAt::Keep)
        }),
        make(OpKind::Profile, "Lines, led in and out", mill(), 6.0, vec![s.straight()], |o| {
            (o.side, o.lead, o.lead_distance, o.lead_out, o.ramp, o.ramp_distance) = (Side::On, true, 4.0, true, true, 8.0)
        }),
        make(OpKind::Profile, "Zig-zag by its angle", mill(), 6.0, vec![s.five_sides()], |o| {
            (o.ramp, o.ramp_kind, o.ramp_by_angle, o.ramp_angle) = (true, RampKind::ZigZag, true, 15.0)
        }),
        make(OpKind::Profile, "Zig-zag by its angle, several times", mill(), 6.0, vec![s.five_sides()], |o| {
            (o.ramp, o.ramp_kind, o.ramp_by_angle, o.ramp_angle, o.ramp_angle_limit) = (true, RampKind::ZigZag, true, 5.0, 6.0)
        }),
        make(OpKind::Profile, "Zig-zag up to a tab", mill(), 6.0, vec![s.outline()], |o| {
            (o.tabs, o.tab_length, o.tab_thickness, o.tab_count) = (true, 6.0, 2.0, 4);
            (o.ramp, o.ramp_kind, o.ramp_distance) = (true, RampKind::ZigZag, 80.0);
        }),
        make(OpKind::Profile, "Smooth ramp by its angle, impossible", mill(), 6.0, vec![s.five_sides()], |o| {
            (o.ramp, o.ramp_by_angle, o.ramp_angle) = (true, true, 120.0)
        }),
        make(OpKind::Profile, "Last pass the other way, as drawn", mill(), 9.0, vec![s.hole(), s.slot(), s.blob()], |o| {
            (o.last_pass, o.last_allowance, o.last_reverse, o.order, o.order_choices) = (true, 0.4, true, Order::AsDrawn, None)
        }),
        make(OpKind::Profile, "Last pass after a spiral", mill(), 6.0, vec![s.five_sides(), s.hole()], |o| {
            (o.last_pass, o.last_allowance, o.ramp, o.ramp_kind) = (true, 0.4, true, RampKind::Spiral)
        }),
        make(OpKind::Profile, "Last pass, led in", mill(), 6.0, vec![s.slot(), s.hole()], |o| {
            (o.side, o.last_pass, o.last_allowance, o.lead, o.lead_distance, o.overcut) = (Side::Inside, true, 1.6, true, 2.0, 1.0)
        }),
        make(OpKind::Profile, "Passes by hand, and lines from either end", mill(), 4.0, vec![s.straight(), s.wave()], |o| {
            (o.side, o.open_either_way, o.zigzag_open) = (Side::On, true, true);
            o.passes = vec![1.0, 2.5, 4.0];
        }),
        make(OpKind::Profile, "A thin last depth, lines from either end", mill(), 7.0, vec![s.wave(), s.straight()], |o| {
            (o.side, o.open_either_way, o.last_thickness) = (Side::On, true, 0.5)
        }),
        make(OpKind::Profile, "Whole passes, a shorter last", mill(), 7.0, vec![s.hole()], |o| o.keep_exact = true),
    ];
    own_job("entries", ops)
}

/// Areas cleared where the passes leave something: corners, bends, bulges, snug holes, rows down a ramp.
fn clearing() -> Job {
    let s = Shapes(1.0);
    let mill = || tool(ToolKind::EndMill, 3.0);
    let round = |c: P, r: f64| Path::closed(circle(c, r));
    // A wide body with a narrow nose.
    let nose = || Path::closed(vec![[15.0, 10.0], [45.0, 10.0], [45.0, 12.0], [62.0, 16.0], [45.0, 20.0], [45.0, 22.0], [15.0, 22.0]]);
    // A strip with a bulge in its side.
    let bulge = || {
        Path::closed(vec![[70.0, 10.0], [110.0, 10.0], [110.0, 15.7], [93.0, 15.7], [93.0, 16.6], [87.0, 16.6], [87.0, 15.7], [70.0, 15.7]])
    };
    // A quarter of a round band.
    let band = |width: f64| {
        let at = |r: f64, k: usize| [12.0 + r * (k as f64 * TAU / 120.0).cos(), 30.0 + r * (k as f64 * TAU / 120.0).sin()];
        Path::closed((0..=30).map(|k| at(34.0, k)).chain((0..=30).rev().map(|k| at(34.0 - width, k))).collect())
    };
    let wedge = || Path::closed(vec![[60.0, 30.0], [108.0, 30.0], [64.0, 62.0]]);
    let ops = vec![
        make(OpKind::Pocket, "Rings far apart", mill(), 4.0, vec![nose(), bulge(), band(6.6), wedge()], |o| o.stepover = 2.8),
        make(OpKind::Pocket, "Rings as far apart as the tool", mill(), 2.0, vec![s.star(), s.five_sides(), s.hole()], |o| o.stepover = 3.0),
        make(OpKind::Pocket, "Rings round an island, far apart", mill(), 2.0, s.plate(), |o| o.stepover = 2.6),
        make(
            OpKind::Pocket,
            "Holes with something left in the middle",
            mill(),
            4.0,
            vec![round([30.0, 40.0], 3.3), round([50.0, 40.0], 1.5), round([70.0, 40.0], 6.2), round([90.0, 40.0], 1.6)],
            |o| o.stepover = 2.8,
        ),
        make(OpKind::Pocket, "Rows down a ramp, outline last", mill(), 5.0, vec![s.star(), s.slot()], |o| {
            (o.raster, o.ramp, o.ramp_distance, o.raster_allowance, o.profile_pass) = (true, true, 5.0, 0.3, ProfilePass::Last)
        }),
        make(OpKind::Pocket, "Rows with no outline", mill(), 3.0, vec![wedge(), s.blob()], |o| {
            (o.raster, o.raster_angle, o.stepover, o.profile_pass) = (true, 20.0, 2.0, ProfilePass::None)
        }),
        make(OpKind::Pocket, "Rows with a wider allowance", mill(), 2.0, s.plate(), |o| {
            (o.raster, o.raster_allowance, o.allowance, o.stepover, o.climb) = (true, 1.5, 0.4, 2.7, false)
        }),
        make(OpKind::Pocket, "With an open line", mill(), 2.0, vec![s.star(), s.straight()], |_| {}),
        make(OpKind::Pocket, "Rows round islands, no outline", mill(), 2.0, s.plate(), |o| {
            (o.raster, o.stepover, o.profile_pass) = (true, 2.4, ProfilePass::None)
        }),
        make(OpKind::Pocket, "Adaptive in a narrow slot", mill(), 2.0, vec![Path::closed(rect([60.0, 40.0], 30.0, 4.1, 0.3))], |o| {
            (o.adaptive, o.ramp) = (true, true)
        }),
        make(OpKind::Pocket, "Adaptive in a wedge", mill(), 3.0, vec![wedge()], |o| (o.adaptive, o.ramp) = (true, true)),
        make(OpKind::Pocket, "Adaptive, no ramp", mill(), 3.0, vec![band(9.0)], |o| o.adaptive = true),
        make(OpKind::Pocket, "Star after two tools", tool(ToolKind::EndMill, 2.0), 4.0, vec![s.star()], |o| {
            (o.rest_only, o.clearance_tool) = (true, Some(tool(ToolKind::EndMill, 12.0)));
            o.more_clearance = vec![tool(ToolKind::EndMill, 3.0), tool(ToolKind::EndMill, 6.0)];
        }),
        make(OpKind::Pocket, "Nearest first", mill(), 2.0, vec![wedge(), round([24.0, 20.0], 6.0), s.slot()], |o| o.order_choices = None),
        make(OpKind::Pocket, "As drawn", mill(), 2.0, vec![wedge(), round([24.0, 20.0], 6.0)], |o| o.order = Order::AsDrawn),
    ];
    own_job("clearing", ops)
}

/// Carving to a flat bottom, with a tool that clears it or without, and with a ball nose.
fn flats() -> Job {
    let s = Shapes(1.0);
    let vee = || tool(ToolKind::VBit, 12.0);
    let thin = || tool(ToolKind::EndMill, 2.0);
    let round = |c: P, r: f64| Path::closed(circle(c, r));
    // A wide shape with two round holes side by side, a thin waist between them.
    let eight = || vec![Path::closed(rect([40.0, 40.0], 50.0, 30.0, 4.0)), round([30.0, 40.0], 8.0), round([49.0, 40.0], 8.0)];
    // Two wide ends joined by a narrow neck.
    let neck = || {
        Path::closed(vec![
            [75.0, 10.0],
            [95.0, 10.0],
            [95.0, 34.0],
            [86.0, 34.0],
            [86.0, 46.0],
            [95.0, 46.0],
            [95.0, 70.0],
            [75.0, 70.0],
            [75.0, 46.0],
            [84.0, 46.0],
            [84.0, 34.0],
            [75.0, 34.0],
        ])
    };
    let ops = vec![
        make(OpKind::VCarve, "End mill after a larger one", thin(), 6.0, vec![s.star(), neck()], |o| {
            (o.flat_depth, o.clearance_tool) = (3.0, Some(tool(ToolKind::EndMill, 6.0)))
        }),
        make(OpKind::VCarve, "End mill to its own depth", thin(), 3.0, vec![s.hole()], |_| {}),
        make(OpKind::VCarve, "Flat bottom, cleared by an end mill", vee(), 6.0, [eight(), vec![neck()]].concat(), |o| {
            (o.flat_depth, o.clearance_tool) = (1.5, Some(tool(ToolKind::EndMill, 6.0)))
        }),
        make(OpKind::VCarve, "Flat bottom, cleared by the bit", vee(), 6.0, [eight(), vec![neck()]].concat(), |o| o.flat_depth = 1.0),
        make(OpKind::VCarve, "Flat bottom in passes", vee(), 6.0, vec![s.star()], |o| {
            (o.flat_depth, o.start_depth, o.allowance, o.tool.clear_step) = (5.0, 1.0, 0.2, 2.0)
        }),
        make(OpKind::VCarve, "As deep as the material", vee(), 6.0, vec![s.outline()], |o| o.start_depth = 8.0),
        make(OpKind::VCarve, "Ball nose", tool(ToolKind::BallNose, 6.0), 6.0, vec![s.slot(), s.star()], |_| {}),
        make(OpKind::VCarve, "Ball nose, flat bottom", tool(ToolKind::BallNose, 3.0), 6.0, vec![s.five_sides(), neck()], |o| {
            o.flat_depth = 0.8
        }),
        make(OpKind::VCarve, "Between holes", vee(), 6.0, eight(), |_| {}),
        make(OpKind::VCarve, "Round holes", vee(), 6.0, vec![round([30.0, 40.0], 3.0), round([60.0, 40.0], 2.0)], |_| {}),
        make(OpKind::Prism, "Prism, held to a depth", vee(), 2.0, vec![s.star()], |o| o.start_depth = 0.5),
    ];
    own_job("flats", ops)
}

/// The 3D model cut region by region, inside limits, and after larger tools.
fn surfaces() -> Job {
    let s = Shapes(0.5);
    let size = JobSize::new(60.0, 40.0, 10.0);
    let mill = || tool(ToolKind::EndMill, 3.0);
    let ball = || tool(ToolKind::BallNose, 3.0);
    let ops = vec![
        make(OpKind::Rough3D, "Each region to the bottom, the limits first", mill(), 2.0, Vec::new(), |o| {
            (o.depth_first, o.boundary, o.profile_pass) = (true, Boundary::Material, ProfilePass::First);
            (o.tool.pass_depth, o.allowance, o.stepover) = (2.5, 0.3, 2.0);
        }),
        make(OpKind::Rough3D, "Each region to the bottom, inside a shape", mill(), 2.0, vec![s.outline()], |o| {
            (o.depth_first, o.boundary, o.boundary_offset, o.profile_pass) = (true, Boundary::Selected, 1.0, ProfilePass::None);
            (o.tool.pass_depth, o.raster_angle, o.stepover) = (2.5, 30.0, 2.0);
        }),
        make(OpKind::Rough3D, "Roughing after a larger tool", tool(ToolKind::EndMill, 2.0), 2.0, Vec::new(), |o| {
            (o.boundary, o.rest_only, o.clearance_tool) = (Boundary::Material, true, Some(tool(ToolKind::EndMill, 6.0)));
            o.depth_first = true;
        }),
        make(OpKind::Finish3D, "Finishing in rings", ball(), 2.0, Vec::new(), |o| {
            (o.boundary, o.stepover, o.climb) = (Boundary::Material, 2.0, false)
        }),
        make(OpKind::Finish3D, "Finishing in rings, round a shape and its hole", ball(), 2.0, vec![s.outline(), s.star()], |o| {
            (o.boundary, o.boundary_offset, o.stepover) = (Boundary::Selected, 1.0, 1.2)
        }),
        make(OpKind::Finish3D, "Finishing in rows across", ball(), 2.0, vec![s.outline()], |o| {
            (o.raster, o.raster_along_x, o.stepover, o.boundary_offset) = (true, false, 1.5, -1.0)
        }),
        make(OpKind::Finish3D, "Finishing after a larger tool", ball(), 2.0, Vec::new(), |o| {
            (o.boundary, o.rest_only, o.stepover, o.clearance_tool) = (Boundary::Material, true, 0.8, Some(tool(ToolKind::BallNose, 6.0)))
        }),
        make(OpKind::Engrave, "Line following the model", ball(), 0.5, vec![s.wave(), s.straight()], |o| {
            (o.side, o.project) = (Side::On, true)
        }),
        make(OpKind::Drill, "Holes following the model", tool(ToolKind::Drill, 6.0), 2.0, s.spots(), |o| o.project = true),
    ];
    let model = hills(&size, 2_000, [[20.0, 18.0, 10.0, 6.0], [38.0, 22.0, 9.0, 4.0]]);
    Job { size, model: Some(model), machine: MACHINE.with_gap_below(Some(3.0)), ..own_job("surfaces", ops) }
}

/// Many shapes, cut in every order that can be asked for.
fn orders() -> Job {
    let mill = || tool(ToolKind::EndMill, 2.0);
    let none = OrderChoices { selection: false, left_to_right: false, bottom_to_top: false, grid: false, shortest: false };
    // Holes of two sizes strewn over the sheet.
    let holes = || -> Vec<Path> {
        (0..60)
            .map(|k| (k, k as f64))
            .map(|(k, a)| ([60.0 + 50.0 * (2.4 * a).sin(), 40.0 + 32.0 * (1.7 * a * a).cos()], if k % 3 == 0 { 1.0 } else { 1.4 }))
            .map(|(c, r)| Path::closed(circle(c, r)))
            .collect()
    };
    // Frames, each with a hole in it and one of them with a frame in it.
    let nested = || -> Vec<Path> {
        let mut all = Vec::new();
        for c in [[25.0, 25.0], [75.0, 25.0], [25.0, 60.0], [75.0, 60.0]] {
            all.push(Path::closed(rect(c, 30.0, 24.0, 0.0)));
            all.push(Path::closed(rect(c, 16.0, 12.0, 2.0)));
            all.push(Path::closed(circle([c[0] + 2.0, c[1]], 2.5)));
        }
        all
    };
    let drilled = |name: &str, choices: OrderChoices| {
        make(OpKind::Drill, name, tool(ToolKind::Drill, 6.0), 2.0, holes(), move |o| o.order_choices = Some(choices))
    };
    let listed = |name: &str, order: Order| {
        make(OpKind::Drill, name, tool(ToolKind::Drill, 6.0), 2.0, holes(), move |o| (o.order, o.order_choices) = (order, None))
    };
    let framed =
        |name: &str, choices: OrderChoices| make(OpKind::Profile, name, mill(), 1.0, nested(), move |o| o.order_choices = Some(choices));
    let ops = vec![
        drilled("Holes, nothing ticked", none),
        drilled("Holes, left to right", OrderChoices { left_to_right: true, ..none }),
        drilled("Holes, bottom to top", OrderChoices { bottom_to_top: true, ..none }),
        drilled("Holes, grid", OrderChoices { grid: true, ..none }),
        drilled("Holes, shortest", OrderChoices { shortest: true, ..none }),
        drilled("Holes, as picked", OrderChoices { selection: true, ..none }),
        drilled(
            "Holes, the best of all",
            OrderChoices { selection: true, left_to_right: true, bottom_to_top: true, grid: true, shortest: true },
        ),
        listed("Holes, nearest", Order::Nearest),
        listed("Holes, from the left", Order::LeftToRight),
        listed("Holes, as drawn", Order::AsDrawn),
        framed("Frames, shortest", OrderChoices { shortest: true, ..none }),
        framed("Frames, grid", OrderChoices { grid: true, ..none }),
        framed("Frames, as picked", OrderChoices { selection: true, ..none }),
        make(
            OpKind::Profile,
            "Lines, nearest",
            mill(),
            1.0,
            (0..18)
                .map(|k| [12.0 + (k as f64 * 37.0) % 97.0, 12.0 + (k as f64 * 23.0) % 51.0])
                .map(|[x, y]| Path::open(vec![[x, y], [x + 8.0 - y / 5.0, y + 6.0]]))
                .collect(),
            |o| (o.side, o.order_choices, o.open_either_way) = (Side::On, None, true),
        ),
        make(OpKind::Pocket, "Pockets, shortest", mill(), 1.0, nested(), |o| {
            o.order_choices = Some(OrderChoices { shortest: true, ..none })
        }),
    ];
    own_job("orders", ops)
}

/// Cuts along lines and round edges asked for in the less usual ways.
fn lines() -> Job {
    let s = Shapes(1.0);
    let vee = || tool(ToolKind::VBit, 12.0);
    let ball = || tool(ToolKind::BallNose, 6.0);
    let profile = || Path::open(vec![[0.0, 0.0], [5.0, 3.0], [10.0, 0.0]]);
    let ops = vec![
        make(OpKind::Engrave, "Engraved, filled with rings", tool(ToolKind::Engraving, 0.5), 0.3, vec![s.five_sides()], |o| {
            (o.fill, o.stepover) = (true, 1.5)
        }),
        make(OpKind::Flute, "Flutes round, ramp at the end only", ball(), 8.0, vec![s.hole(), s.straight()], |o| {
            (o.flute_ends, o.flute_ramp, o.start_depth) = (FluteEnds::End, 40.0, 1.0)
        }),
        make(OpKind::Chamfer, "Chamfer, the way it is drawn", vee(), 3.0, vec![s.outline(), s.wave()], |o| {
            (o.chamfer_width, o.chamfer_direction) = (2.0, false)
        }),
        make(
            OpKind::Thread,
            "Thread of a given depth",
            tool(ToolKind::EndMill, 2.0),
            6.0,
            vec![Path::closed(circle([40.0, 40.0], 5.0))],
            |o| (o.thread_pitch, o.thread_depth, o.thread_passes) = (1.5, 0.7, 3),
        ),
        make(OpKind::Texture, "Texture all over", ball(), 1.5, Vec::new(), |o| {
            (o.tex_cut, o.tex_length, o.stepover, o.raster_angle) = ([0.8, 1.5], [10.0, 20.0], 6.0, 30.0)
        }),
        make(OpKind::Moulding, "Moulding round a closed rail", tool(ToolKind::BallNose, 3.0), 4.0, vec![s.five_sides(), profile()], |o| {
            (o.stepover, o.moulding_auto, o.gap) = (2.0, false, 0.5)
        }),
    ];
    own_job("lines", ops)
}

/// Toolpaths merged in the remaining ways: part by part in the toolpaths' own order, and by the
/// shortest way, whole parts or cut by cut.
fn parts() -> Job {
    let s = Shapes(1.0);
    let mill = || tool(ToolKind::EndMill, 3.0);
    let made: Vec<Vec<Move>> = [
        make(OpKind::Drill, "Holes", mill(), 5.0, s.spots(), |o| (o.peck, o.retract_gap) = (true, 1.0)),
        make(OpKind::Profile, "Inside", mill(), 6.0, vec![s.hole(), s.slot()], |o| o.side = Side::Inside),
        make(OpKind::Pocket, "Pocket", mill(), 3.0, vec![s.blob()], |_| {}),
        make(OpKind::Profile, "Outside", mill(), 12.0, vec![s.outline()], |_| {}),
        make(OpKind::Profile, "Lines", mill(), 2.0, vec![s.wave()], |o| o.side = Side::On),
    ]
    .iter()
    .map(|op| generate(op, MACHINE, &SMALL, None).expect("a part to merge"))
    .collect();
    let lists: Vec<&[Move]> = made.iter().map(|m| m.as_slice()).collect();
    let none = OrderChoices { selection: false, left_to_right: false, bottom_to_top: false, grid: false, shortest: false };
    let merged = |choices: OrderChoices, by_part: bool| toolpath::merged_moves(&lists, choices, by_part, MACHINE, true);
    let given = vec![
        (0, toolpath::merged_moves(&[lists[0], lists[1], lists[4], lists[2]], none, true, MACHINE, true), None),
        (1, merged(OrderChoices { shortest: true, ..none }, false), None),
        (2, merged(OrderChoices { shortest: true, ..none }, true), None),
    ];
    let ops = ["Merged, parts in their own order", "Merged, shortest", "Merged, one part by the shortest way"]
        .map(|name| make(OpKind::Profile, name, mill(), 12.0, Vec::new(), |_| {}))
        .into();
    Job { given, ..own_job("parts", ops) }
}

fn jobs() -> Vec<Job> {
    vec![
        profiles(),
        pockets(),
        holes(),
        carving(),
        strokes(),
        relief(),
        inches(),
        pictures(),
        merged(),
        kept_arcs(),
        entries(),
        clearing(),
        flats(),
        surfaces(),
        orders(),
        lines(),
        parts(),
    ]
}

/// A job whose toolpaths are what matters, not how they are written: one file, in Burin's own G-code.
const OWN_ONLY: &[&str] = &["own"];

/// The ways a job is written: Burin's own G-code plain and with arcs, four of the post processor
/// files that come with it, and the PlanetCNC file.
const WRITERS: [&str; 7] = ["own", "own-arcs-other-unit", "linuxcnc", "fanuc-inch", "shopbot-mm", "sinumerik-mm", "planetcnc"];

/// The post processor file a writer stands for, if it is one.
fn post_of(writer: &str) -> Option<&'static PostDef> {
    let name = match writer {
        "linuxcnc" => "LinuxCNC (*.ngc)",
        "fanuc-inch" => "Fanuc / Haas style (inch) (*.nc)",
        "shopbot-mm" => "ShopBot (mm) (*.sbp)",
        "sinumerik-mm" => "Siemens Sinumerik (MM) (*.mpf)",
        _ => return None,
    };
    Some(burin::cam::postlib::library().iter().find(|d| d.name == name).expect("this post processor comes with Burin"))
}

/// From the job's unit to a file's.
fn scale(job_metric: bool, file_metric: bool) -> f64 {
    match (job_metric, file_metric) {
        (true, false) => 1.0 / 25.4,
        (false, true) => 25.4,
        _ => 1.0,
    }
}

/// A toolpath's way through one machine file: its moves, its true arcs when they were kept, and
/// where it slows down near corners.
struct Route {
    moves: Vec<Move>,
    steps: Option<Vec<Step>>,
    slow: Option<SlowMoves>,
}

/// One job's machine file, put together the way the program does when it saves one.
fn written(job: &Job, made: &[Vec<Move>], exact: &[Option<Vec<Step>>], writer: &str) -> String {
    let z_shift = if job.z_on_bed { job.size.thickness() } else { 0.0 };
    let tolerance = if job.metric { 0.012 } else { 0.0005 };
    let blend = |file_metric: bool| if file_metric { toolpath::BLEND_TOLERANCE_MM } else { toolpath::BLEND_TOLERANCE_MM / 25.4 };
    // Burin's own G-code leaves from the home position and goes back to it; a post processor
    // file says so itself; the PlanetCNC file never goes there.
    let own = writer.starts_with("own");
    let routes: Vec<Route> = job
        .ops
        .iter()
        .zip(made)
        .enumerate()
        .map(|(k, (op, moves))| {
            let (moves, steps) = if writer == "planetcnc" {
                (moves.clone(), exact[k].clone())
            } else {
                toolpath::route_in_file(moves, exact[k].as_deref(), job.machine.home(), own && k == 0, own && k + 1 == made.len())
            };
            match job.corner_share {
                Some(share) => {
                    let (moves, slow) = toolpath::slow_corners(&moves, op.tool.dia, share, toolpath::CORNER_REACH);
                    Route { moves, steps, slow: Some(slow) }
                }
                None => Route { moves, steps, slow: None },
            }
        })
        .collect();
    let items: Vec<PostPath> = job
        .ops
        .iter()
        .zip(&routes)
        .map(|(op, route)| PostPath {
            name: &op.name,
            tool: &op.tool,
            moves: &route.moves,
            dwell: op.dwell,
            steps: route.steps.as_deref(),
            notes: &op.notes,
            slow: route.slow.as_ref(),
        })
        .collect();
    if let Some(def) = post_of(writer) {
        let file_metric = def.metric.unwrap_or(job.metric);
        let info = PostJob {
            origin: job.origin,
            z_shift,
            scale: scale(job.metric, file_metric),
            metric: file_metric,
            job_metric: job.metric,
            blend: (writer == "linuxcnc").then(|| blend(file_metric)),
            size: [job.size.width(), job.size.height(), job.size.thickness()],
            home: job.machine.home(),
            safe_z: job.machine.safe_z(),
            file_name: job.name,
            notes: "An invented job (to compare machine files)",
            date: "2026-01-02".into(),
            time: "03:04".into(),
        };
        return postp::render(def, &items, &info, Some(tolerance));
    }
    if writer == "planetcnc" {
        let k = scale(job.metric, true);
        let info = PlanetJob {
            name: job.name,
            created: "2026-01-02 03:04".into(),
            material: [job.size.width() * k, job.size.height() * k, job.size.thickness() * k],
            origin: job.origin,
            z_shift,
            scale: k,
            job_metric: job.metric,
            arcs: Some(tolerance),
        };
        return planetcnc::gcode(&items, &info);
    }
    // Plain in the job's own unit; with arcs and a corner tolerance in the other one.
    let file_metric = job.metric == (writer == "own");
    let arcs = writer != "own";
    toolpath::gcode(
        &items,
        &PostSettings {
            inches: !file_metric,
            job_metric: job.metric,
            origin: job.origin,
            z_shift,
            scale: scale(job.metric, file_metric),
            arcs: arcs.then_some(tolerance),
            blend: arcs.then(|| blend(file_metric)),
            home: job.machine.home(),
            spin_up: toolpath::SPIN_UP_SECONDS,
        },
    )
}

/// Every machine file of every job, by the name it is kept under.
fn machine_files() -> BTreeMap<String, String> {
    let mut files = BTreeMap::new();
    for job in jobs() {
        let given = |k: usize| job.given.iter().find(|(place, ..)| *place == k);
        let made: Vec<Vec<Move>> = job
            .ops
            .iter()
            .enumerate()
            .map(|(k, op)| {
                if let Some((_, moves, _)) = given(k) {
                    return moves.clone();
                }
                let of_model = op.photo.as_ref().is_some_and(|p| p.from_model);
                let model = job.model.as_ref().filter(|_| op.kind.uses_model() || op.project || of_model);
                generate(op, job.machine, &job.size, model).unwrap_or_else(|why| panic!("{}, {}: not made: {why}", job.name, op.name))
            })
            .collect();
        let exact: Vec<Option<Vec<Step>>> = (0..job.ops.len()).map(|k| given(k).and_then(|(_, _, steps)| steps.clone())).collect();
        for writer in job.writers {
            files.insert(format!("{}.{writer}.txt", job.name), written(&job, &made, &exact, writer));
        }
    }
    files
}

/// Where two texts first differ: the line's number and the line in each, line ends shown.
fn first_difference(expected: &str, got: &str) -> String {
    let (mut a, mut b) = (expected.split_inclusive('\n'), got.split_inclusive('\n'));
    let mut line = 1;
    loop {
        match (a.next(), b.next()) {
            (Some(x), Some(y)) if x == y => line += 1,
            (None, None) => return "no difference".into(),
            (x, y) => {
                let show = |l: Option<&str>| l.map_or("(the file ends)".to_string(), |l| format!("{l:?}"));
                return format!("line {line}\n    expected {}\n    got      {}", show(x), show(y));
            }
        }
    }
}

const GOLDEN: &str = "tests/golden";

#[test]
fn machine_files_are_byte_for_byte_the_kept_ones() {
    let files = machine_files();
    let folder = std::path::Path::new(GOLDEN);
    let kept: Vec<String> = std::fs::read_dir(folder)
        .expect("tests/golden is there")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.ends_with(".txt"))
        .collect();
    if std::env::var_os("BURIN_GOLDEN_UPDATE").is_some() {
        for name in kept.iter().filter(|n| !files.contains_key(*n)) {
            std::fs::remove_file(folder.join(name)).expect("an old file removed");
        }
        for (name, text) in &files {
            std::fs::write(folder.join(name), text).expect("a file written");
        }
        return;
    }
    let mut wrong = Vec::new();
    for (name, text) in &files {
        let (job, writer) = name.trim_end_matches(".txt").split_once('.').expect("job.writer.txt");
        match std::fs::read(folder.join(name)) {
            Err(_) => wrong.push(format!("job {job}, writer {writer}: {GOLDEN}/{name} is missing")),
            Ok(bytes) if bytes == text.as_bytes() => {}
            Ok(bytes) => wrong.push(format!(
                "job {job}, writer {writer} ({GOLDEN}/{name}): {}",
                first_difference(&String::from_utf8_lossy(&bytes), text)
            )),
        }
    }
    for name in kept.iter().filter(|n| !files.contains_key(*n)) {
        wrong.push(format!("{GOLDEN}/{name} is no longer written by any job"));
    }
    assert!(
        wrong.is_empty(),
        "{} of {} machine files differ from the kept ones:\n{}\nIf the change was meant to alter them, read tests/golden/README.md.",
        wrong.len(),
        files.len(),
        wrong.join("\n")
    );
}

// ----- How long each kind takes -----

fn fingerprint(moves: &[Move]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut take = |bits: u64| {
        for b in bits.to_le_bytes() {
            h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
        }
    };
    for m in moves {
        m.p.iter().for_each(|v| take(v.to_bits()));
        take(m.rapid as u64);
    }
    h
}

#[test]
#[ignore = "timing probe: prints durations, run by hand"]
fn every_kind_of_toolpath() {
    let mill = || tool(ToolKind::EndMill, 6.0);
    let vee = || tool(ToolKind::VBit, 12.0);
    let ball = || tool(ToolKind::BallNose, 6.0);
    let make = |kind, tool, depth, paths, change: &dyn Fn(&mut Op)| make(kind, "reference", tool, depth, paths, change);
    let open = || vec![bend(), Path::open(vec![[20.0, 20.0], [280.0, 20.0]])];
    let surface = |o: &mut Op| (o.z_level, o.boundary) = (false, Boundary::Material);
    let mut all: Vec<(&str, Op)> = vec![
        ("profile outside", make(OpKind::Profile, mill(), 12.0, plate(), &|_| {})),
        (
            "profile inside, smooth ramp",
            make(OpKind::Profile, mill(), 12.0, plate(), &|o| (o.side, o.ramp, o.ramp_distance) = (Side::Inside, true, 20.0)),
        ),
        (
            "profile spiral ramp",
            make(OpKind::Profile, mill(), 12.0, plate(), &|o| (o.ramp, o.ramp_kind, o.ramp_distance) = (true, RampKind::Spiral, 0.0)),
        ),
        (
            "profile zig-zag ramp",
            make(OpKind::Profile, mill(), 12.0, plate(), &|o| (o.ramp, o.ramp_kind, o.ramp_distance) = (true, RampKind::ZigZag, 15.0)),
        ),
        (
            "profile tabs and leads",
            make(OpKind::Profile, mill(), 18.0, plate(), &|o| {
                (o.tabs, o.tab_length, o.tab_thickness, o.tab_count) = (true, 8.0, 3.0, 4);
                (o.lead, o.lead_distance, o.lead_out, o.lead_circular, o.lead_radius) = (true, 6.0, true, true, 5.0);
            }),
        ),
        (
            "profile last pass, square corners",
            make(OpKind::Profile, mill(), 12.0, plate(), &|o| (o.last_pass, o.last_allowance, o.sharp_corners) = (true, 0.5, true)),
        ),
        ("profile open lines", make(OpKind::Profile, mill(), 12.0, open(), &|o| o.side = Side::On)),
        (
            "profile open lines, there and back",
            make(OpKind::Profile, mill(), 12.0, open(), &|o| (o.side, o.zigzag_open) = (Side::On, true)),
        ),
        ("pocket rings", make(OpKind::Pocket, mill(), 12.0, plate(), &|_| {})),
        ("pocket rings, ramp", make(OpKind::Pocket, mill(), 12.0, plate(), &|o| (o.ramp, o.ramp_distance) = (true, 15.0))),
        ("pocket rings, fewer lifts", make(OpKind::Pocket, mill(), 12.0, plate(), &|o| o.fewer_lifts = true)),
        ("pocket rows", make(OpKind::Pocket, mill(), 12.0, plate(), &|o| (o.raster, o.raster_angle) = (true, 30.0))),
        (
            "pocket rows twice, outline first",
            make(OpKind::Pocket, mill(), 12.0, plate(), &|o| {
                (o.raster, o.raster_second, o.profile_pass) = (true, true, ProfilePass::First)
            }),
        ),
        ("pocket adaptive", make(OpKind::Pocket, mill(), 6.0, plate(), &|o| (o.adaptive, o.ramp, o.ramp_distance) = (true, true, 10.0))),
        (
            "pocket rest of a larger tool",
            make(OpKind::Pocket, mill(), 12.0, plate(), &|o| (o.rest_only, o.clearance_tool) = (true, Some(tool(ToolKind::EndMill, 12.0)))),
        ),
        ("drilling, pecks", make(OpKind::Drill, tool(ToolKind::Drill, 6.0), 18.0, plate(), &|o| o.peck = true)),
        ("engraving", make(OpKind::Engrave, tool(ToolKind::Engraving, 3.0), 0.5, open(), &|o| o.side = Side::On)),
        (
            "engraving, hatched",
            make(OpKind::Engrave, tool(ToolKind::Engraving, 3.0), 0.5, plate(), &|o| {
                (o.fill, o.hatch, o.cross_hatch, o.stepover) = (true, true, true, 1.0)
            }),
        ),
        ("v-carve", make(OpKind::VCarve, vee(), 12.0, plate(), &|_| {})),
        ("v-carve, flat bottom", make(OpKind::VCarve, vee(), 12.0, plate(), &|o| o.flat_depth = 3.0)),
        ("v-carve with an end mill", make(OpKind::VCarve, mill(), 12.0, plate(), &|o| (o.flat_depth, o.clear_flat) = (3.0, true))),
        ("prism", make(OpKind::Prism, vee(), 12.0, plate(), &|_| {})),
        ("texture", make(OpKind::Texture, ball(), 2.0, plate(), &|_| {})),
        ("moulding", make(OpKind::Moulding, ball(), 10.0, vec![bend(), Path::open(vec![[0.0, 0.0], [10.0, 6.0], [20.0, 0.0]])], &|_| {})),
        ("flute", make(OpKind::Flute, ball(), 4.0, open(), &|_| {})),
        ("chamfer", make(OpKind::Chamfer, vee(), 3.0, plate(), &|o| (o.chamfer_width, o.chamfer_direction) = (2.0, true))),
        (
            "thread",
            make(OpKind::Thread, tool(ToolKind::EndMill, 3.0), 10.0, vec![Path::closed(circle([60.0, 60.0], 8.0))], &|o| {
                (o.thread_pitch, o.thread_passes) = (1.5, 2)
            }),
        ),
        ("3d roughing, levels", make(OpKind::Rough3D, mill(), 10.0, Vec::new(), &|o| (o.z_level, o.boundary) = (true, Boundary::Material))),
        (
            "3d roughing, levels, depth first",
            make(OpKind::Rough3D, mill(), 10.0, Vec::new(), &|o| {
                (o.z_level, o.depth_first, o.boundary, o.raster) = (true, true, Boundary::Material, true)
            }),
        ),
        ("3d roughing, surface", make(OpKind::Rough3D, mill(), 10.0, Vec::new(), &surface)),
        ("3d finishing, rows", make(OpKind::Finish3D, ball(), 10.0, Vec::new(), &|o| (o.raster, o.boundary) = (true, Boundary::Material))),
        (
            "3d finishing, offsets",
            make(OpKind::Finish3D, ball(), 10.0, Vec::new(), &|o| (o.raster, o.boundary) = (false, Boundary::Material)),
        ),
        ("profile projected on the model", make(OpKind::Profile, mill(), 2.0, plate(), &|o| o.project = true)),
    ];
    let hills = hills(&JOB, 60_000, [[100.0, 90.0, 50.0, 8.0], [200.0, 110.0, 35.0, 5.0]]);
    for (name, op) in &mut all {
        let started = std::time::Instant::now();
        let made = generate(op, MACHINE, &JOB, (op.kind.uses_model() || op.project).then_some(&hills));
        let took = started.elapsed().as_secs_f64();
        match made {
            Ok(moves) => println!("{name:<36} {took:>7.3} s {:>7} moves  {:016x}", moves.len(), fingerprint(&moves)),
            Err(why) => println!("{name:<36} not made: {why}"),
        }
    }
}
