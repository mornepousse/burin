//! Merging toolpaths and copying them in a grid.

use super::*;

#[test]
fn merging_keeps_each_part_together_in_toolpath_order() {
    let mut h = job_with_square([1.0, 1.0]);
    two_parts_in_two_toolpaths(&mut h);
    h.state_mut().open_merge_form();
    h.run();
    assert_eq!(h.state().machining.tp_tools.merge.as_ref().unwrap().name, "Merged Toolpath 1");
    click(&mut h, "Merge");
    assert!(h.state().machining.tp_tools.merge.is_none(), "{:?}", h.state().machining.tp_tools.merge);
    let list = &h.state().work.doc.toolpaths;
    assert_eq!(list.len(), 3);
    assert!(!list[0].visible && !list[1].visible && list[2].visible, "only the merged one still shows");
    assert_eq!(list[2].op.name, "Merged Toolpath 1");
    assert!(list[2].op.merged);
    assert_eq!(h.state().work.selection.toolpath, Some(2));
    // Each part's hole, then its outline; no order ticked, so the parts stay as the toolpaths had them.
    assert_eq!(merged_depths(&h), [(2.0, -0.1), (1.0, -0.5), (7.0, -0.1), (6.0, -0.5)]);
    let moves = &h.state().work.doc.toolpaths[2].moves();
    assert_eq!(moves.first(), moves.last(), "out from home and back");
    assert!(moves[0].rapid);
    let cutting = |m: &[crate::cam::toolpath::Move]| m.iter().filter(|m| !m.rapid).count();
    let sources: usize = h.state().work.doc.toolpaths[..2].iter().map(|t| cutting(t.moves())).sum();
    assert_eq!(cutting(moves), sources, "every cutting move is still there");
    // Any fast move across happens at the clearance height.
    let safe = h.state().work.doc.machine_on_job().safe_z();
    for w in moves.windows(2) {
        let across = (w[0].p[0] - w[1].p[0]).hypot(w[0].p[1] - w[1].p[1]) > 1e-9;
        if w[1].rapid && across && w[1].p != moves[0].p {
            assert!(w[0].p[2] >= safe - 1e-9 && w[1].p[2] >= safe - 1e-9, "{w:?}");
        }
    }
}

#[test]
fn merging_without_parts_can_mix_the_cuts_and_says_so() {
    let mut h = job_with_square([1.0, 1.0]);
    two_parts_in_two_toolpaths(&mut h);
    h.state_mut().machining.tp_tools.merge_choices.by_part = false;
    h.state_mut().machining.tp_tools.merge_choices.left_to_right = true;
    h.state_mut().open_merge_form();
    h.run();
    h.get_by_label("Warning: cuts can change order, within a toolpath and between toolpaths.");
    click(&mut h, "Merge");
    let depths = merged_depths(&h);
    assert_eq!(depths.len(), 4);
    assert_eq!(depths[0].0, 1.0, "the left-most first, whichever toolpath it was in");
    assert!(depths[1].0 < 3.0 && depths[3].0 > 5.0, "{depths:?}");
}

#[test]
fn merging_says_why_it_cannot() {
    let mut h = job_with_square([1.0, 1.0]);
    h.state_mut().open_merge_form();
    h.run();
    click(&mut h, "Merge");
    h.get_by_label("No Toolpaths");
    two_parts_in_two_toolpaths(&mut h);
    h.state_mut().work.doc.toolpaths[1].visible = false;
    h.run();
    click(&mut h, "Merge");
    h.get_by_label("Two visible toolpaths at least are needed to merge.");
    h.state_mut().work.doc.toolpaths[1].visible = true;
    // Another tool: another row of the list.
    let row = h.state().work.doc.toolpaths[1].op.tool.id;
    h.state_mut().work.doc.toolpaths[1].op.tool.dia *= 2.0;
    h.state_mut().work.doc.toolpaths[1].op.tool.id = 0;
    h.run();
    click(&mut h, "Merge");
    h.get_by_label("All the toolpaths to merge must use the same tool. The visible ones don't.");
    h.state_mut().work.doc.toolpaths[1].op.tool.dia /= 2.0;
    h.state_mut().work.doc.toolpaths[1].op.tool.id = row;
    h.state_mut().work.doc.toolpaths[1].clear_moves();
    h.run();
    click(&mut h, "Merge");
    assert_eq!(h.state().work.doc.toolpaths.len(), 2, "nothing was added");
    assert!(h.state().machining.tp_tools.merge.as_ref().unwrap().problem.as_ref().unwrap().contains("Outlines"));
}

#[test]
fn a_merged_toolpath_warns_of_rates_and_stays_as_it_is() {
    let mut h = job_with_square([1.0, 1.0]);
    two_parts_in_two_toolpaths(&mut h);
    h.state_mut().work.doc.toolpaths[1].op.tool.feed *= 2.0;
    h.state_mut().open_merge_form();
    h.run();
    let name = h.state().work.doc.toolpaths[0].op.tool.name.clone();
    h.get_by_label(&format!(
        "These toolpaths have different feed rates or spindle speeds. The merged toolpath uses those of the first: {name}"
    ));
    click(&mut h, "Merge");
    let moves = h.state().work.doc.toolpaths[2].moves().clone();

    // Editing is refused, and calculating everything again leaves it alone.
    h.state_mut().work.selection.toolpath = Some(2);
    h.state_mut().edit_toolpath();
    assert!(h.state().work.notices.message.as_ref().unwrap().contains("merged"));
    h.state_mut().work.notices.message = None;
    h.state_mut().recalculate_all();
    h.run();
    assert_eq!(**h.state().work.doc.toolpaths[2].moves(), *moves);

    // The next one gets the next free name, and the choices are remembered.
    h.state_mut().machining.tp_tools.merge_choices.grid = true;
    h.state_mut().open_merge_form();
    h.run();
    assert_eq!(h.state().machining.tp_tools.merge.as_ref().unwrap().name, "Merged Toolpath 2");
    assert!(h.state().machining.tp_tools.merge_choices.grid);
}

