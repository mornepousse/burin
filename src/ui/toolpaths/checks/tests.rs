//! Tests of the checks before sending to the machine.

use super::*;
use crate::cam::toolpath::{self, OpKind};
use crate::model3d::relief::ToolKind;
use crate::project::toolpaths::strays;
use crate::project::{Datum, Job, Toolpath, Units};
use toolpath::Move;

fn toolpath(points: &[([f64; 3], bool)]) -> Toolpath {
    let mut tool = toolpath::default_tools().into_iter().find(|t| t.metric).unwrap();
    tool.dia = 6.0;
    tool.pass_depth = 3.0;
    let op = toolpath::blank_op(OpKind::Profile, "Around".into(), tool, 5.0, Vec::new());
    let mut moves = vec![Move { p: [0.0, 0.0, 20.0], rapid: true, join: false }];
    moves.extend(points.iter().map(|(p, rapid)| Move { p: *p, rapid: *rapid, join: false }));
    moves.push(Move { p: [0.0, 0.0, 20.0], rapid: true, join: false });
    Toolpath::new(op, [0, 0, 0], 0, 0).with_moves(moves)
}

fn job() -> Job {
    job_in(Units::Mm)
}

/// A board of 100 by 100 by 18 in these units.
fn job_in(units: Units) -> Job {
    let mut job = Job::default();
    job.units = units;
    job.with_size(100.0, 100.0, 18.0)
}

fn machine() -> toolpath::Machine {
    toolpath::Machine::new(5.0, [0.0, 0.0, 20.0], 2.0)
}

fn texts(tp: &Toolpath) -> Vec<(Level, String)> {
    check_toolpath(tp, &job(), &machine()).into_iter().map(|f| (f.level, f.text)).collect()
}

/// A pocket with long straight walls and round corners, and a round hole: the kinds of path
/// whose arcs once strayed (a wall written as an arc of hundreds of millimetres).
fn cut(units: Units) -> Toolpath {
    let mut tool = toolpath::default_tools().into_iter().find(|t| t.metric).unwrap();
    tool.dia = 3.125;
    tool.stepover = 0.9;
    tool.pass_depth = 2.0;
    let shapes = vec![
        crate::geom::Path::closed(crate::geom::rect([40.0, 50.0], 30.0, 80.0, 4.0)),
        crate::geom::Path::closed(crate::geom::circle([80.0, 50.0], 6.0)),
    ];
    let op = toolpath::blank_op(OpKind::Pocket, "Pocket".into(), tool, 2.0, shapes);
    let size = toolpath::JobSize::new(100.0, 100.0, 18.0);
    let moves = toolpath::generate(&op, machine(), &size, None).unwrap();
    let _ = units;
    Toolpath::new(op, [0, 0, 0], 0, 0).with_moves(moves)
}

#[test]
fn every_machine_file_reads_back_as_its_toolpath() {
    for units in [Units::Mm, Units::Inches] {
        for (datum, on_bed) in [(Datum::BottomLeft, false), (Datum::Centre, true)] {
            let mut a = App::for_tests();
            a.work.doc.job = job_in(units);
            (a.work.doc.job.datum, a.work.doc.job.z_on_bed) = (datum, on_bed);
            let tp = cut(units);
            for post in 0..a.machining.machine_files.posts.count() {
                for arcs in [false, true] {
                    a.machining.machine_files.posts.index = post;
                    a.machining.machine_files.output.arcs = arcs;
                    assert!(
                        a.machining.machine_files.file_follows(&a.work.doc, &tp).is_none(),
                        "{} {units:?} {datum:?} arcs {arcs}: {:?}",
                        a.machining.machine_files.posts.name(post),
                        a.machining.machine_files.file_follows(&a.work.doc, &tp)
                    );
                }
            }
        }
    }
}

