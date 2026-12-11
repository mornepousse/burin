//! Groups of toolpaths: making them, their order, the optimised route.

use super::*;

/// The person's request: toolpath groups. The visible toolpaths go in a group, listed under it;
/// one can be moved out and back, the group renamed, folded, taken apart or deleted.
#[test]
fn toolpaths_can_be_grouped() {
    let mut h = job_with_square([1.0, 1.0]);
    two_parts_in_two_toolpaths(&mut h);
    // A third toolpath, hidden, stays out of the group.
    let mut third = h.state().work.doc.toolpaths[0].clone();
    third.op.name = "Drill".into();
    third.visible = false;
    h.state_mut().work.doc.toolpaths.insert(1, third);
    h.state_mut().layout.persona = crate::ui::app::Persona::Machining;
    h.state_mut().machining.right_open = true;
    h.state_mut().machining.right = RightMode::List;
    h.run();
    click(&mut h, "Group the visible toolpaths");
    let names =
        |h: &Harness<'static, App>| h.state().work.doc.toolpaths.iter().map(|t| (t.op.name.clone(), t.group.clone())).collect::<Vec<_>>();
    let g = Some("Group 1".to_string());
    // Kept together, where the first one was.
    assert_eq!(names(&h), [("Holes".into(), g.clone()), ("Outlines".into(), g.clone()), ("Drill".into(), None)]);
    h.get_by_label("Group 1");
    // Folded: its toolpaths leave the list.
    h.get_by_label("Holes");
    click(&mut h, "Group 1");
    assert!(h.query_by_label("Holes").is_none());
    click(&mut h, "Group 1");
    h.get_by_label("Holes");
    // The drill goes in the group, at its end; then out again, after it.
    h.state_mut().put_in_group(2, g.clone());
    assert_eq!(names(&h)[2], ("Drill".into(), g.clone()));
    h.state_mut().take_out_of_group(0);
    assert_eq!(names(&h), [("Outlines".into(), g.clone()), ("Drill".into(), g.clone()), ("Holes".into(), None)]);
    // Hiding the group hides its toolpaths.
    h.run();
    h.state_mut().rename_toolpath_group("Group 1", "Cuts");
    h.run();
    h.get_by_label("Cuts");
    assert!(h.state().work.doc.toolpaths[..2].iter().all(|t| t.group.as_deref() == Some("Cuts")));
    // Saved and read back, the group stays.
    let text = serde_json::to_string(&h.state().work.doc).unwrap();
    let back: crate::project::Doc = serde_json::from_str(&text).unwrap();
    assert_eq!(back.toolpaths[0].group.as_deref(), Some("Cuts"));
    // Ungrouped, then grouped again and deleted with its toolpaths.
    h.state_mut().ungroup_toolpaths("Cuts");
    assert!(h.state().work.doc.toolpaths.iter().all(|t| t.group.is_none()));
    h.state_mut().put_in_group(0, None);
    let name = h.state().work.doc.toolpaths.iter().find_map(|t| t.group.clone()).unwrap();
    h.state_mut().delete_toolpath_group(&name);
    assert_eq!(h.state().work.doc.toolpaths.len(), 2);
}

