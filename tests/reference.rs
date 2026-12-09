//! The cutting paths of invented shapes, one of every kind and of the main ways of cutting each:
//! how long each takes to work out, how many moves it has, and a fingerprint of those moves. Run
//! before and after a change that mustn't alter toolpaths, and compare:
//!
//! ```sh
//! cargo test --release --test reference -- --ignored --nocapture
//! ```

use burin::geom::{circle, rect, Path, P};
use burin::relief::{Grid, ToolKind};
use burin::toolpath::{blank_op, default_tools, generate, Boundary, JobSize, Machine, Op, OpKind, ProfilePass, RampKind, Side, Tool};
use std::f64::consts::TAU;

const MACHINE: Machine = Machine { safe_z: 5.0, home: [0.0, 0.0, 20.0], plunge_gap: 2.0, gap_above: 0.0, gap_below: None };
const JOB: JobSize = JobSize { width: 300.0, height: 200.0, thickness: 18.0 };

/// The tool of this kind nearest this diameter, in millimetres.
fn tool(kind: ToolKind, dia: f64) -> Tool {
    let off = |t: &Tool| (t.dia - dia).abs();
    default_tools()
        .into_iter()
        .map(|t| t.in_units(true))
        .filter(|t| t.kind == kind)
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

/// Two rounded hills on a flat ground.
fn hills() -> Grid {
    let mut g = Grid::new(JOB.width, JOB.height, 60_000, 0.0);
    for j in 0..g.ny {
        for i in 0..g.nx {
            let (x, y) = (i as f64 * g.cell, j as f64 * g.cell);
            let hill = |cx: f64, cy: f64, r: f64, h: f64| h * (1.0 - ((x - cx).hypot(y - cy) / r).powi(2)).max(0.0).sqrt();
            g.data[j * g.nx + i] = hill(100.0, 90.0, 50.0, 8.0).max(hill(200.0, 110.0, 35.0, 5.0)) as f32;
        }
    }
    g
}

fn fingerprint(moves: &[burin::toolpath::Move]) -> u64 {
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
#[ignore = "prints times and fingerprints, to compare before and after a change"]
fn every_kind_of_toolpath() {
    let mill = || tool(ToolKind::EndMill, 6.0);
    let vee = || tool(ToolKind::VBit, 12.0);
    let ball = || tool(ToolKind::BallNose, 6.0);
    let make = |kind, tool, depth, paths, change: &dyn Fn(&mut Op)| {
        let mut op = blank_op(kind, "reference".into(), tool, depth, paths);
        change(&mut op);
        op
    };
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
    let hills = hills();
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