#[test]
fn the_linuxcnc_corner_tolerance_is_written_only_when_asked() {
    let tp = cut(Units::Mm);
    let mut a = App::for_tests();
    a.work.doc.job = job();
    let posts = &a.machining.machine_files.posts;
    let linuxcnc = (0..posts.count()).find(|&i| posts.name(i).starts_with("LinuxCNC")).unwrap();
    let mm = toolpath::POSTS.iter().position(|p| p.0 == "Generic G-code (mm) (*.nc)").unwrap();
    a.machining.machine_files.posts.index = linuxcnc;
    assert!(a.machining.machine_files.posts.takes_blend());
    assert!(!a.gcode_from(&[&tp], "x").unwrap().contains("G64 P"), "off at first");
    a.machining.machine_files.output.blend = true;
    let text = a.gcode_from(&[&tp], "x").unwrap();
    assert!(text.contains("G64 P0.03"), "{}", &text[..text.len().min(300)]);
    // Only the LinuxCNC file takes it: a generic file, read by other controllers, never does.
    a.machining.machine_files.posts.index = mm;
    assert!(!a.machining.machine_files.posts.takes_blend());
    assert!(!a.gcode_from(&[&tp], "x").unwrap().contains("G64"), "not in a generic file");
}

#[test]
fn a_file_that_strays_from_its_toolpath_is_caught() {
    let square: Vec<Move> = [[0.0, 0.0], [50.0, 0.0], [50.0, 50.0], [0.0, 50.0], [0.0, 0.0]]
        .iter()
        .map(|q| Move { p: [q[0], q[1], -2.0], rapid: false, join: false })
        .collect();
    // A wall written as a wide arc: right at its ends, a millimetre off in its middle.
    let text = "G21 G90 G91.1\nG0 X0 Y0 Z5\nG1 Z-2 F100\nG1 X50\nG3 X50 Y50 I-312 J25\nG1 X0\nG1 Y0\n";
    let read = crate::cam::gcodein::read(text);
    let points: Vec<[f64; 3]> = read.moves.iter().filter(|m| !m.rapid).map(|m| m.p).collect();
    let (off, first) = strays(&points, &square, 0.2);
    assert!(off > 0, "the bulge is found");
    assert!((first.unwrap()[0] - 50.0).abs() > 0.2, "{first:?}");
    // The same file with the wall straight says nothing.
    let read = crate::cam::gcodein::read(&text.replace("G3 X50 Y50 I-312 J25", "G1 Y50"));
    let points: Vec<[f64; 3]> = read.moves.iter().filter(|m| !m.rapid).map(|m| m.p).collect();
    assert_eq!(strays(&points, &square, 0.2).0, 0);
    // Arc centres given from zero (G90.1) are read as such.
    let abs = crate::cam::gcodein::read("G21 G90 G90.1\nG0 X10 Y0\nG3 X0 Y10 I0 J0\n");
    assert!(abs.moves.iter().all(|m| (m.p[0].hypot(m.p[1]) - 10.0).abs() < 0.02), "{:?}", abs.moves.last());
}

#[test]
fn an_ordinary_cut_says_nothing() {
    let tp = toolpath(&[
        ([10.0, 10.0, 5.0], true),
        ([10.0, 10.0, -3.0], false),
        ([50.0, 10.0, -3.0], false),
        ([50.0, 10.0, 5.0], true),
        ([60.0, 60.0, 5.0], true),
    ]);
    assert!(texts(&tp).is_empty(), "{:?}", texts(&tp));
}

#[test]
fn a_fast_move_through_the_material_is_a_danger() {
    let tp = toolpath(&[([10.0, 10.0, -1.0], false), ([60.0, 10.0, -1.0], true)]);
    let found = texts(&tp);
    assert!(found.iter().any(|(l, t)| *l == Level::Danger && t.contains("1 fast move goes across")), "{found:?}");
}

#[test]
fn rates_flutes_tabs_and_edges_are_looked_at() {
    let mut tp = toolpath(&[([10.0, 10.0, -12.0], false), ([130.0, 10.0, -12.0], false)]);
    tp.op.tool.feed = 0.0;
    tp.op.tool.flute_length = 10.0;
    tp.op.tabs = true;
    tp.op.tab_thickness = 0.5;
    tp.op.tool.pass_depth = 13.0;
    let found = texts(&tp);
    for part in ["rate is 0", "shank or the holder", "tabs are", "outside the material", "twice the tool's diameter"] {
        assert!(found.iter().any(|(_, t)| t.contains(part)), "{part}: {found:?}");
    }
    // A little into the board is how parts come free; more is said.
    let just = toolpath(&[([10.0, 10.0, -18.5], false), ([20.0, 10.0, -18.5], false)]);
    assert!(!texts(&just).iter().any(|(_, t)| t.contains("past the bottom")));
    let far = toolpath(&[([10.0, 10.0, -20.0], false), ([20.0, 10.0, -20.0], false)]);
    assert!(texts(&far).iter().any(|(_, t)| t.contains("past the bottom")));
}