/// The person's request: a toolpath group can optimise its order. In the machine file all its
/// drillings go together, always to the nearest hole next, then all its profiles the same way.
#[test]
fn an_optimised_group_takes_the_nearest_cut_across_its_toolpaths() {
    let mut h = job_with_square([5.0, 5.0]);
    let tool = crate::cam::toolpath::default_tools()[0].clone();
    let holes = |xs: &[f64]| {
        let mut m = vec![Move { p: [0.0, 0.0, 0.8], rapid: true, join: false }];
        for x in xs {
            m.push(Move { p: [*x, 1.0, 0.2], rapid: true, join: false });
            m.push(Move { p: [*x, 1.0, -0.2], rapid: false, join: false });
            m.push(Move { p: [*x, 1.0, 0.8], rapid: true, join: false });
        }
        std::sync::Arc::new(m)
    };
    let tp = |name: &str, kind: OpKind, xs: &[f64]| {
        let mut op = crate::cam::toolpath::blank_op(kind, name.into(), tool.clone(), 0.5, Vec::new());
        op.merged = true;
        let moves = holes(xs);
        crate::project::Toolpath {
            group: Some("Parts".into()),
            op,
            visible: true,
            color: [0, 0, 0],
            moves: moves.clone(),
            kept_moves: Some(moves),
            kept_steps: None,
            face: 0,
            sheet: 0,
        }
    };
    h.state_mut().work.doc.toolpaths =
        vec![tp("Drill A", OpKind::Drill, &[1.0, 9.0]), tp("Drill B", OpKind::Drill, &[2.0, 8.0]), tp("Outline", OpKind::Profile, &[5.0])]
            .into();
    let entries = |list: &[crate::project::Toolpath]| -> Vec<Vec<f64>> {
        list.iter().map(|t| t.moves.windows(2).filter(|w| w[0].rapid && !w[1].rapid).map(|w| w[1].p[0]).collect()).collect()
    };
    let chosen: Vec<crate::project::Toolpath> = h.state().work.doc.toolpaths.to_vec();
    let refs: Vec<&crate::project::Toolpath> = chosen.iter().collect();
    assert!(h.state().optimized_for_output(&refs).is_none(), "not asked for");
    h.state_mut().set_group_optimized("Parts", true);
    let out = h.state().optimized_for_output(&refs).unwrap();
    // The drillings and the outline as one (the same cutter), nearest first from home.
    // All three share the cutter: one run, nearest hole first, the outline's spot on the way.
    assert_eq!(entries(&out), [vec![1.0, 2.0, 5.0, 8.0, 9.0]]);
    assert_eq!(out[0].op.name, format!("Parts - {}", h.state().work.doc.toolpaths[0].op.tool.name));
    // Every cutting move is still there.
    let cutting = |l: &[crate::project::Toolpath]| l.iter().map(|t| t.moves.iter().filter(|m| !m.rapid).count()).sum::<usize>();
    assert_eq!(cutting(&out), cutting(&chosen));
    // The machine file follows that order.
    let text = h.state().gcode_text(None).unwrap();
    let xs: Vec<f64> = text
        .lines()
        .filter(|l| l.contains("Z-0.2"))
        .filter_map(|l| {
            let before = text.lines().take_while(|k| *k != l).filter(|k| k.contains('X')).last()?;
            before.split_whitespace().find_map(|t| t.strip_prefix('X')).and_then(|v| v.parse().ok())
        })
        .collect();
    assert_eq!(xs, [1.0, 2.0, 5.0, 8.0, 9.0], "{text}");
    // Renamed, the group stays optimised; ungrouped, it doesn't.
    h.state_mut().rename_toolpath_group("Parts", "Batch");
    assert!(h.state().work.doc.toolpath_groups().is_optimized("Batch") && !h.state().work.doc.toolpath_groups().is_optimized("Parts"));
    h.state_mut().ungroup_toolpaths("Batch");
    assert!(h.state().work.doc.optimized_groups.is_empty());
}

