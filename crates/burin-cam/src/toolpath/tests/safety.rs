//! Tests of what every toolpath must hold to: heights, the checker of faults, what is refused, the invented jobs.

use super::*;
use burin_geometry::geom::rect;

#[test]
fn empty_selection_is_explained() {
    assert!(generate(&op(OpKind::Profile, vec![]), M, &SHEET, None).unwrap_err().contains("Select"));
    let open = op(OpKind::Pocket, vec![Path::open(vec![[0.0, 0.0], [1.0, 1.0]])]);
    assert!(generate(&open, M, &SHEET, None).unwrap_err().contains("closed"));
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

// ----- What is refused, and the smaller toolpaths' other ways -----

#[test]
fn settings_nothing_could_be_cut_with_are_refused() {
    let good = || op(OpKind::Profile, vec![Path::closed(rect([5.0, 5.0], 2.0, 2.0, 0.0))]);
    let refused = |change: &dyn Fn(&mut Op)| {
        let mut o = good();
        change(&mut o);
        generate(&o, M, &SHEET, None).unwrap_err()
    };
    assert!(generate(&good(), M, &SHEET, None).is_ok());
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
    assert!(generate(&good, M, &SHEET, None).is_ok());
    assert!(M.height_faults().is_empty());
    // Home level with the clearance height is fine.
    let level = M.with_home([0.0, 0.0, M.safe_z()]);
    assert!(generate(&good, level, &SHEET, None).is_ok());
    let refused = |m: Machine| generate(&good, m, &SHEET, None).unwrap_err();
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
        std::thread::spawn(move || tell.send(generate(&o, M, &SHEET, None).map(|moves| moves.len())));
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

// ----- The invented jobs of tests/reference/, checked for what every toolpath must hold to -----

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

/// A project whose heights would drag the tool through the material still opens, so that the
/// person can see and mend them: reading takes any numbers, `height_faults` tells what is wrong,
/// and no toolpath is made meanwhile. Written back, it is the same text to the letter.
#[test]
fn a_machine_with_unsafe_heights_is_still_read_and_tells_its_faults() {
    let saved = r#"{"safe_z":0.0,"home":[0.0,0.0,-1.0],"plunge_gap":2.0,"gap_above":0.0,"gap_below":null}"#;
    let m: Machine = serde_json::from_str(saved).unwrap();
    assert_eq!(m.height_faults(), vec![HeightFault::ClearanceInMaterial, HeightFault::HomeBelowClearance]);
    let good = op(OpKind::Profile, vec![Path::closed(rect([5.0, 5.0], 2.0, 2.0, 0.0))]);
    assert!(generate(&good, m, &SHEET, None).unwrap_err().contains("clearance height is at or below"));
    assert_eq!(serde_json::to_string(&m).unwrap(), saved);
    // Mended through the only way there is to change one, it cuts.
    let mended = m.with_safe_z(5.0).with_home([0.0, 0.0, 20.0]);
    assert!(mended.height_faults().is_empty() && generate(&good, mended, &SHEET, None).is_ok());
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
