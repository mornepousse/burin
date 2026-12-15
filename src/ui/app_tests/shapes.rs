//! Moving, copying and grouping shapes.

use super::*;

#[test]
fn scale_rotate_and_align_move_the_shape() {
    let mut a = working();
    add_circle(&mut a, [2.0, 3.0], 1.0);
    a.drawing.in_hand.form = LeftForm::Xform(XformForm { sx: 200.0, ..XformForm::new(Xform::Scale, &a.work.doc.job) });
    a.apply_xform();
    let (lo, hi) = a.work.selected_bbox().unwrap();
    assert!((hi[0] - lo[0] - 4.0).abs() < 1e-6);
    a.align_selected(Some(0), Some(0));
    let (lo, hi) = a.work.selected_bbox().unwrap();
    assert!(((lo[0] + hi[0]) / 2.0 - 5.0).abs() < 1e-6);
    assert!(((lo[1] + hi[1]) / 2.0 - 5.0).abs() < 1e-6);
}

#[test]
fn moving_and_stretching_keep_a_shape_editable() {
    let mut a = working();
    let id = add_circle(&mut a, [2.0, 3.0], 1.0);
    a.work.translate_selected(1.0, 1.0);
    let v = a.work.doc.vectors.iter().find(|v| v.id() == id).unwrap();
    assert_eq!(*v.prim(), Prim::Circle { c: [3.0, 4.0], r: 1.0 });
    a.work.map_selected(|p| [p[0] * 2.0, p[1]]);
    assert!(matches!(a.work.doc.vectors[0].prim().kind(), Prim::Circle { .. }));
    a.start_draw(DrawKind::Ellipse);
    assert!(matches!(&a.drawing.in_hand.form, LeftForm::Draw(f) if f.editing == Some(id) && (f.rx, f.ry) == (2.0, 1.0)));
}

#[test]
fn block_and_circular_copies_make_the_right_counts() {
    let mut a = working();
    add_circle(&mut a, [1.0, 1.0], 0.5);
    a.drawing.in_hand.form = LeftForm::Xform(XformForm { cols: 3, rows: 2, ..XformForm::new(Xform::BlockCopy, &a.work.doc.job) });
    a.apply_xform();
    assert_eq!(a.work.doc.vectors.len(), 6);
    let mut b = working();
    add_circle(&mut b, [8.0, 5.0], 0.5);
    b.drawing.in_hand.form =
        LeftForm::Xform(XformForm { count: 4, dx: 5.0, dy: 5.0, ..XformForm::new(Xform::CircularCopy, &b.work.doc.job) });
    b.apply_xform();
    assert_eq!(b.work.doc.vectors.len(), 4);
}

#[test]
fn a_circle_comes_out_of_a_group_still_a_circle_where_the_group_went() {
    let mut a = working();
    let one = add_circle(&mut a, [3.0, 3.0], 1.0);
    let two = add_circle(&mut a, [7.0, 3.0], 0.5);
    a.work.selection.shapes = vec![two, one];
    a.group_selected();
    assert_eq!(a.work.doc.vectors.len(), 1);
    assert!(a.work.doc.vectors[0].is_group());
    assert_eq!(a.work.doc.vectors[0].paths.len(), 2);
    a.work.translate_selected(1.0, 2.0);
    a.ungroup_selected();
    assert_eq!(a.work.selection.shapes, [two, one], "the shapes come back as themselves, and selected");
    let circle = a.work.doc.vectors.iter().find(|v| v.id() == one).unwrap();
    let Prim::Circle { c, r } = circle.prim() else { panic!("{:?}", circle.prim()) };
    assert!((c[0] - 4.0).abs() < 1e-9 && (c[1] - 5.0).abs() < 1e-9 && (r - 1.0).abs() < 1e-9, "{c:?} {r}");
    let (lo, _) = geom::bbox(&circle.paths).unwrap();
    assert!((lo[0] - 3.0).abs() < 1e-6, "its lines moved too");
}

#[test]
fn a_shape_changed_out_of_its_kind_in_a_group_comes_back_as_lines() {
    let mut a = working();
    let one = add_circle(&mut a, [3.0, 3.0], 1.0);
    let two = add_circle(&mut a, [7.0, 3.0], 1.0);
    a.work.selection.shapes = vec![one, two];
    a.group_selected();
    for p in &mut a.work.doc.vectors[0].paths {
        for q in &mut p.pts {
            q[0] += 0.1 * q[1] * q[1];
        }
    }
    a.ungroup_selected();
    assert_eq!(a.work.doc.vectors.len(), 2);
    assert!(a.work.doc.vectors.iter().all(|v| *v.prim() == Prim::Free), "a bent circle isn't one");
}