/// The person's report: the group optimisation worked badly. Each part's cuts stay together in
/// their order (a pass then the deeper one), and only the parts are put nearest first.
#[test]
fn an_optimised_group_keeps_each_parts_passes_in_order() {
    let mut h = job_with_square([5.0, 5.0]);
    let tool = crate::cam::toolpath::default_tools()[0].clone();
    // Two squares cut in two passes each, the far one listed first.
    let square = |x: f64, z: f64| -> Vec<Move> {
        let mut m = vec![Move { p: [x, 1.0, 0.2], rapid: true, join: false }, Move { p: [x, 1.0, z], rapid: false, join: false }];
        for p in [[x + 1.0, 1.0], [x + 1.0, 2.0], [x, 2.0], [x, 1.0]] {
            m.push(Move { p: [p[0], p[1], z], rapid: false, join: false });
        }
        m.push(Move { p: [x, 1.0, 0.8], rapid: true, join: false });
        m
    };
    let mut moves = vec![Move { p: [0.0, 0.0, 0.8], rapid: true, join: false }];
    for x in [8.0, 2.0] {
        moves.extend(square(x, -0.1));
        moves.extend(square(x, -0.2));
    }
    let moves = std::sync::Arc::new(moves);
    let mut op = crate::cam::toolpath::blank_op(OpKind::Pocket, "Pockets".into(), tool, 0.2, Vec::new());
    op.merged = true;
    h.state_mut().work.doc.toolpaths = vec![crate::project::Toolpath {
        group: Some("G".into()),
        op,
        visible: true,
        color: [0, 0, 0],
        moves: moves.clone(),
        kept_moves: Some(moves),
        kept_steps: None,
        face: 0,
        sheet: 0,
    }]
    .into();
    h.state_mut().set_group_optimized("G", true);
    let chosen = h.state().work.doc.toolpaths.clone();
    let refs: Vec<&crate::project::Toolpath> = chosen.iter().collect();
    let out = h.state().optimized_for_output(&refs).unwrap();
    let plunges: Vec<[f64; 2]> = out[0]
        .moves
        .windows(2)
        .filter(|w| w[0].p[2] > w[1].p[2] && !w[1].rapid && w[1].p[2] < 0.0)
        .map(|w| [w[1].p[0], w[1].p[2]])
        .collect();
    // The near square first, its shallow pass then its deep one; then the far square the same way.
    assert_eq!(plunges, [[2.0, -0.1], [2.0, -0.2], [8.0, -0.1], [8.0, -0.2]], "{:?}", out[0].moves);
}

/// The person's report: after a hole at one end of a slot, the tool crossed the whole part to start
/// the slot at its other end. Each cut starts where that shortens the way, unless its start was chosen.
#[test]
fn an_optimised_group_starts_each_cut_on_the_near_side() {
    use crate::cam::toolpath::{blank_op, cuts_of, default_tools, generate, JobSize, Machine, Side, StartAt};
    use crate::geom::{rect, Path};
    let mut h = job_with_square([5.0, 5.0]);
    let tool = default_tools()[0].clone();
    // The slot's outline is drawn from its far end.
    let mut outline = rect([5.0, 5.0], 8.0, 1.0, 0.0);
    outline.rotate_left(2);
    assert!(outline[0][0] > 5.0);
    let made = |name: &str, start: StartAt, paths: Vec<Path>| {
        let mut op = blank_op(OpKind::Profile, name.into(), tool.clone(), 0.1, paths);
        (op.side, op.start_at) = (Side::On, start);
        let moves = generate(&op, Machine::new(0.2, [0.0, 0.0, 0.8], 0.2), &JobSize::new(10.0, 10.0, 0.5), None).unwrap();
        crate::project::Toolpath {
            group: Some("G".into()),
            op,
            visible: true,
            color: [0, 0, 0],
            moves: std::sync::Arc::new(moves),
            kept_moves: None,
            kept_steps: None,
            face: 0,
            sheet: 0,
        }
    };
    let hole = made("Hole", StartAt::Keep, vec![Path::closed(rect([0.5, 5.0], 0.2, 0.2, 0.0))]);
    let chosen = made("Slot", StartAt::Keep, vec![Path::closed(outline.clone())]);
    let mut free = made("Slot", StartAt::Keep, vec![Path::closed(outline)]);
    free.op.start_at = StartAt::Optimize;
    for (slot, near) in [(free, true), (chosen, false)] {
        h.state_mut().work.doc.toolpaths = vec![hole.clone(), slot].into();
        h.state_mut().set_group_optimized("G", true);
        let list = h.state().work.doc.toolpaths.clone();
        let out = h.state().optimized_for_output(&list.iter().collect::<Vec<_>>()).unwrap();
        let slot = cuts_of(&out[0].moves, 0).into_iter().find(|c| c.moves.iter().any(|m| m.p[0] > 8.0)).unwrap();
        assert_eq!(slot.moves[0].p[0] < 5.0, near, "{:?}", slot.moves);
    }
}