/// Toolpaths worked out before the clearance height was set in the material keep their old moves:
/// merging or copying them would cross the board at that height, so both say why they won't.
#[test]
fn merging_and_copying_refuse_a_clearance_height_in_the_material() {
    let mut h = job_with_square([1.0, 1.0]);
    two_parts_in_two_toolpaths(&mut h);
    h.state_mut().work.doc.machine = h.state().work.doc.machine.with_safe_z(0.0);
    h.state_mut().open_merge_form();
    h.run();
    click(&mut h, "Merge");
    let said = h.state().machining.tp_tools.merge.as_ref().and_then(|f| f.problem.clone()).unwrap_or_default();
    assert!(said.contains("clearance height"), "{said}");
    h.state_mut().machining.tp_tools.merge = None;
    h.state_mut().open_array_form();
    h.run();
    click(&mut h, "Calculate");
    let said = h.state().machining.tp_tools.array.as_ref().and_then(|f| f.problem.clone()).unwrap_or_default();
    assert!(said.contains("clearance height"), "{said}");
    assert_eq!(h.state().work.doc.toolpaths.len(), 2);
}

/// The person's picture: the visible toolpaths copied in rows and columns, by a step from copy to
/// copy or by the gap between them, each toolpath's copies together or each copy finished in turn.
#[test]
fn toolpaths_copied_in_a_grid() {
    let plunges = |m: &[crate::cam::toolpath::Move]| -> Vec<[f64; 2]> {
        m.windows(2).filter(|w| w[0].rapid && !w[1].rapid).map(|w| [w[1].p[0], w[1].p[1]]).collect()
    };
    let cutting = |m: &[crate::cam::toolpath::Move]| m.iter().filter(|m| !m.rapid).count();
    let mut h = job_with_square([1.0, 1.0]);
    two_parts_in_two_toolpaths(&mut h);
    let before: Vec<usize> = h.state().work.doc.toolpaths.iter().map(|t| cutting(t.moves())).collect();
    h.state_mut().open_array_form();
    h.run();
    h.get_by_label("Copy Toolpaths in a Grid");
    {
        let f = h.state_mut().machining.tp_tools.array.as_mut().unwrap();
        assert_eq!(f.name, "Toolpath Array 1");
        // The copies don't overlap to begin with: the cuts span 8 by 3.
        assert!(f.x > 8.0 && f.y > 3.0, "{f:?}");
        (f.rows, f.columns, f.x, f.y) = (2, 3, 20.0, 10.0);
    }
    h.run();
    click(&mut h, "Calculate");
    assert!(h.state().machining.tp_tools.array.is_none(), "{:?}", h.state().machining.tp_tools.array);
    let list = &h.state().work.doc.toolpaths;
    assert_eq!(list.len(), 4, "one new toolpath for each one copied");
    assert!(!list[0].visible && !list[1].visible && list[2].visible && list[3].visible);
    assert_eq!(list[2].op.name, "Toolpath Array 1 - Holes");
    assert!(list[2].op.merged && list[2].kept_moves().is_some(), "kept as made when recalculating");
    assert_eq!(cutting(list[2].moves()), before[0] * 6);
    assert_eq!(cutting(list[3].moves()), before[1] * 6);
    // Along the bottom row, then back along the next one up.
    let p = plunges(list[2].moves());
    assert_eq!(&p[..6], &[[2.0, 2.0], [7.0, 2.0], [22.0, 2.0], [27.0, 2.0], [42.0, 2.0], [47.0, 2.0]]);
    assert_eq!(&p[6..8], &[[42.0, 12.0], [47.0, 12.0]]);

    // Each copy finished in turn; the two toolpaths share a tool, so one toolpath per copy.
    let mut h = job_with_square([1.0, 1.0]);
    two_parts_in_two_toolpaths(&mut h);
    h.state_mut().open_array_form();
    {
        let f = h.state_mut().machining.tp_tools.array.as_mut().unwrap();
        (f.rows, f.columns, f.gap, f.x, f.y, f.fewer_tool_changes) = (1, 2, true, 2.0, 0.0, false);
    }
    h.run();
    click(&mut h, "Calculate");
    let list = &h.state().work.doc.toolpaths;
    assert_eq!(list.len(), 4, "{:?}", list.iter().map(|t| &t.op.name).collect::<Vec<_>>());
    assert_eq!(cutting(list[2].moves()), before[0] + before[1]);
    // A gap of 2 after cuts 8 wide: the next copy 10 further on, its hole then its outline.
    assert_eq!(plunges(list[3].moves())[..2], [[12.0, 2.0], [11.0, 1.0]]);

    // Nothing showing: it says so.
    h.state_mut().work.doc.toolpaths.iter_mut().for_each(|t| t.visible = false);
    h.state_mut().open_array_form();
    h.run();
    h.get_by_label("No visible toolpaths!");
}