/// A square 30 wide carved with a 60 degree V-bit 12 wide, whose cone is 10.39 high: left to
/// its width the carving goes 15 / tan 30 = 25.98 deep.
fn carving(thickness: f64, flat_depth: f64) -> (Toolpath, Job) {
    let mut tp = toolpath(&[]);
    let tool = toolpath::default_tools().into_iter().find(|t| t.metric && t.kind == ToolKind::VBit && t.dia == 12.0).unwrap();
    let shapes = vec![crate::geom::Path::closed(crate::geom::rect([50.0, 50.0], 30.0, 30.0, 0.0))];
    tp.op = toolpath::blank_op(OpKind::VCarve, "Carving".into(), tool, 0.0, shapes);
    tp.op.flat_depth = flat_depth;
    let size = toolpath::JobSize::new(100.0, 100.0, thickness);
    tp.set_calculated(toolpath::generate(&tp.op, machine(), &size, None).unwrap());
    let mut job = job();
    job.set_thickness(thickness);
    (tp, job)
}

#[test]
fn a_carving_held_by_its_material_or_deeper_than_its_bit_s_point_is_told() {
    let said = |thickness: f64, flat_depth: f64| -> Vec<String> {
        let (tp, job) = carving(thickness, flat_depth);
        let about = |f: &Finding| f.level == Level::Check && (f.text.contains("limited") || f.text.contains("point of the bit"));
        check_toolpath(&tp, &job, &machine()).into_iter().filter(about).map(|f| f.text).collect()
    };
    // Held at the bottom of 18 mm, which is below the 10.39 of the cone: both are said.
    let both = said(18.0, 0.0);
    assert!(both.len() == 2 && both[0].contains("limited to 18.0 mm") && both[0].contains("not thick enough"), "{both:?}");
    assert!(both[1].contains("goes 18.0 mm deep") && both[1].contains("(10.3923 mm)") && both[1].contains("straight part"), "{both:?}");
    // In thin material the point is never passed.
    let by_material = said(6.0, 0.0);
    assert!(by_material.len() == 1 && by_material[0].contains("limited to 6.0 mm"), "{by_material:?}");
    // In material thick enough, only the bit's point is told of.
    let below_point = said(40.0, 0.0);
    assert!(below_point.len() == 1 && below_point[0].contains("point of the bit"), "{below_point:?}");
    // A flat depth the person asked for is theirs: nothing to tell.
    assert!(said(18.0, 3.0).is_empty());
    // Nor does such a carving ever go through the material.
    let (tp, job) = carving(6.0, 0.0);
    assert!(!check_toolpath(&tp, &job, &machine()).iter().any(|f| f.text.contains("past the bottom")));
}

#[test]
fn the_clearance_and_home_heights_are_looked_at() {
    let tp = toolpath(&[([10.0, 10.0, -1.0], false), ([20.0, 10.0, -1.0], false)]);
    let low = machine().with_safe_z(0.0).with_home([0.0, 0.0, -1.0]);
    let found: Vec<String> = check_toolpath(&tp, &job(), &low).into_iter().map(|f| f.text).collect();
    assert!(
        found.iter().any(|t| t.contains("clearance height is at or below")) && found.iter().any(|t| t.contains("home position is lower")),
        "{found:?}"
    );
}

/// A project with squares of 40 mm side by side, `gap` apart, cut out by one outline of 3 mm.
fn squares(gap: f64, tabs: bool) -> Doc {
    let mut doc = Doc::default();
    doc.job = job().with_size(400.0, 300.0, 18.0);
    let shapes = (0..2).map(|i| crate::geom::Path::closed(crate::geom::rect([150.0 + i as f64 * (40.0 + gap), 150.0], 40.0, 40.0, 0.0)));
    let mut tp = toolpath(&[([10.0, 10.0, -1.0], false)]);
    tp.op.paths = shapes.collect();
    tp.op.tool.dia = 3.0;
    tp.op.cut_depth = 18.0;
    tp.op.side = toolpath::Side::Outside;
    tp.op.allowance = 0.0;
    tp.op.tabs = tabs;
    doc.toolpaths.push(tp);
    doc
}