#[test]
fn groups_inside_groups_come_apart_one_level_or_all_at_once() {
    let mut a = working();
    let (one, two, three) = (add_circle(&mut a, [1.0, 1.0], 0.2), add_circle(&mut a, [2.0, 1.0], 0.2), add_circle(&mut a, [3.0, 1.0], 0.2));
    a.work.selection.shapes = vec![one, two];
    a.group_selected();
    let inner = a.work.selection.shapes[0];
    a.work.selection.shapes = vec![inner, three];
    a.group_selected();
    assert_eq!(a.work.doc.vectors.len(), 1);
    let outer = a.work.selection.shapes[0];
    a.ungroup_selected();
    assert_eq!(a.work.selection.shapes, [inner, three], "one level");
    a.work.selection.shapes = vec![inner, three];
    a.group_selected();
    assert_ne!(a.work.selection.shapes, [outer]);
    a.ungroup_with(true, true);
    assert_eq!(a.work.selection.shapes, [one, two, three], "all of them");
    assert!(a.work.doc.vectors.iter().all(|v| !v.is_group()));
}

#[test]
fn a_group_goes_on_the_layer_its_shapes_share_and_gives_them_back_theirs() {
    let mut a = working();
    a.work.doc.layers.push(Layer::named("Other"));
    a.work.doc.layers.push(Layer::named("Third"));
    a.work.doc.active_layer = 1;
    let (one, two) = (add_circle(&mut a, [1.0, 1.0], 0.2), add_circle(&mut a, [2.0, 1.0], 0.2));
    a.work.doc.active_layer = 2;
    a.work.doc.layers[1].visible = false;
    a.work.selection.shapes = vec![one, two];
    a.group_selected();
    assert_eq!(a.work.doc.vectors[0].layer, 1, "not the active layer");
    assert!(a.work.doc.layers[1].visible, "its layer is shown");
    a.ungroup_selected();

    // On different layers, the group goes on the active one; each shape then goes home.
    a.work.doc.vectors.iter_mut().find(|v| v.id() == two).unwrap().layer = 0;
    a.work.selection.shapes = vec![one, two];
    a.group_selected();
    assert_eq!(a.work.doc.vectors[0].layer, 2);
    a.ungroup_selected();
    let layer = |a: &App, id| a.work.doc.vectors.iter().find(|v| v.id() == id).unwrap().layer;
    assert_eq!((layer(&a, one), layer(&a, two)), (1, 0));

    // Or all stay with the group.
    a.work.selection.shapes = vec![one, two];
    a.group_selected();
    a.ungroup_with(false, false);
    assert_eq!((layer(&a, one), layer(&a, two)), (2, 2));
}

#[test]
fn toolpaths_go_on_following_shapes_put_in_a_group() {
    let mut a = working();
    let (one, two) = (add_circle(&mut a, [3.0, 3.0], 1.0), add_circle(&mut a, [7.0, 3.0], 1.0));
    let tool = default_tools()[0].clone();
    let paths = a.work.doc.vectors[0].paths.clone();
    let mut op = toolpath::blank_op(OpKind::Profile, "One".into(), tool, 0.1, paths);
    op.source = vec![one];
    a.keep_calculated(vec![(op, Arc::new(vec![Move { p: [3.0, 3.0, 0.0], rapid: false, join: false }]))], None);
    a.work.selection.shapes = vec![one, two];
    a.group_selected();
    assert!(a.work.doc.follow_tasks().is_empty(), "nothing changed yet");
    assert_eq!(a.output_problem(None), None);
    a.work.translate_selected(1.0, 0.0);
    let tasks = a.work.doc.follow_tasks();
    assert_eq!(tasks.len(), 1, "it follows the shape inside");
    assert_eq!(tasks[0].1.paths.len(), 1, "that one only");
    // Going back into it selects the group that holds it.
    assert_eq!(a.work.doc.vectors.top_of(one), Some(a.work.selection.shapes[0]));

    // A toolpath made from a whole group goes on with what was in it.
    let group = a.work.selection.shapes[0];
    a.work.doc.toolpaths[0].op.source = vec![group];
    a.ungroup_selected();
    assert_eq!(a.work.doc.toolpaths[0].op.source, [one, two]);
}

#[test]
fn a_copied_group_comes_apart_into_shapes_of_their_own() {
    let mut a = working();
    let (one, two) = (add_circle(&mut a, [3.0, 3.0], 1.0), add_circle(&mut a, [7.0, 3.0], 1.0));
    a.work.selection.shapes = vec![one, two];
    a.group_selected();
    let first = a.work.selection.shapes[0];
    a.copy_selected();
    a.paste();
    let second = a.work.selection.shapes[0];
    assert_ne!(first, second);
    a.work.selection.shapes = vec![first, second];
    a.ungroup_selected();
    let mut ids: Vec<u64> = a.work.doc.vectors.iter().map(|v| v.id()).collect();
    assert_eq!(ids.len(), 4);
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 4, "no two the same");
}