/// The person's request: toolpaths move in the list by dragging, into and out of groups; the
/// drawing constraints show or hide from the view's toolbar; a click on a dimension opens it.
#[test]
fn toolpaths_are_dragged_in_the_list_and_constraints_toggle() {
    let mut h = job_with_square([1.0, 1.0]);
    two_parts_in_two_toolpaths(&mut h);
    let mut third = h.state().work.doc.toolpaths[0].clone();
    third.op.name = "Drill".into();
    h.state_mut().work.doc.toolpaths.push(third);
    h.state_mut().layout.persona = crate::ui::app::Persona::Machining;
    h.state_mut().machining.right_open = true;
    h.state_mut().machining.right = RightMode::List;
    h.run();
    let names =
        |h: &Harness<'static, App>| h.state().work.doc.toolpaths.iter().map(|t| (t.op.name.clone(), t.group.clone())).collect::<Vec<_>>();
    // Drill dragged above Holes.
    let from = h.get_by_label("Drill").rect().center();
    let holes = h.get_by_label("Holes").rect();
    drag(&mut h, from, egui::pos2(holes.center().x, holes.top() + 2.0));
    assert_eq!(names(&h).iter().map(|n| n.0.as_str()).collect::<Vec<_>>(), ["Drill", "Holes", "Outlines"]);
    // Holes and Outlines in a group; Drill dropped on the group's line goes in it, at its end.
    h.state_mut().put_in_group(1, Some("G".into()));
    h.state_mut().put_in_group(2, Some("G".into()));
    h.run();
    let from = h.get_by_label("Drill").rect().center();
    let line = h.get_by_label("G").rect().center();
    drag(&mut h, from, line);
    assert_eq!(names(&h), [("Holes".into(), Some("G".into())), ("Outlines".into(), Some("G".into())), ("Drill".into(), Some("G".into()))]);
    // Dragged under the list, it leaves the group, last.
    let from = h.get_by_label("Holes").rect().center();
    let below = h.get_by_label("Drill").rect().center() + vec2(0.0, 60.0);
    drag(&mut h, from, below);
    assert_eq!(names(&h)[2], ("Holes".into(), None));
    // The constraints' button, above the drawing.
    h.state_mut().layout.persona = crate::ui::app::Persona::Design;
    h.state_mut().layout.left_tab = crate::ui::app::LeftTab::Drawing;
    h.run();
    assert!(h.state().drawing.rules.shown);
    click(&mut h, "Show the drawing constraints");
    assert!(!h.state().drawing.rules.shown);
}

