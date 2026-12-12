//! The machine files of invented jobs, compared byte for byte with the ones kept in tests/golden:
//! a change that only moves code about must leave every one of them as it was.
//!
//! ```sh
//! cargo test --release --test reference                          # compares
//! BURIN_GOLDEN_UPDATE=1 cargo test --release --test reference    # writes them again, after a change meant to alter them
//! cargo test --release --test reference -- --ignored --nocapture # how long each kind of toolpath takes
//! ```
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used, reason = "a test stops at the first thing wrong")]

use burin_cam::arcs::Step;
use burin_cam::photo::PhotoSource;
use burin_cam::postp::{self, PostDef, PostJob};
use burin_cam::toolpath::{
    self, blank_op, default_tools, generate, Boundary, FluteEnds, JobSize, Machine, Move, Op, OpKind, Order, OrderChoices, PostPath,
    PostSettings, ProfilePass, RampKind, Side, SlowMoves, StartAt, Tool,
};
use burin_geometry::geom::{circle, polygon, rect, star, Path, P};
use burin_model3d::relief::{Grid, ToolKind};
use std::collections::BTreeMap;
use std::f64::consts::TAU;

mod jobs;
mod shapes;
mod writing;

use jobs::*;
use shapes::*;
use writing::*;

const MACHINE: Machine = Machine::new(5.0, [0.0, 0.0, 20.0], 2.0);
const JOB: JobSize = JobSize::new(300.0, 200.0, 18.0);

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
