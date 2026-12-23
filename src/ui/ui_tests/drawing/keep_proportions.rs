//! "Keep the proportions" while a size is typed: in the Set size form, with its percentages, and in
//! the selected shape's card. The other side follows exactly, nothing typed snaps back, and a
//! percentage never stays behind to change the next size.

use super::*;
use crate::ui::app::XformForm;

/// A rectangle 3 wide and 1 high, chosen, in a new job.
fn job_with_long_box() -> Harness<'static, App> {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let id = h.state_mut().work.doc.add_vector(vec![Path::closed(rect([5.0, 5.0], 3.0, 1.0, 0.0))], Prim::Free);
    h.state_mut().work.selection.shapes = vec![id];
    h.run();
    h
}

fn size_of(h: &Harness<'static, App>) -> [f64; 2] {
    let (lo, hi) = crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap();
    [hi[0] - lo[0], hi[1] - lo[1]]
}

fn scale_form(h: &Harness<'static, App>) -> XformForm {
    let LeftForm::Xform(f) = &h.state().drawing.in_hand.form else { panic!("the size form is open") };
    f.clone()
}

/// The boxes to type in, among those showing the same number: the form's (left of the window), the
/// card's (under its title), or the form's lowest (the height's percentage).
#[derive(Clone, Copy)]
enum Where {
    Form,
    Card,
    Lowest,
}

/// The number boxes showing `value` (not the text inside them, which shows it too).
fn boxes<'a>(h: &'a Harness<'static, App>, value: &'a str) -> impl Iterator<Item = egui_kittest::Node<'a>> + 'a {
    h.get_all_by_role(egui::accesskit::Role::TextInput).filter(move |n| n.value().as_deref() == Some(value))
}

/// Which of the boxes showing `value` is the one `at`.
fn box_at(h: &Harness<'static, App>, value: &str, at: Where) -> usize {
    let card = h.query_by_label_contains("Selected shape").map(|n| n.rect().left() - 12.0);
    let rects: Vec<egui::Rect> = boxes(h, value).map(|n| n.rect()).collect();
    let key = |r: &egui::Rect| match at {
        Where::Form => r.left(),
        Where::Card if card.is_some_and(|left| r.left() >= left) => r.top(),
        Where::Card => f32::INFINITY,
        Where::Lowest if r.left() < 900.0 => -r.top(),
        Where::Lowest => f32::INFINITY,
    };
    let best = (0..rects.len()).min_by(|a, b| key(&rects[*a]).total_cmp(&key(&rects[*b]))).unwrap();
    assert!(key(&rects[best]).is_finite(), "no box showing {value} there ({card:?}): {rects:?}");
    best
}

/// Types `text` in the box showing `value` that is `at`: reached, all of it chosen, then replaced.
fn type_in(h: &mut Harness<'static, App>, value: &str, at: Where, text: &str) {
    // Out of the box typed in before, so that reaching this one chooses all its number.
    h.ctx.memory_mut(|m| m.stop_text_input());
    h.run();
    let k = box_at(h, value, at);
    boxes(h, value).nth(k).unwrap().focus();
    h.run();
    let k = box_at(h, value, at);
    boxes(h, value).nth(k).unwrap().type_text(text);
    h.run();
    h.run();
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn a_height_percentage_typed_with_keep_proportions_is_kept() {
    let mut h = job_with_long_box();
    click(&mut h, "Set size");
    assert!(scale_form(&h).keep_ratio);
    // The two percentage boxes both show 100: the second is the height's.
    type_in(&mut h, "100.0", Where::Lowest, "50");
    let f = scale_form(&h);
    assert!(near(f.sy, 50.0) && near(f.sx, 50.0), "the height's percentage stays and the width's follows: {} {}", f.sx, f.sy);
    click(&mut h, "Apply");
    let [w, t] = size_of(&h);
    assert!(near(w, 1.5) && near(t, 0.5), "{w} {t}");
}

#[test]
fn a_typed_width_gives_the_exact_height_and_no_percentage_stays_behind() {
    let mut h = job_with_long_box();
    click(&mut h, "Set size");
    type_in(&mut h, "3.0", Where::Form, "5");
    click(&mut h, "Apply");
    let [w, t] = size_of(&h);
    assert!(near(w, 5.0) && near(t, 5.0 / 3.0), "{w} {t}");
    // The form now shows the shape as it is: 100 %, so its boxes show the size just given.
    let f = scale_form(&h);
    assert!(near(f.sx, 100.0) && near(f.sy, 100.0), "{} {}", f.sx, f.sy);
    assert!(h.get_all_by_value("5.0").count() >= 1, "the width box shows 5");
    // Applied again, nothing grows a second time.
    click(&mut h, "Apply");
    let [w, t] = size_of(&h);
    assert!(near(w, 5.0) && near(t, 5.0 / 3.0), "{w} {t}");
}

#[test]
fn percentages_typed_one_after_the_other_give_exact_sizes() {
    let mut h = job_with_long_box();
    click(&mut h, "Set size");
    type_in(&mut h, "100.0", Where::Form, "33.333");
    assert!(near(scale_form(&h).sx, 33.333));
    type_in(&mut h, "33.333", Where::Form, "300");
    let f = scale_form(&h);
    assert!(near(f.sx, 300.0) && near(f.sy, 300.0), "{} {}", f.sx, f.sy);
    click(&mut h, "Apply");
    let [w, t] = size_of(&h);
    assert!(near(w, 9.0) && near(t, 3.0), "{w} {t}");
}

#[test]
fn the_size_form_opens_at_the_shapes_own_size() {
    let mut h = job_with_long_box();
    click(&mut h, "Set size");
    type_in(&mut h, "100.0", Where::Form, "150");
    h.get_all_by_label("Close").next().unwrap().click();
    h.run();
    click(&mut h, "Set size");
    let f = scale_form(&h);
    assert!(near(f.sx, 100.0) && near(f.sy, 100.0), "no old percentage: {} {}", f.sx, f.sy);
    assert!(f.keep_ratio, "the choice of keeping the proportions is remembered");
}

#[test]
fn the_cards_size_keeps_proportions_exactly() {
    let mut h = job_with_long_box();
    h.get_by_label_contains("Selected shape");
    type_in(&mut h, "3.0", Where::Card, "5");
    let [w, t] = size_of(&h);
    assert!(near(w, 5.0) && near(t, 5.0 / 3.0), "{w} {t}");
    type_in(&mut h, "1.6667", Where::Card, "2");
    let [w, t] = size_of(&h);
    assert!(near(w, 6.0) && near(t, 2.0), "{w} {t}");
    type_in(&mut h, "6.0", Where::Card, "30");
    let [w, t] = size_of(&h);
    assert!(near(w, 30.0) && near(t, 10.0), "{w} {t}");
}
