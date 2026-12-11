//! Tests of PlanetCNC's machine files, as assets/posts/planetcnc.pp has them written.

use crate::cam::arcs::Step;
use crate::cam::postp::{render, PostDef, PostJob};
use crate::cam::toolpath::{blank_op, default_tools, generate, route_in_file, JobSize, Machine, Move, OpKind, PostPath, Tool};
use crate::geometry::geom::{circle, rect, Path};

/// The start and end of a file this machine runs as it is.
const SAMPLE_FILE: &str = "(sample_job)\r\n(Created: Wednesday June 03 2026 09:47 AM)\r\n(Material Size: X=940.000, Y=1180.000, Z=13.000)\r\n(Tools:)\r\n(1 = End Mill (0.125 inch))\r\n\r\nG21 G17 G40 G49 G90 G91.1 G94\r\n\r\nT1 M6 (End Mill (0.125 inch))\r\nG43 H1\r\nS17000.00 M3\r\n(Trous travessants)\r\nG00 X39.924 Y-14.510 Z15.000\r\nG00 Z2.000\r\nG01 Z-3.450 F300.0\r\nG02 X40.337 Y-14.922 I0.000 J-0.412 F800.0\r\nG02 X39.924 Y-15.335 I-0.412 J0.000\r\nG01 Y-9.607 F800.0\r\nG01 X87.321\r\nG00 Z15.000\r\nG00 X73.012 Y-14.922\r\nM5\r\nG49\r\nG53 G00 Z#<_tc_safeheight>\r\nM2\r\n";

/// The shapes a motion line may have, as `shape` gives them: its G word, then the letter of each word after it.
/// Every kind of line this machine is known to take.
const KNOWN_LINE_SHAPES: [&str; 17] = [
    "G00 X",
    "G00 Y",
    "G00 X Y",
    "G00 X Z",
    "G00 Z",
    "G00 X Y Z",
    "G01 Z F",
    "G01 X Y",
    "G01 X",
    "G01 Y",
    "G01 X Y F",
    "G01 X F",
    "G01 Y F",
    "G02 X Y I J",
    "G02 X Y I J F",
    "G03 X Y I J",
    "G03 X Y I J F",
];

fn tool() -> Tool {
    let mut t = default_tools().into_iter().find(|t| t.metric).unwrap();
    t.name = "End Mill (3 mm)".into();
    t.number = 1;
    t.dia = 3.0;
    t.pass_depth = 3.45;
    t.feed = 800.0;
    t.plunge = 300.0;
    t.rpm = 17000.0;
    t
}

fn machine() -> Machine {
    Machine::new(15.0, [0.0, 0.0, 20.0], 2.0)
}

/// The post processor file, by the name people's settings keep it under.
fn planetcnc() -> &'static PostDef {
    crate::cam::postp::library::library().iter().find(|d| d.name == "PlanetCNC (mm) (*.gcode)").expect("it comes with Burin")
}

/// What changes from one test to the next in how a file is written.
struct Choices {
    origin: [f64; 2],
    job_metric: bool,
    /// The distance arcs follow curves within, when there are arcs.
    arcs: Option<f64>,
}

fn job(arcs: Option<f64>) -> Choices {
    Choices { origin: [0.0, 0.0], job_metric: true, arcs }
}

/// The file for these whole toolpaths, put together the way the program does.
fn gcode(paths: &[PostPath], choices: &Choices) -> String {
    let home = machine().home();
    let routes: Vec<_> = paths.iter().map(|p| route_in_file(p.moves, p.steps, home, false, false)).collect();
    let paths: Vec<PostPath> =
        paths.iter().zip(&routes).map(|(p, (moves, steps))| PostPath { moves, steps: steps.as_deref(), ..*p }).collect();
    let job = PostJob {
        origin: choices.origin,
        z_shift: 0.0,
        scale: if choices.job_metric { 1.0 } else { 25.4 },
        metric: true,
        job_metric: choices.job_metric,
        blend: None,
        size: [300.0, 200.0, 13.0],
        home,
        safe_z: machine().safe_z(),
        file_name: "sample",
        notes: "",
        date: "2026-11-05".into(),
        time: "10:00".into(),
    };
    render(planetcnc(), &paths, &job, choices.arcs)
}