fn said_of(doc: &Doc) -> Vec<(Level, String)> {
    check_pieces(doc, &shown(doc)).into_iter().map(|f| (f.level, f.text)).collect()
}

#[test]
fn pieces_cut_too_close_are_told() {
    // The two cuts take 6 mm: nothing is left of 5.5, and half a millimetre of 6.5.
    let none = said_of(&squares(5.5, false));
    assert!(none.iter().any(|(l, t)| *l == Level::Danger && t.contains("nothing will be left")), "{none:?}");
    let thin = said_of(&squares(6.5, false));
    assert!(thin.iter().any(|(l, t)| *l == Level::Danger && t.contains("only 0.5 mm")), "{thin:?}");
    // Two millimetres bend: worth a look. So does a thin strip when tabs hold the pieces.
    let bends = said_of(&squares(8.0, false));
    assert!(bends[0].0 == Level::Check && bends[0].1.contains("only 2"), "{bends:?}");
    let held = said_of(&squares(6.5, true));
    assert!(held.len() == 1 && held[0].0 == Level::Check, "{held:?}");
    // Far enough apart, there is nothing to say; nor of a cut that doesn't go through.
    assert!(said_of(&squares(20.0, false)).is_empty());
    let mut shallow = squares(5.5, false);
    shallow.toolpaths[0].op.cut_depth = 10.0;
    assert!(said_of(&shallow).is_empty());
}

#[test]
fn tabs_are_suggested_where_little_holds_a_piece() {
    let tabs = |doc: &Doc| said_of(doc).iter().any(|(l, t)| *l == Level::Check && t.contains("2 pieces have little to hold them"));
    // Beside each other with a strip that bends, but not well apart nor with tabs.
    assert!(tabs(&squares(10.0, false)) && !tabs(&squares(10.0, true)) && !tabs(&squares(20.0, false)));
    // By the edge of the material.
    let mut edge = squares(20.0, false);
    edge.job.set_height(175.0);
    assert!(tabs(&edge));
}

#[test]
fn calculating_pieces_too_close_says_so() {
    let mut work = Work { doc: squares(5.5, false), ..Default::default() };
    warn_of_pieces(&mut work, &[0]);
    let said = work.notices.message.unwrap();
    assert!(said.contains("too close") && said.contains("Tabs"), "{said}");
}

#[test]
fn a_fast_move_the_toolpath_does_not_make_is_caught_in_its_file() {
    let r = |p: [f64; 3]| Move { p, rapid: true, join: false };
    let f = |p: [f64; 3]| Move { p, rapid: false, join: false };
    let path =
        [r([0.0, 0.0, 20.0]), r([0.0, 0.0, 5.0]), f([0.0, 0.0, -2.0]), f([50.0, 0.0, -2.0]), f([50.0, 50.0, -2.0]), r([50.0, 50.0, 20.0])];
    let path = super::file_follows::Expected { cuts: path.to_vec(), lowest_fast: 5.0 };
    let file = "G21 G90\nG0 X0 Y0 Z20\nG0 Z5\nG1 Z-2 F100\nG1 X50\nG1 Y50\nG0 Z20\n";
    let read = crate::cam::gcodein::read(file);
    assert_eq!(super::file_follows::file_strays(&read, &path, 0.2).0, 0, "the file as written");
    // The trips home a machine file adds of its own, above the work, are not strays.
    let read = crate::cam::gcodein::read(&format!("G21 G90\nG0 Z40\nG0 X-10 Y-10\n{}G0 Z40\nG0 X0 Y0\n", &file[8..]));
    assert_eq!(super::file_follows::file_strays(&read, &path, 0.2).0, 0, "with trips home");
    // A line slipped in, as a name with a line break once could: a fast plunge into the work.
    let read = crate::cam::gcodein::read(&file.replace("G1 X50\n", "G1 X50\nG0 Z-40\nG0 Z-2\n"));
    let (count, at) = super::file_follows::file_strays(&read, &path, 0.2);
    assert!(count > 0, "the fast move down is caught");
    assert!((at[2] + 40.0).abs() < 1e-6, "{at:?}");
}
