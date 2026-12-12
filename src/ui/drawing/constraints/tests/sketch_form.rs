//! The sketch form: picking on the sheet, the buttons that fit, how defined the drawing is, construction lines.

use super::*;

#[test]
fn picking_finds_small_holes_and_completes_the_rule() {
    let mut a = app();
    let d1 = disc(&mut a, [2.0, 2.0], 0.08);
    let d2 = disc(&mut a, [6.0, 2.0], 0.08);
    a.pick_for_constraint(Kind::Concentric, [2.01, 2.01], 0.05);
    assert_eq!(a.drawing.rules.picks, vec![Elem::Round { v: d1 }]);
    a.pick_for_constraint(Kind::Concentric, [9.0, 9.0], 0.05);
    assert_eq!(a.drawing.rules.picks.len(), 1, "a click on nothing changes nothing");
    a.pick_for_constraint(Kind::Concentric, [6.0, 2.0], 0.05);
    assert!(a.drawing.rules.picks.is_empty());
    assert_eq!(a.work.doc.constraints.len(), 1);
    assert_eq!(a.work.doc.constraints[0].items[1], Elem::Round { v: d2 });
}

#[test]
fn relation_buttons_only_fit_what_is_picked() {
    let (p, q) = (Elem::Centre { v: 1 }, Elem::Node { v: 2, path: 0, node: 0 });
    let (l, m) = (seg(3), seg(4));
    let (r, s) = (Elem::Round { v: 5 }, Elem::Round { v: 6 });
    assert!(Kind::Parallel.arrange(&[l, m]).is_some());
    assert!(Kind::Parallel.arrange(&[l, r]).is_none());
    assert!(Kind::Equal.arrange(&[r, s]).is_some());
    assert!(Kind::Equal.arrange(&[l, r]).is_none());
    assert_eq!(Kind::Midpoint.arrange(&[l, p]).unwrap(), vec![p, l], "point first, whatever the click order");
    assert_eq!(Kind::Tangent.arrange(&[r, l]).unwrap(), vec![l, r]);
    assert_eq!(Kind::Symmetric.arrange(&[l, p, q]).unwrap(), vec![p, q, l]);
    assert_eq!(Kind::Fixed.arrange(&[r]).unwrap(), vec![Elem::Centre { v: 5 }]);
    assert!(Kind::Coincident.arrange(&[p]).is_none());
}

#[test]
fn definition_goes_from_under_to_fully_defined() {
    let mut a = app();
    let l = line(&mut a, [1.0, 1.0], [4.0, 1.0]);
    assert!(a.add_constraint(Kind::Horizontal, vec![seg(l)]));
    assert_eq!(definition(&a.work.doc).get(&l), Some(&false), "it can still slide");
    assert!(a.add_constraint(Kind::Fixed, vec![Elem::Node { v: l, path: 0, node: 0 }]));
    assert_eq!(definition(&a.work.doc).get(&l), Some(&false), "it can still stretch");
    assert!(a.make_dimension(&[seg(l)], DimMode::Smart));
    assert_eq!(definition(&a.work.doc).get(&l), Some(&true));
    a.maintain_constraints();
    assert_eq!(a.definition_text().unwrap().0, "Fully defined");

    let mut b = app();
    let d = disc(&mut b, [5.0, 5.0], 1.0);
    assert!(b.add_constraint(Kind::Fixed, vec![Elem::Centre { v: d }]));
    assert_eq!(definition(&b.work.doc).get(&d), Some(&false), "its size can change");
    assert!(b.make_dimension(&[Elem::Round { v: d }], DimMode::Smart));
    assert_eq!(definition(&b.work.doc).get(&d), Some(&true));
}

#[test]
fn construction_shapes_are_never_cut() {
    let mut a = app();
    let keep = disc(&mut a, [3.0, 3.0], 1.0);
    let guide = disc(&mut a, [7.0, 7.0], 1.0);
    a.work.selection.shapes = vec![guide];
    a.set_construction(true);
    assert!(a.work.doc.vectors.iter().find(|v| v.id() == guide).unwrap().construction);
    // Alone, it can't make a toolpath.
    a.start_op(crate::cam::toolpath::OpKind::Profile);
    a.calculate_op();
    assert!(a.work.doc.toolpaths.is_empty(), "construction only: nothing to cut");
    a.work.selection.shapes = vec![keep, guide];
    a.start_op(crate::cam::toolpath::OpKind::Profile);
    a.calculate_op();
    let far = a.work.doc.toolpaths[0].moves().iter().filter(|m| !m.rapid && m.p[2] < 0.0).map(|m| m.p[0]).fold(0.0, f64::max);
    assert!(far < 5.0, "only the normal circle is cut: {far}");
    a.set_construction(false);
    assert!(!a.work.doc.vectors.iter().find(|v| v.id() == guide).unwrap().construction);
    // It still takes part in the rules.
    a.work.doc.vectors.iter_mut().for_each(|v| v.construction = v.id() == guide);
    assert!(a.add_constraint(Kind::Concentric, vec![Elem::Round { v: keep }, Elem::Round { v: guide }]));
}

#[test]
fn new_shapes_can_start_as_construction() {
    let mut a = app();
    a.work.doc.new_construction = true;
    let g = disc(&mut a, [5.0, 5.0], 1.0);
    assert!(a.work.doc.vectors.iter().find(|v| v.id() == g).unwrap().construction);
}

#[test]
fn empty_clicks_clear_picks_and_a_second_click_on_a_pick_drops_it() {
    let mut a = app();
    let d = disc(&mut a, [5.0, 5.0], 1.0);
    let f = XformForm::new(Xform::Constraints, &a.work.doc.job);
    a.sketch_click(&f, [5.5, 5.0], 0.1);
    assert_eq!(a.drawing.rules.picks, vec![Elem::Round { v: d }]);
    a.sketch_click(&f, [5.5, 5.0], 0.1);
    assert!(a.drawing.rules.picks.is_empty());
    a.sketch_click(&f, [5.5, 5.0], 0.1);
    a.sketch_click(&f, [1.0, 1.0], 0.1);
    assert!(a.drawing.rules.picks.is_empty(), "empty sheet starts over");
    a.sketch_click(&f, [5.0, 5.01], 0.1);
    assert_eq!(a.drawing.rules.picks, vec![Elem::Centre { v: d }], "a click on the middle means the centre");
}
