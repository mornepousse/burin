//! Shapes resized, turned, mirrored, grouped, copied, saved...: still the shapes they were drawn
//! as, that their forms change.

use super::*;
use crate::codes::{Code, CodeKind};
use crate::geom::{self, Path};
use crate::project::constraints::{DimMode, Kind};
use crate::project::{Datum, Doc, DrawKind, Elem, Prim};
use crate::ui::app::{App, XformForm};

/// Something done to the chosen shape, which ends up chosen again (or what it made is).
type Placing = (&'static str, fn(&mut App));

fn kinds() -> Vec<(&'static str, Prim)> {
    let c = [4.0, 3.0];
    let text = |align| Prim::Text {
        at: [3.0, 4.0],
        height: 0.7,
        text: "AB".into(),
        style: crate::fonts::TextStyle { align, ..Default::default() },
    };
    vec![
        ("circle", Prim::Circle { c, r: 1.0 }),
        ("ellipse", Prim::Ellipse { c, rx: 1.5, ry: 0.8 }),
        ("rectangle", Prim::Rect { c, w: 2.0, h: 1.0, corner: 0.0 }),
        ("rounded", Prim::Rect { c, w: 2.0, h: 1.0, corner: 0.2 }),
        ("polygon", Prim::Polygon { c, r: 1.0, sides: 5 }),
        ("star", Prim::Star { c, outer: 1.0, inner: 0.4, points: 5 }),
        ("spiral", Prim::Spiral { c, r: 1.0, turns: 2.0 }),
        ("arc", Prim::Arc { c, r: 1.0, start: 20.0, sweep: 100.0 }),
        ("text", text(crate::fonts::TextAlign::Left)),
        ("centred text", text(crate::fonts::TextAlign::Centre)),
        ("QR code", Prim::Code { at: [3.0, 4.0], code: Code::new(CodeKind::Qr, "A-0007", 1.5) }),
        ("bar code", Prim::Code { at: [3.0, 4.0], code: Code::new(CodeKind::Code128, "A-0007", 1.5) }),
    ]
}

fn scaled(a: &mut App, sx: f64, sy: f64, anchor: Datum) {
    let mut f = XformForm::new(Xform::Scale, &a.work.doc.job);
    (f.sx, f.sy, f.keep_ratio, f.anchor) = (sx, sy, false, anchor);
    a.drawing.in_hand.form = LeftForm::Xform(f);
    a.apply_xform();
}

fn with_form(a: &mut App, kind: Xform, set: impl Fn(&mut XformForm)) {
    let mut f = XformForm::new(kind, &a.work.doc.job);
    set(&mut f);
    a.drawing.in_hand.form = LeftForm::Xform(f);
    a.apply_xform();
}

/// Put in a group with a plain line, something done to the group, and out of it again.
fn in_a_group(a: &mut App, done: impl Fn(&mut App)) {
    let line = a.work.doc.add_vector(vec![Path::open(vec![[0.5, 0.5], [2.0, 1.0]])], Prim::Free);
    a.work.selection.shapes.push(line);
    a.group_selected();
    done(a);
    a.ungroup_selected();
    a.work.selection.shapes.retain(|id| *id != line);
}

fn placings() -> Vec<Placing> {
    vec![
        ("moved", |a| a.work.translate_selected(1.0, -0.5)),
        ("aligned", |a| a.align_selected(Some(-1), Some(1))),
        ("bigger", |a| scaled(a, 150.0, 150.0, Datum::BottomLeft)),
        ("smaller", |a| scaled(a, 37.0, 37.0, Datum::Centre)),
        ("stretched across", |a| scaled(a, 180.0, 100.0, Datum::Left)),
        ("stretched up", |a| scaled(a, 100.0, 60.0, Datum::Top)),
        ("turned", |a| a.turn_selected(30.0)),
        ("turned a quarter", |a| a.turn_selected(90.0)),
        ("turned right round", |a| (0..4).for_each(|_| a.turn_selected(90.0))),
        ("turned, then bigger in its own box", |a| {
            a.turn_selected(25.0);
            scaled(a, 140.0, 140.0, Datum::BottomLeft);
        }),
        ("turned, then longer in its own box", |a| {
            a.turn_selected(25.0);
            scaled(a, 140.0, 80.0, Datum::BottomLeft);
        }),
        ("slanted", |a| {
            a.turn_selected(25.0);
            a.work.map_selected(|p| [p[0] * 1.5, p[1]]);
        }),
        ("mirrored across", |a| a.mirror(true, None, false, false)),
        ("mirrored up", |a| a.mirror(false, None, true, false)),
        ("mirrored copy", |a| a.mirror(true, None, true, true)),
        ("pasted", |a| {
            a.copy_selected();
            a.paste();
        }),
        ("pasted and turned", |a| {
            a.copy_selected();
            a.paste();
            a.turn_selected(45.0);
        }),
        ("copied in a grid", |a| {
            with_form(a, Xform::BlockCopy, |f| (f.rows, f.cols, f.dx, f.dy) = (1, 2, 0.5, 0.5));
            a.work.selection.shapes.remove(0);
        }),
        ("copied round", |a| {
            with_form(a, Xform::CircularCopy, |f| {
                (f.count, f.angle, f.total_angle, f.rotate_copies, f.dx, f.dy) = (2, 35.0, false, true, 5.0, 5.0)
            });
            a.work.selection.shapes.remove(0);
        }),
        ("copied along a line", |a| {
            let line = a.work.doc.add_vector(vec![Path::open(vec![[1.0, 1.0], [8.0, 5.0]])], Prim::Free);
            a.work.selection.shapes.push(line);
            with_form(a, Xform::CopyAlong, |f| (f.by_number, f.count, f.align) = (true, 2, true));
            a.work.selection.shapes.truncate(1);
        }),
        ("grouped", |a| in_a_group(a, |_| {})),
        ("moved in a group", |a| in_a_group(a, |a| a.work.translate_selected(0.5, 0.5))),
        ("bigger in a group", |a| in_a_group(a, |a| scaled(a, 130.0, 130.0, Datum::BottomLeft))),
        ("stretched in a group", |a| in_a_group(a, |a| scaled(a, 130.0, 100.0, Datum::BottomLeft))),
        ("turned in a group", |a| in_a_group(a, |a| a.turn_selected(40.0))),
        ("turned in a group in a group", |a| in_a_group(a, |a| in_a_group(a, |a| a.turn_selected(40.0)))),
        ("made a piece, and turned", |a| {
            let id = a.work.selection.shapes[0];
            let line = a.work.doc.add_vector(vec![Path::open(vec![[0.5, 0.5], [2.0, 1.0]])], Prim::Free);
            a.work.selection.shapes.push(line);
            a.make_piece();
            a.work.selection.shapes = vec![id];
            a.turn_selected(40.0);
        }),
        ("copied to the other face", |a| {
            a.work.doc.job.two_sided = true;
            a.copy_to_other_face();
            a.work.selection.shapes = a.work.doc.vectors.last().map(|v| vec![v.id()]).unwrap();
        }),
        ("turned over the other way", |a| {
            a.work.doc.job.two_sided = true;
            a.work.doc.vectors[0].face = 1;
            a.work.doc.active_face = 1;
            a.change_flip_direction();
        }),
        ("in the other unit", |a| {
            a.turn_selected(30.0);
            let units = if a.work.doc.job.units == Units::Mm { Units::Inches } else { Units::Mm };
            a.work.doc.set_units(units);
        }),
        ("saved and opened again", |a| {
            a.turn_selected(30.0);
            a.work.map_selected(|p| [p[0] * 1.5, p[1]]);
            a.work.doc = Doc::from_text(&a.work.doc.to_text().unwrap()).unwrap();
        }),
        ("undone and done again", |a| {
            a.turn_selected(30.0);
            a.do_undo();
            a.do_redo();
            a.work.selection.shapes = vec![a.work.doc.vectors[0].id()];
        }),
        ("resized among others alike", |a| {
            a.resize_each(Some(1.3), Some(1.3), Some(1.3), Datum::BottomLeft, false);
        }),
        ("turned and resized among others alike", |a| {
            a.turn_selected(30.0);
            a.resize_each(Some(1.3), Some(1.3), Some(1.3), Datum::BottomLeft, false);
        }),
        ("closed, being closed already", |a| {
            if a.work.selected_paths().iter().all(|p| p.closed) {
                a.close_selected();
            }
        }),
        ("nested", |a| {
            a.turn_selected(30.0);
            with_form(a, Xform::Nest, |_| {});
        }),
        ("to another layer", |a| {
            a.turn_selected(30.0);
            a.work.doc.layers.push(crate::project::Layer::named("Other"));
            let id = a.work.selection.shapes[0];
            a.work.doc.vectors.iter_mut().find(|v| v.id() == id).unwrap().layer = 1;
        }),
    ]
}

/// Its form, opened as a double click does; none if there isn't one.
fn form_of(a: &mut App) -> Option<crate::project::DrawForm> {
    a.drawing.in_hand.form = LeftForm::None;
    a.edit_selected_shape();
    match &a.drawing.in_hand.form {
        LeftForm::Draw(f) if f.editing.is_some() => Some(f.clone()),
        _ => None,
    }
}

/// The most two outlines' boxes and areas differ by.
fn difference(a: &[Path], b: &[Path]) -> f64 {
    let ((al, ah), (bl, bh)) = (geom::bbox(a).unwrap(), geom::bbox(b).unwrap());
    let area = |p: &[Path]| p.iter().map(geom::area_of).sum::<f64>();
    [al[0] - bl[0], al[1] - bl[1], ah[0] - bh[0], ah[1] - bh[1], area(a) - area(b)].iter().fold(0.0, |m, d| d.abs().max(m))
}

fn job_with(prim: &Prim) -> App {
    let mut a = new_job();
    let id = a.work.doc.add_vector(prim.paths(), prim.clone());
    a.work.selection.shapes = vec![id];
    a
}

fn chosen(a: &App) -> &crate::project::Vector {
    a.work.doc.vectors.iter().find(|v| a.work.selection.shapes == [v.id()]).expect("one shape chosen")
}

/// Every kind of shape, whatever was done to it, still opens its own form, and applying that
/// form leaves it as it stands.
#[test]
fn every_shape_stays_its_kind_whatever_is_done_to_it() {
    let mut wrong = Vec::new();
    for (kind, prim) in kinds() {
        for (done, place) in placings() {
            let mut a = job_with(&prim);
            let wanted = form_of(&mut a).map(|f| f.kind);
            a.drawing.in_hand.form = LeftForm::None;
            place(&mut a);
            let before = chosen(&a).paths.clone();
            let Some(form) = form_of(&mut a) else {
                wrong.push(format!("{kind}, {done}: no form"));
                continue;
            };
            let oval = [Some(form.kind), wanted] == [Some(DrawKind::Ellipse), Some(DrawKind::Circle)];
            if Some(form.kind) != wanted && !oval {
                wrong.push(format!("{kind}, {done}: {:?}", form.kind));
            }
            a.apply_draw();
            let after = &chosen(&a).paths;
            // Corners stretched out of round are made round again.
            let slack = match kind {
                "rounded" => 0.05,
                // The same circle, drawn from another of its points.
                "circle" => 1e-3,
                _ => 1e-6,
            };
            let off = difference(&before, after);
            if off > slack * (1.0 + geom::bbox(&before).unwrap().1[0].abs()) {
                wrong.push(format!("{kind}, {done}: applied, it changes by {off}"));
            }
            if form_of(&mut a).is_none() {
                wrong.push(format!("{kind}, {done}: no form any more once applied"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Other words in a text, whatever was done to it: the letters it keeps stay where they are.
#[test]
fn a_text_changed_after_being_turned_and_stretched_stays_so() {
    let Some((_, text)) = kinds().into_iter().find(|(kind, _)| *kind == "text") else { panic!() };
    for (done, place) in placings() {
        let mut a = job_with(&text);
        place(&mut a);
        let before = chosen(&a).paths.clone();
        form_of(&mut a).unwrap_or_else(|| panic!("{done}: its form"));
        if let LeftForm::Draw(f) = &mut a.drawing.in_hand.form {
            f.text = "ABC".into();
        }
        a.apply_draw();
        let v = chosen(&a);
        assert_eq!(v.words(), Some("ABC"));
        assert!(v.paths.len() > before.len(), "{done}: one more letter");
        let size = geom::bbox(&before).map(|(lo, hi)| hi[0] - lo[0]).unwrap();
        assert!(geom::same_points(&v.paths[..before.len()], &before, size * 1e-5), "{done}: its first letters didn't move");
    }
}

/// The person's report: a text resized by its handle can't be changed any more.
#[test]
fn a_text_resized_by_its_handles_opens_again_on_a_double_click() {
    for (index, turned) in [(2, 0.0), (5, 0.0), (2, 30.0)] {
        let (mut h, id) = job_with_shape(Prim::Text { at: [2.0, 4.0], height: 1.0, text: "AB".into(), style: Default::default() });
        h.state_mut().drawing.view2d.snap = false;
        h.state_mut().drawing.view2d.snap_shapes = false;
        if turned != 0.0 {
            h.state_mut().turn_selected(turned);
        }
        h.state_mut().work.selection.handles_on = Some(vec![id]);
        h.run();
        let before = box_of(&h, id);
        let (at, _) = h.state().handle_rects()[index];
        drag(&mut h, at, at + egui::vec2(40.0, -40.0));
        let after = box_of(&h, id);
        assert_ne!(before, after, "handle {index} resizes it");
        let height = after.1[1] - after.0[1];
        h.state_mut().work.selection.handles_on = None;
        h.state_mut().work.selection.shapes.clear();
        h.run();
        let letter = h.state().work.doc.vectors[0].paths[0].pts[0];
        let p = h.state().drawing.view2d.camera.to_screen(letter);
        // The test's clock takes big steps.
        h.ctx.options_mut(|o| o.input_options.max_double_click_delay = 3.0);
        for _ in 0..20 {
            h.step();
        }
        click_at(&mut h, p);
        click_at(&mut h, p);
        let LeftForm::Draw(f) = &h.state().drawing.in_hand.form else { panic!("handle {index}: the text's form opens") };
        assert_eq!((f.text.as_str(), f.editing), ("AB", Some(id)));
        if turned == 0.0 {
            assert!((f.text_height - height).abs() < 0.02 * height, "the height it has now: {} {height}", f.text_height);
        }
        if let LeftForm::Draw(f) = &mut h.state_mut().drawing.in_hand.form {
            f.text = "ABBA".into();
        }
        h.run();
        click(&mut h, "Apply");
        let now = box_of(&h, id);
        assert!((now.0[0] - after.0[0]).abs() < 1e-6, "it starts at the same place");
        assert!(turned != 0.0 || (now.1[1] - after.1[1]).abs() < 1e-6, "as tall");
        assert!(now.1[0] > after.1[0], "longer");
        if turned != 0.0 {
            click(&mut h, "Put it back straight");
            click(&mut h, "Apply");
            assert!(matches!(h.state().work.doc.vectors[0].prim(), Prim::Text { .. }));
        }
    }
}

/// The gaps between the letters of a turned text are under the pointer where they're seen.
#[test]
fn letters_of_a_turned_text_are_spaced_by_clicking() {
    let (mut h, id) = job_with_shape(Prim::Text { at: [2.0, 4.0], height: 1.0, text: "AB".into(), style: Default::default() });
    let gap = |h: &Harness<'static, App>| {
        let letters = h.state().work.doc.vectors[0].paths.clone();
        let (one, two) = (letters[0].pts.clone(), letters.last().unwrap().pts.clone());
        let middle = |pts: &[[f64; 2]]| {
            let (lo, hi) = geom::bbox(&[Path::closed(pts.to_vec())]).unwrap();
            [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]
        };
        let (a, b) = (middle(&one), middle(&two));
        (a, b)
    };
    h.state_mut().turn_selected(40.0);
    h.run();
    let (a, b) = gap(&h);
    let found = (0..=100).any(|k| {
        let p = geom::lerp(a, b, f64::from(k) / 100.0);
        h.state().text_gap_under(h.state().drawing.view2d.camera.to_screen(p)).is_some_and(|(v, _)| v == id)
    });
    assert!(found, "between its letters");
}

/// Rules hold a resized text as one thing: its letters stay letters.
#[test]
fn a_rule_moves_a_resized_text_whole() {
    let text = Prim::Text { at: [2.0, 4.0], height: 1.0, text: "IL".into(), style: Default::default() };
    let mut a = job_with(&text);
    scaled(&mut a, 160.0, 100.0, Datum::BottomLeft);
    let id = a.work.selection.shapes[0];
    let circle = Prim::Circle { c: [7.0, 7.0], r: 1.0 };
    let round = a.work.doc.add_vector(circle.paths(), circle);
    let shape = chosen(&a).paths.clone();
    a.add_constraint(Kind::Concentric, vec![Elem::Centre { v: id }, Elem::Centre { v: round }]);
    a.maintain_constraints();
    let now = chosen(&a);
    assert!(geom::map_between(&shape, &now.paths, 1e-6).is_some(), "only moved");
    assert_eq!(now.words(), Some("IL"));
    assert!(form_of(&mut a).is_some());
}

/// A polygon moved by a rule stays a polygon; a rectangle its dimension resizes stays one.
#[test]
fn rules_that_move_or_resize_a_shape_leave_it_its_kind() {
    let (mut h, id) = job_with_shape(Prim::Rect { c: [5.0, 5.0], w: 4.0, h: 2.0, corner: 0.0 });
    assert!(h.state_mut().make_dimension(&[Elem::Seg { v: id, path: 0, seg: 0 }], DimMode::Smart));
    h.run();
    h.state_mut().drawing.rules.dim.text = "6".into();
    h.run();
    click(&mut h, "Set Value");
    let a = h.state_mut();
    let (lo, hi) = geom::bbox(&a.work.doc.vectors[0].paths).unwrap();
    assert!((hi[0] - lo[0] - 6.0).abs() < 1e-4);
    a.work.selection.shapes = vec![id];
    let f = form_of(a).expect("its form");
    assert!(f.kind == DrawKind::Rect && (f.w - 6.0).abs() < 1e-4 && (f.h - 2.0).abs() < 1e-4, "{} {}", f.w, f.h);
}

/// A text on a curve resized along with its curve stays on it.
#[test]
fn a_text_on_a_curve_resized_with_it_stays_on_it() {
    let mut a = job_with(&Prim::Text { at: [1.0, 1.0], height: 0.5, text: "AB".into(), style: Default::default() });
    let id = a.work.selection.shapes[0];
    let line = a.work.doc.add_vector(vec![Path::open(vec![[2.0, 6.0], [8.0, 6.0]])], Prim::Free);
    a.work.selection.shapes.push(line);
    a.start_xform(Xform::TextOnCurve);
    a.apply_xform();
    a.work.selection.shapes = vec![id, line];
    scaled(&mut a, 70.0, 70.0, Datum::BottomLeft);
    a.follow_curves();
    let v = &a.work.doc.vectors[0];
    let on = v.on_curve.as_ref().expect("still on its curve");
    assert!((on.height - 0.35).abs() < 1e-9, "{}", on.height);
    assert!(geom::same_points(&on.paths(), &v.paths, 1e-6));
}

/// A project from before, in which a group was turned after it was made, gives its shapes back
/// too; and a Burin from before reads a turned shape as the lines it is.
#[test]
fn a_turned_shape_is_saved_as_lines_for_a_burin_that_does_not_know_better() {
    let mut a = job_with(&Prim::Text { at: [1.0, 1.0], height: 0.5, text: "AB".into(), style: Default::default() });
    a.turn_selected(30.0);
    let saved: serde_json::Value = serde_json::from_str(&a.work.doc.to_text().unwrap()).unwrap();
    let shape = &saved["vectors"][0];
    assert_eq!(shape["prim"], "Free");
    assert_eq!(shape["placed"]["made"]["Text"]["text"], "AB");
    // Numbers no shape could have: plain lines.
    let mut broken = saved.clone();
    broken["vectors"][0]["placed"]["by"]["up"] = serde_json::json!([0.0, 0.0]);
    let doc = Doc::from_text(&broken.to_string()).unwrap();
    assert_eq!(*doc.vectors[0].prim(), Prim::Free);
    assert_eq!(doc.vectors[0].paths.len(), a.work.doc.vectors[0].paths.len());
}

/// Sums of variables typed for a turned rectangle, or one in a group, still change it.
#[test]
fn sums_of_a_turned_or_grouped_shape_still_follow_their_variable() {
    let set = |a: &mut App, v: f64| a.set_variables(vec![crate::formula::Variable { name: "a".into(), value: v }]).unwrap();
    let mut a = new_job();
    set(&mut a, 2.0);
    let mut f = crate::project::DrawForm::new(DrawKind::Rect, &a.work.doc.job);
    (f.c, f.w, f.h) = ([5.0, 5.0], 2.0, 1.0);
    f.formulas.insert("w".into(), "{a}".into());
    a.drawing.in_hand.form = LeftForm::Draw(f);
    a.apply_draw();
    let sides = |v: &crate::project::Vector| {
        let p = &v.paths[0].pts;
        let long = |a: usize, b: usize| ((p[a][0] - p[b][0]).hypot(p[a][1] - p[b][1]) * 1e6).round() / 1e6;
        (long(0, 1), long(1, 2))
    };
    a.turn_selected(30.0);
    set(&mut a, 3.0);
    assert_eq!(sides(&a.work.doc.vectors[0]), (3.0, 1.0));
    let angle = |v: &crate::project::Vector| {
        let p = &v.paths[0].pts;
        (p[1][1] - p[0][1]).atan2(p[1][0] - p[0][0]).to_degrees().round()
    };
    assert_eq!(angle(&a.work.doc.vectors[0]), 30.0);
    in_a_group(&mut a, |a| {
        a.work.translate_selected(1.0, 1.0);
        set(a, 4.0);
        assert_eq!(sides(&a.work.doc.vectors[0]), (4.0, 1.0), "in its group");
    });
    set(&mut a, 2.5);
    let v = a.work.doc.vectors.iter().find(|v| v.paths[0].closed).unwrap();
    assert_eq!((sides(v), angle(v)), ((2.5, 1.0), 30.0), "out of it again");
}