/// A tool kept in inches in a millimetre job is written with its rates in millimetres: the
/// same file as the tool in millimetres gives.
#[test]
fn a_tool_in_another_unit_than_the_job_is_written_in_the_jobs() {
    let (moves, t) = profile();
    let inch = t.in_units(false);
    assert!(!inch.metric && (inch.feed - 800.0 / 25.4).abs() < 1e-9);
    let written =
        |tool: &Tool| gcode(&[PostPath { name: "p", tool, moves: &moves, dwell: 0.0, steps: None, notes: "", slow: None }], &job(None));
    let text = written(&inch);
    assert!(text.contains("F800.0") && text.contains("F300.0"), "{}", &text[..400]);
    assert_eq!(text, written(&t));
}

#[test]
fn an_arc_that_goes_down_says_how_far() {
    let t = tool();
    let start = Move { p: [10.0, 0.0, -1.0], rapid: false, join: false };
    let steps = [
        Step::Straight(Move { p: [10.0, 0.0, 15.0], rapid: true, join: false }),
        Step::Straight(start),
        Step::Arc { end: [-10.0, 0.0, -2.0], centre: [0.0, 0.0], counter_clockwise: true },
        Step::Arc { end: [10.0, 0.0, -2.0], centre: [0.0, 0.0], counter_clockwise: true },
    ];
    let moves = [start];
    let path = PostPath { name: "Down", tool: &t, moves: &moves, dwell: 0.0, steps: Some(&steps), notes: "", slow: None };
    let text = gcode(&[path], &job(Some(0.012)));
    let arcs: Vec<&str> = text.lines().filter(|l| l.starts_with("G03")).collect();
    assert!(arcs[0].contains(" Z-2.000"), "{}", arcs[0]);
    assert!(!arcs[1].contains('Z'), "{}", arcs[1]);
}

fn profile() -> (Vec<Move>, Tool) {
    let t = tool();
    let o = blank_op(
        OpKind::Profile,
        "Contour externe".into(),
        t.clone(),
        6.9,
        vec![Path::closed(circle([100.0, 100.0], 40.0)), Path::closed(rect([220.0, 60.0], 50.0, 30.0, 0.0))],
    );
    let moves = generate(&o, machine(), &JobSize::new(300.0, 200.0, 13.0), None).unwrap();
    (moves, t)
}

/// Each motion line reduced to its letters: "G02 X1 Y2 I3 J4" is "G02 X Y I J".
fn shape(line: &str) -> String {
    line.split_whitespace().map(|w| if w.starts_with('G') { w.to_string() } else { w[..1].to_string() }).collect::<Vec<_>>().join(" ")
}

fn motion_lines(text: &str) -> Vec<&str> {
    text.lines().filter(|l| ["G00 ", "G01 ", "G02 ", "G03 "].iter().any(|g| l.starts_with(g))).collect()
}

#[test]
fn it_opens_and_closes_exactly_like_their_file() {
    let (moves, t) = profile();
    let text = gcode(
        &[PostPath { name: "Contour externe", tool: &t, moves: &moves, dwell: 0.0, steps: None, notes: "", slow: None }],
        &job(Some(0.012)),
    );
    let head = "(sample)\r\n(Created: 2026-11-05 10:00)\r\n(Material Size: X=300.000, Y=200.000, Z=13.000)\r\n(Tools:)\r\n(1 = End Mill (3 mm))\r\n\r\nG21 G17 G40 G49 G90 G91.1 G94\r\n\r\nT1 M6 (End Mill (3 mm))\r\nG43 H1\r\nS17000.00 M3\r\n(Contour externe)\r\n";
    assert!(text.starts_with(head), "{}", &text[..head.len().min(text.len())]);
    let tail = "\r\nM5\r\nG49\r\nG53 G00 Z#<_tc_safeheight>\r\nM2\r\n";
    assert!(text.ends_with(tail), "{}", &text[text.len() - 80..]);
    assert!(SAMPLE_FILE.ends_with(&tail[2..]), "the test's excerpt says the same");
    assert!(SAMPLE_FILE.contains("G21 G17 G40 G49 G90 G91.1 G94\r\n\r\nT1 M6"));
}

#[test]
fn every_line_has_a_known_shape() {
    let (moves, t) = profile();
    for arcs in [Some(0.012), None] {
        let text = gcode(&[PostPath { name: "p", tool: &t, moves: &moves, dwell: 0.0, steps: None, notes: "", slow: None }], &job(arcs));
        for line in motion_lines(&text) {
            assert!(KNOWN_LINE_SHAPES.contains(&shape(line).as_str()), "{line} has the shape {}", shape(line));
        }
    }
    for line in motion_lines(SAMPLE_FILE) {
        assert!(KNOWN_LINE_SHAPES.contains(&shape(line).as_str()), "{line}");
    }
}