/// The optimised order shows in the carve preview and in the machining time, not only in the file.
#[test]
fn the_optimised_order_is_carved_and_timed() {
    let mut h = job_with_square([5.0, 5.0]);
    let tool = crate::cam::toolpath::default_tools()[0].clone();
    let holes = |xs: &[f64]| {
        let mut m = vec![Move { p: [0.0, 0.0, 0.8], rapid: true, join: false }];
        for x in xs {
            m.push(Move { p: [*x, 1.0, 0.2], rapid: true, join: false });
            m.push(Move { p: [*x, 1.0, -0.2], rapid: false, join: false });
            m.push(Move { p: [*x, 1.0, 0.8], rapid: true, join: false });
        }
        std::sync::Arc::new(m)
    };
    let tp = |name: &str, xs: &[f64]| {
        let mut op = crate::cam::toolpath::blank_op(OpKind::Drill, name.into(), tool.clone(), 0.5, Vec::new());
        op.merged = true;
        let moves = holes(xs);
        crate::project::Toolpath {
            group: Some("Parts".into()),
            op,
            visible: true,
            color: [0, 0, 0],
            moves: moves.clone(),
            kept_moves: Some(moves),
            kept_steps: None,
            face: 0,
            sheet: 0,
        }
    };
    // Holes far enough apart for the travel to count.
    h.state_mut().work.doc.toolpaths = vec![tp("Drill A", &[100.0, 900.0]), tp("Drill B", &[200.0, 800.0])].into();
    // Each joined the way Burin joins a toolpath's cuts, as real toolpaths are.
    let machine = h.state().work.doc.machine_on_job();
    for t in h.state_mut().work.doc.toolpaths.iter_mut() {
        let joined = std::sync::Arc::new(crate::cam::toolpath::merged_moves(
            &[t.moves.as_slice()],
            Default::default(),
            true,
            machine,
            t.op.tool.metric,
        ));
        t.moves = joined.clone();
        t.kept_moves = Some(joined);
    }
    h.state_mut().set_group_optimized("Parts", true);
    // The preview carves the two drillings as one, in the file's order.
    h.state_mut().preview(vec![0, 1]);
    assert_eq!(h.state().model3d.view.carve.anim.staged.len(), 1);
    assert_eq!(h.state().queued(0).map(|t| t.op.name.as_str()), Some("Parts - Drilling"));
    assert_eq!(h.state().model3d.view.carve.anim.staged[0].0, 0, "coloured as the first toolpath of the group");
    h.state_mut().finish_preview();
    assert!(!h.state().model3d.view.carve.anim.playing);
    // The machining time gives the shorter order too.
    let rapid = crate::cam::toolpath::RAPID_RATE_MM;
    let list = h.state().work.doc.toolpaths.clone();
    let refs: Vec<&crate::project::Toolpath> = list.iter().collect();
    let plain: f64 = list.iter().map(|t| h.state().toolpath_seconds(t, rapid)).sum();
    let optimised: f64 = h.state().optimized_for_output(&refs).unwrap().iter().map(|t| h.state().toolpath_seconds(t, rapid)).sum();
    assert!(optimised < plain, "{optimised} < {plain}");
    h.state_mut().machining.time_open = true;
    h.run();
    h.get_by_label_contains("saved by the optimised groups");
    // Without optimised groups nothing is staged.
    h.state_mut().set_group_optimized("Parts", false);
    h.state_mut().preview(vec![0, 1]);
    assert!(h.state().model3d.view.carve.anim.staged.is_empty());
}

