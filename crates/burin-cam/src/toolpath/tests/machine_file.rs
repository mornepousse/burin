//! Tests of the text of the machine file: units, origin, arcs, going home, tool changes, names.

use super::*;
use burin_geometry::geom::{circle, rect};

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
            .map(|(a, b)| burin_geometry::geom::dist2_seg([p[0], p[1]], [a[0], a[1]], [b[0], b[1]]))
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
fn a_copy_of_the_same_cutter_makes_no_stop_in_plain_gcode() {
    let a = default_tools()[0].clone();
    let mut copy = a.clone();
    copy.name = "Copy".into();
    copy.feed = a.feed / 2.0;
    copy.rpm = a.rpm + 2000.0;
    let m = vec![Move { p: [0.0, 0.0, 5.0], rapid: true, join: false }, Move { p: [1.0, 0.0, -1.0], rapid: false, join: false }];
    let paths = [
        PostPath { name: "One", tool: &a, moves: &m, dwell: 0.0, steps: None, notes: "", slow: None },
        PostPath { name: "Two", tool: &copy, moves: &m, dwell: 0.0, steps: None, notes: "", slow: None },
    ];
    let settings = PostSettings {
        inches: false,
        job_metric: true,
        origin: [0.0, 0.0],
        z_shift: 0.0,
        scale: 1.0,
        arcs: None,
        blend: None,
        home: [0.0, 0.0, 10.0],
        spin_up: 2.0,
    };
    let text = gcode(&paths, &settings);
    assert_eq!(text.lines().filter(|l| l.starts_with("M0 ")).count(), 1, "one stop, for the first tool:\n{text}");
    assert!(text.contains(&format!("S{:.0} M3\nG4 P2.00", copy.rpm)), "the new speed, and time to reach it:\n{text}");
}