#[test]
fn it_starts_over_the_first_cut_with_no_trip_to_home() {
    let (moves, t) = profile();
    let text = gcode(&[PostPath { name: "p", tool: &t, moves: &moves, dwell: 0.0, steps: None, notes: "", slow: None }], &job(None));
    let lines = motion_lines(&text);
    assert_eq!(shape(lines[0]), "G00 X Y Z", "{}", lines[0]);
    assert!(!lines[0].contains("X0.000 Y0.000"), "{}", lines[0]);
    assert!(lines[0].ends_with("Z15.000"), "{}", lines[0]);
    assert_eq!(lines[1], "G00 Z2.000");
    assert!(lines[2].starts_with("G01 Z"));
    assert!(lines[2].ends_with("F300.0"), "plunging: {}", lines[2]);
    assert_eq!(lines[lines.len() - 1], "G00 Z15.000", "it ends lifted, not back at home");
}

#[test]
fn the_feed_is_only_written_when_it_changes() {
    let (moves, t) = profile();
    let text = gcode(&[PostPath { name: "p", tool: &t, moves: &moves, dwell: 0.0, steps: None, notes: "", slow: None }], &job(Some(0.012)));
    let mut last = "";
    for line in motion_lines(&text) {
        if let Some(i) = line.find(" F") {
            let plunge = line.starts_with("G01 Z");
            assert!(plunge || &line[i..] != last, "{line}");
            last = &line[i..];
        }
    }
    assert!(text.contains("F800.0") && text.contains("F300.0"));
}

/// Follows the file as the machine would, and returns points along the way.
fn replay(text: &str) -> Vec<[f64; 3]> {
    let mut at = [0.0f64; 3];
    let mut out = Vec::new();
    for line in motion_lines(text) {
        let get = |c: char| line.split_whitespace().find_map(|w| w.strip_prefix(c).and_then(|v| v.parse::<f64>().ok()));
        let end = [get('X').unwrap_or(at[0]), get('Y').unwrap_or(at[1]), get('Z').unwrap_or(at[2])];
        if line.starts_with("G02") || line.starts_with("G03") {
            let (i, j) = (get('I').expect("a centre"), get('J').expect("a centre"));
            let c = [at[0] + i, at[1] + j];
            let r = i.hypot(j);
            assert!(((end[0] - c[0]).hypot(end[1] - c[1]) - r).abs() < 0.005, "{line}: both ends on the circle");
            let (a0, a1) = ((at[1] - c[1]).atan2(at[0] - c[0]), (end[1] - c[1]).atan2(end[0] - c[0]));
            let mut sweep = a1 - a0;
            if line.starts_with("G03") && sweep < 0.0 {
                sweep += std::f64::consts::TAU;
            }
            if line.starts_with("G02") && sweep > 0.0 {
                sweep -= std::f64::consts::TAU;
            }
            for s in 1..=24 {
                let t = a0 + sweep * s as f64 / 24.0;
                out.push([c[0] + r * t.cos(), c[1] + r * t.sin(), end[2]]);
            }
        } else {
            out.push(end);
        }
        at = end;
    }
    out
}

#[test]
fn a_file_with_arcs_cuts_the_same_path_as_one_without() {
    let (moves, t) = profile();
    let path = [PostPath { name: "p", tool: &t, moves: &moves, dwell: 0.0, steps: None, notes: "", slow: None }];
    let (with, plain) = (gcode(&path, &job(Some(0.012))), gcode(&path, &job(None)));
    assert!(with.lines().count() * 2 < plain.lines().count(), "{} vs {}", with.lines().count(), plain.lines().count());
    let segs: Vec<_> = moves.windows(2).filter(|w| !w[1].rapid).map(|w| (w[0].p, w[1].p)).collect();
    for p in replay(&with).iter().filter(|p| p[2] < 0.0).step_by(2) {
        let best = segs
            .iter()
            .filter(|(a, b)| (a[2] - p[2]).abs() < 0.01 && (b[2] - p[2]).abs() < 0.01)
            .map(|(a, b)| crate::geometry::geom::dist2_seg([p[0], p[1]], [a[0], a[1]], [b[0], b[1]]))
            .fold(f64::MAX, f64::min)
            .sqrt();
        assert!(best < 0.1, "{p:?} strays by {best}");
    }
}