/// The person's report: the group optimisation wasn't good enough. Now a group works tool by tool
/// and, with each tool, part by part: a part's pocket passes then its outline (as listed), then the
/// nearest part, even when the pocket and the outline are separate toolpaths of different kinds.
#[test]
fn an_optimised_group_works_part_by_part_with_each_tool() {
    let mut h = job_with_square([5.0, 5.0]);
    let mill = crate::cam::toolpath::default_tools()[0].clone();
    let mut drill = mill.clone();
    drill.name = "Drill bit".into();
    drill.dia = mill.dia * 0.5;
    let square = |x: f64, size: f64, z: f64| -> Vec<Move> {
        let mut m = vec![Move { p: [x, 100.0, 5.0], rapid: true, join: false }, Move { p: [x, 100.0, z], rapid: false, join: false }];
        for p in [[x + size, 100.0], [x + size, 100.0 + size], [x, 100.0 + size], [x, 100.0]] {
            m.push(Move { p: [p[0], p[1], z], rapid: false, join: false });
        }
        m.push(Move { p: [x, 100.0, 5.0], rapid: true, join: false });
        m
    };
    let home = Move { p: [0.0, 0.0, 10.0], rapid: true, join: false };
    let path = |parts: Vec<Vec<Move>>| {
        let mut m = vec![home];
        m.extend(parts.into_iter().flatten());
        std::sync::Arc::new(m)
    };
    // Three parts along X, listed far first: pockets (two passes) inside outlines.
    let xs = [600.0, 100.0, 350.0];
    let pockets = path(xs.iter().flat_map(|x| vec![square(x + 10.0, 30.0, -2.0), square(x + 10.0, 30.0, -4.0)]).collect());
    let outlines = path(xs.iter().map(|x| square(*x, 50.0, -6.0)).collect());
    let holes = path(
        xs.iter()
            .map(|x| {
                vec![
                    Move { p: [x + 45.0, 145.0, 5.0], rapid: true, join: false },
                    Move { p: [x + 45.0, 145.0, -6.0], rapid: false, join: false },
                    Move { p: [x + 45.0, 145.0, 5.0], rapid: true, join: false },
                ]
            })
            .collect(),
    );
    let tp = |name: &str, kind: OpKind, tool: &crate::cam::toolpath::Tool, moves: std::sync::Arc<Vec<Move>>| {
        let mut op = crate::cam::toolpath::blank_op(kind, name.into(), tool.clone(), 6.0, Vec::new());
        op.merged = true;
        crate::project::Toolpath {
            group: Some("Batch".into()),
            op,
            visible: true,
            color: [0, 0, 0],
            moves: moves.clone(),
            kept_moves: Some(moves),
            kept_steps: None,
            face: 0,
            sheet: 0,
        }
    };
    h.state_mut().work.doc.toolpaths = vec![
        tp("Holes", OpKind::Drill, &drill, holes),
        tp("Pockets", OpKind::Pocket, &mill, pockets),
        tp("Outlines", OpKind::Profile, &mill, outlines),
    ]
    .into();
    h.state_mut().set_group_optimized("Batch", true);
    let chosen = h.state().work.doc.toolpaths.clone();
    let refs: Vec<&crate::project::Toolpath> = chosen.iter().collect();
    let out = h.state().optimized_for_output(&refs).unwrap();
    // One toolpath per tool: the drill first (listed first), then the end mill's pockets and outlines.
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].op.name, "Holes");
    assert_eq!(out[1].op.name, format!("Batch - {}", mill.name));
    let plunges = |t: &crate::project::Toolpath| -> Vec<(f64, f64)> {
        t.moves
            .windows(2)
            .filter(|w| !w[1].rapid && w[1].p[2] < w[0].p[2] && (w[1].p[0] - w[0].p[0]).abs() < 1e-9)
            .map(|w| (w[1].p[0], w[1].p[2]))
            .collect()
    };
    // The holes nearest first, from home.
    assert_eq!(plunges(&out[0]), [(145.0, -6.0), (395.0, -6.0), (645.0, -6.0)]);
    // The drill ended at the far part: the mill starts there and comes back, part by part,
    // each pocket's two passes then its outline.
    assert_eq!(
        plunges(&out[1]),
        [
            (610.0, -2.0),
            (610.0, -4.0),
            (600.0, -6.0),
            (360.0, -2.0),
            (360.0, -4.0),
            (350.0, -6.0),
            (110.0, -2.0),
            (110.0, -4.0),
            (100.0, -6.0)
        ]
    );
    // Every cutting move is still there (going from a pass down to the next adds a short one).
    let cutting = |l: &[crate::project::Toolpath]| l.iter().map(|t| t.moves.iter().filter(|m| !m.rapid).count()).sum::<usize>();
    assert!(cutting(&out) >= cutting(&chosen));
}