#[test]
fn a_group_is_saved_with_what_it_holds() {
    let mut a = working();
    let (one, two) = (add_circle(&mut a, [3.0, 3.0], 1.0), add_circle(&mut a, [7.0, 3.0], 1.0));
    a.work.selection.shapes = vec![one, two];
    a.group_selected();
    let text = serde_json::to_string(&a.work.doc).unwrap();
    let back: Doc = serde_json::from_str(&text).unwrap();
    assert_eq!(back.vectors[0].members.len(), 2);
    assert!(matches!(back.vectors[0].members[0].prim(), Prim::Circle { .. }));
    // A project saved before groups were kept like this still opens.
    let plain = serde_json::to_string(&Doc::default()).unwrap();
    assert!(serde_json::from_str::<Doc>(&plain).is_ok());
}

#[test]
fn group_ungroup_join_and_weld() {
    let mut a = working();
    let one = add_circle(&mut a, [3.0, 3.0], 1.0);
    let two = add_circle(&mut a, [4.0, 3.0], 1.0);
    a.work.selection.shapes = vec![one, two];
    a.group_selected();
    assert_eq!(a.work.doc.vectors.len(), 1);
    a.ungroup_selected();
    assert_eq!(a.work.doc.vectors.len(), 2);
    a.boolean_selected(BoolOp::Weld);
    assert_eq!(a.work.doc.vectors.len(), 1);
    assert_eq!(a.work.doc.vectors[0].paths.len(), 1);

    let mut b = working();
    let l1 = b.work.doc.add_vector(vec![Path::open(vec![[0.0, 0.0], [1.0, 0.0]])], Prim::Free);
    let l2 = b.work.doc.add_vector(vec![Path::open(vec![[1.0, 0.0], [1.0, 1.0]])], Prim::Free);
    let l3 = b.work.doc.add_vector(vec![Path::open(vec![[1.0, 1.0], [0.0, 0.0]])], Prim::Free);
    b.work.selection.shapes = vec![l1, l2, l3];
    b.join_with(0.05);
    assert_eq!(b.work.doc.vectors.len(), 1);
    assert!(b.work.doc.vectors[0].paths[0].closed, "a loop of lines closes");
}

#[test]
fn a_toolpath_whose_shapes_are_all_gone_is_saved_as_worked_out() {
    let mut a = working();
    let one = add_circle(&mut a, [3.0, 3.0], 1.0);
    let tool = default_tools()[0].clone();
    let paths = a.work.doc.vectors[0].paths.clone();
    let mut op = toolpath::blank_op(OpKind::Profile, "One".into(), tool, 0.1, paths);
    op.source = vec![one];
    a.keep_calculated(vec![(op, Arc::new(vec![Move { p: [3.0, 3.0, 0.0], rapid: false, join: false }]))], None);
    a.work.selection.shapes = vec![one];
    a.work.delete_selected();
    // Not refused: it is cut as it was worked out, and said once the file is written.
    assert_eq!(a.output_problem(None), None);
    let note = crate::ui::app::Machining::orphans_note(&a.work.doc, None).unwrap();
    assert!(note.contains("One"), "{note}");
}

#[test]
fn trimming_two_overlapping_squares_then_joining_closes_their_outline() {
    let mut a = working();
    for c in [[2.0, 2.0], [3.0, 3.0]] {
        a.work.doc.add_vector(vec![Path::closed(geom::rect(c, 2.0, 2.0, 0.0))], Prim::Free);
    }
    // The two stretches that lie inside the other square, each from one crossing to the next
    // and round a corner.
    for at in [[2.5, 3.0], [2.0, 2.5]] {
        assert!(a.trim_at(at, 0.05, false), "nothing trimmed at {at:?}");
    }
    assert!(a.work.doc.vectors.iter().all(|v| v.paths.iter().all(|p| !p.closed)), "what is left is open");
    a.rejoin_all(0.01);
    let closed: Vec<_> = a.work.doc.vectors.iter().flat_map(|v| v.paths.iter()).filter(|p| p.closed).collect();
    assert_eq!(closed.len(), 1, "one closed outline round both squares");
    assert_eq!(a.work.doc.vectors.iter().map(|v| v.paths.len()).sum::<usize>(), 1);
}

#[test]
fn a_zero_put_on_a_corner_stays_when_the_shape_moves_away() {
    let mut a = working();
    let id = a.work.doc.add_vector(vec![Path::closed(geom::rect([5.0, 5.0], 4.0, 2.0, 0.0))], Prim::Free);
    // Put on the rectangle's lower left corner, as a click caught by that corner would.
    a.work.doc.job.set_origin([3.0, 4.0]);
    a.work.doc.vectors.translate(&[id], 10.0, 6.0);
    // It is a place on the sheet, not a point of the shape: it doesn't follow.
    let zero = a.work.doc.job.origin();
    assert!((zero[0] - 3.0).abs() < 1e-9 && (zero[1] - 4.0).abs() < 1e-9, "{zero:?}");
}