#[test]
fn a_change_of_tool_stops_and_restates_everything() {
    let (moves, t) = profile();
    let mut second = t.clone();
    second.name = "V-Bit".into();
    second.number = 4;
    second.rpm = 12000.0;
    let text = gcode(
        &[
            PostPath { name: "a", tool: &t, moves: &moves, dwell: 0.0, steps: None, notes: "", slow: None },
            PostPath { name: "b", tool: &t, moves: &moves, dwell: 0.0, steps: None, notes: "", slow: None },
            PostPath { name: "c", tool: &second, moves: &moves, dwell: 0.0, steps: None, notes: "", slow: None },
        ],
        &job(None),
    );
    assert!(text.contains("(1 = End Mill (3 mm))\r\n(4 = V-Bit)\r\n"), "both in the list");
    assert_eq!(text.matches(" M6 ").count(), 2, "only when the tool really changes");
    assert!(text.contains("M5\r\nG49\r\nT4 M6 (V-Bit)\r\nG43 H4\r\nS12000.00 M3\r\n(c)\r\n"), "{text}");
    let after = &text[text.find("T4 M6").unwrap()..];
    let first = motion_lines(after)[0];
    assert_eq!(shape(first), "G00 X Y Z", "nothing is assumed after a change: {first}");
}

#[test]
fn tools_without_a_number_take_their_place_in_the_list() {
    let (moves, mut t) = profile();
    t.number = 0;
    let text = gcode(&[PostPath { name: "a", tool: &t, moves: &moves, dwell: 0.0, steps: None, notes: "", slow: None }], &job(None));
    assert!(text.contains("T1 M6 "), "{text}");
}

#[test]
fn inches_become_millimetres_and_the_origin_is_respected() {
    let (moves, t) = profile();
    let inch: Vec<Move> =
        moves.iter().map(|m| Move { p: [m.p[0] / 25.4, m.p[1] / 25.4, m.p[2] / 25.4], rapid: m.rapid, join: m.join }).collect();
    let tool_in = t.in_units(false);
    let inches = Choices { job_metric: false, ..job(Some(0.0005)) };
    let a =
        replay(&gcode(&[PostPath { name: "p", tool: &tool_in, moves: &inch, dwell: 0.0, steps: None, notes: "", slow: None }], &inches));
    let b = gcode(&[PostPath { name: "p", tool: &tool_in, moves: &inch, dwell: 0.0, steps: None, notes: "", slow: None }], &inches);
    assert!(b.contains("F800.0") && b.contains("F300.0"), "{}", &b[..400]);
    assert!(a.iter().map(|p| p[0]).fold(0.0, f64::max) > 200.0, "millimetres");
    let moved = Choices { origin: [100.0, 100.0], ..job(None) };
    let text = gcode(&[PostPath { name: "p", tool: &t, moves: &moves, dwell: 0.0, steps: None, notes: "", slow: None }], &moved);
    let lowest = replay(&text).iter().map(|p| p[0]).fold(f64::MAX, f64::min);
    assert!(lowest < 0.0, "X now counts from the origin: {lowest}");
}

#[test]
fn numbers_never_read_minus_zero_and_accents_become_one_byte() {
    let t = tool();
    let moves = [Move { p: [0.0, 0.0, 15.0], rapid: true, join: false }, Move { p: [-0.0001, -1.5, 15.0], rapid: true, join: false }];
    let text = gcode(&[PostPath { name: "p", tool: &t, moves: &moves, dwell: 0.0, steps: None, notes: "", slow: None }], &job(None));
    assert!(text.contains("G00 X0.000 Y-1.500 Z15.000\r\n"), "{text}");
    let bytes = planetcnc().file_bytes("poign\u{e9}es \u{20ac}".into());
    assert_eq!(bytes, [b'p', b'o', b'i', b'g', b'n', 0xE9, b'e', b's', b' ', b'?']);
}

#[test]
fn a_drilled_hole_pauses_at_the_bottom_and_each_plunge_says_its_speed() {
    let t = tool();
    let up = |x: f64, z: f64| Move { p: [x, 5.0, z], rapid: true, join: false };
    let down = |x: f64, z: f64| Move { p: [x, 5.0, z], rapid: false, join: false };
    let moves = [up(0.0, 15.0), up(10.0, 2.0), down(10.0, -3.0), up(10.0, 2.0), down(10.0, -6.0), up(10.0, 2.0)];
    let text = gcode(&[PostPath { name: "p", tool: &t, moves: &moves, dwell: 0.5, steps: None, notes: "", slow: None }], &job(None));
    let hole =
        "G00 X10.000 Y5.000 Z2.000\r\nG01 Z-3.000 F300.0\r\nG04 P0.50\r\nG00 Z2.000\r\nG01 Z-6.000 F300.0\r\nG04 P0.50\r\nG00 Z2.000\r\n";
    assert!(text.contains(hole), "{text}");
}