#[test]
fn the_route_between_parts_is_short() {
    // Places on a ring, given in a muddled order: the route found goes round, not back and forth.
    let n = 24;
    let spots: Vec<[f64; 2]> = (0..n)
        .map(|k| {
            let a = (k * 7 % n) as f64 / n as f64 * std::f64::consts::TAU;
            [100.0 + 50.0 * a.cos(), 100.0 + 50.0 * a.sin()]
        })
        .collect();
    let order = crate::project::toolpaths::route(&spots, &spots, [150.0, 100.0]);
    let mut seen = order.clone();
    seen.sort_unstable();
    assert_eq!(seen, (0..n).collect::<Vec<_>>());
    let length: f64 = std::iter::once([150.0, 100.0])
        .chain(order.iter().map(|k| spots[*k]))
        .collect::<Vec<_>>()
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum();
    let ring = 2.0 * std::f64::consts::PI * 50.0;
    assert!(length < ring * 1.02, "{length} vs once round {ring}");
}

/// The person's request: toolpaths with different tools can't be grouped.
#[test]
fn only_toolpaths_with_the_same_tool_make_a_group() {
    let mut h = job_with_square([1.0, 1.0]);
    two_parts_in_two_toolpaths(&mut h);
    // A third toolpath with another cutter.
    let mut other = h.state().work.doc.toolpaths[0].clone();
    other.op.name = "V-carve".into();
    other.op.tool.dia *= 2.0;
    other.op.tool.name = "Wide bit".into();
    h.state_mut().work.doc.toolpaths.push(other);
    h.state_mut().layout.persona = crate::ui::app::Persona::Machining;
    h.state_mut().machining.right_open = true;
    h.state_mut().machining.right = RightMode::List;
    h.run();
    // The visible toolpaths use two tools: the group button is off, and grouping says why.
    assert!(!h.state().work.doc.toolpath_groups().visible_share_a_tool());
    h.state_mut().group_visible_toolpaths();
    assert!(h.state().work.doc.toolpaths.iter().all(|t| t.group.is_none()));
    assert!(h.state().work.notices.message.as_deref().is_some_and(|m| m.contains("Wide bit")));
    h.state_mut().work.notices.message = None;
    // With the other one hidden they group.
    h.state_mut().work.doc.toolpaths[2].visible = false;
    h.state_mut().group_visible_toolpaths();
    let g = h.state().work.doc.toolpaths[0].group.clone().expect("grouped");
    // The other tool's toolpath can't go in: not from its menu, not dropped on the group, not
    // dropped among its toolpaths.
    let other = h.state().work.doc.toolpaths.iter().position(|t| t.op.name == "V-carve").unwrap();
    assert!(!h.state().work.doc.toolpath_groups().fits(other, &g));
    h.state_mut().put_in_group(other, Some(g.clone()));
    h.state_mut().drop_toolpath(other, crate::ui::toolpaths::tpgroups::TpDrop::Group(g.clone()));
    h.state_mut().drop_toolpath(other, crate::ui::toolpaths::tpgroups::TpDrop::Row { target: 0, after: true });
    let other = h.state().work.doc.toolpaths.iter().position(|t| t.op.name == "V-carve").unwrap();
    assert!(h.state().work.doc.toolpaths[other].group.is_none());
    assert!(h.state().work.notices.status.contains("same tool only"), "{}", h.state().work.notices.status);
    // Its own group, then renamed as the first group: refused too.
    h.state_mut().put_in_group(other, None);
    let own = h.state().work.doc.toolpaths.iter().find(|t| t.op.name == "V-carve").unwrap().group.clone().unwrap();
    h.state_mut().rename_toolpath_group(&own, &g);
    assert_eq!(h.state().work.doc.toolpaths.iter().find(|t| t.op.name == "V-carve").unwrap().group.as_deref(), Some(own.as_str()));
    // A toolpath with the same tool still goes in.
    let mut same = h.state().work.doc.toolpaths[0].clone();
    same.op.name = "Drill".into();
    same.group = None;
    h.state_mut().work.doc.toolpaths.push(same);
    let k = h.state().work.doc.toolpaths.len() - 1;
    h.state_mut().put_in_group(k, Some(g.clone()));
    assert!(h.state().work.doc.toolpaths.iter().find(|t| t.op.name == "Drill").unwrap().group == Some(g));
}
