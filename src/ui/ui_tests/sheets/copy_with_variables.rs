//! Copies with variables of a text that isn't alone: with other shapes, in a group, resized,
//! held by rules.

use super::*;
use crate::geom::{self, Path};
use crate::project::constraints::Kind;
use crate::project::Vector;

/// A frame 4 wide and 2 tall, and a text in it saying `words`: the job, the frame and the text.
fn framed(words: &str) -> (Harness<'static, App>, u64, u64) {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let a = h.state_mut();
    a.set_variables(vec![crate::formula::Variable { name: "a".into(), value: 1.0 }]).unwrap();
    let frame = Prim::Rect { c: [4.0, 3.0], w: 4.0, h: 2.0, corner: 0.0 };
    let frame = a.work.doc.add_vector(frame.paths(), frame);
    let text = Prim::Text { at: [2.5, 2.6], height: 0.8, text: words.into(), style: Default::default() };
    let text = a.work.doc.add_vector(text.paths(), text);
    h.run();
    (h, frame, text)
}

/// Makes the copies from the window: the variable `a` stepping by `step`, and this data.
fn copies(h: &mut Harness<'static, App>, step: f64, data: &str) {
    h.state_mut().open_var_copy();
    let f = h.state_mut().shape_windows.var_copy.as_mut().expect("the window opens");
    (f.copies.rows, f.copies.cols, f.copies.dx, f.copies.dy, f.copies.use_offset) = (1, 3, 10.0, 0.0, true);
    f.copies.steps = vec![("a".into(), step)];
    f.copies.data = data.into();
    h.run();
    click(h, "Make the copies");
    assert!(h.state().shape_windows.var_copy.is_none(), "{:?}", h.state().shape_windows.var_copy.as_ref().and_then(|f| f.problem.clone()));
}

/// The texts on the sheet, in groups or not, as they are now.
fn texts(a: &App) -> Vec<Vector> {
    fn all(v: &Vector, out: &mut Vec<Vector>) {
        if v.words().is_some() {
            out.push(v.clone());
        }
        v.members_now().into_iter().flatten().for_each(|m| all(&m, out));
    }
    let mut out = Vec::new();
    a.work.doc.vectors.iter().for_each(|v| all(v, &mut out));
    out
}

/// What was done to the frame and text (chosen) before copying them.
type Done = (&'static str, fn(&mut App));

fn ways() -> Vec<Done> {
    vec![
        ("chosen together", |_| {}),
        ("grouped", |a| a.group_selected()),
        ("grouped then moved", |a| {
            a.group_selected();
            a.work.translate_selected(1.0, 2.0);
        }),
        ("grouped then turned", |a| {
            a.group_selected();
            a.turn_selected(30.0);
        }),
        ("grouped then resized", |a| {
            a.group_selected();
            a.work.map_selected(|p| [p[0] * 0.8, p[1] * 1.2]);
        }),
        ("a group in a group, moved", |a| {
            a.group_selected();
            a.work.translate_selected(0.5, 0.0);
            let c = Prim::Circle { c: [1.0, 1.0], r: 0.4 };
            let id = a.work.doc.add_vector(c.paths(), c);
            a.work.selection.shapes.push(id);
            a.group_selected();
            a.work.translate_selected(0.0, 1.0);
        }),
        ("a piece", |a| a.make_piece()),
        ("resized", |a| a.work.map_selected(|p| [p[0] * 0.7, p[1] * 0.7])),
        ("stretched and turned", |a| {
            a.work.map_selected(|p| [p[0] * 1.2, p[1] * 0.7]);
            a.turn_selected(20.0);
        }),
        ("mirrored", |a| a.mirror(true, None, false, false)),
        ("tied by a rule", |a| {
            let [frame, text] = [a.work.selection.shapes[0], a.work.selection.shapes[1]];
            assert!(a.add_constraint(Kind::DistanceX, vec![Elem::Centre { v: text }, Elem::Node { v: frame, path: 0, node: 0 }]));
        }),
        ("with sums on the frame", |a| {
            let id = a.work.selection.shapes[0];
            let values = [("w".to_string(), "3+{a}".to_string())].into_iter().collect();
            a.work.doc.shape_formulas.insert(id, crate::project::ShapeFormulas { values, anchor: Datum::Centre });
        }),
    ]
}

/// The person's report: copies with variables did nothing to a text that wasn't alone. Whatever
/// was done to it, each copy has its own words, where the first has its own.
#[test]
fn a_text_is_filled_in_whatever_it_is_with() {
    let cases =
        [(1.0, "", "{a}", ["2", "3"]), (0.0, "n\nX\nYY", "##n##", ["X", "YY"]), (2.0, "n\nX\nYY", "N {a}-##n##!", ["N 3-X!", "N 5-YY!"])];
    for (done, act) in ways() {
        for (step, data, words, wanted) in cases {
            let (mut h, frame, text) = framed(words);
            h.state_mut().work.selection.shapes = vec![frame, text];
            act(h.state_mut());
            h.run();
            let first = texts(h.state()).remove(0);
            copies(&mut h, step, data);
            let now = texts(h.state());
            let said: Vec<&str> = now.iter().filter_map(Vector::words).collect();
            assert_eq!(said, [words, wanted[0], wanted[1]], "{done}, {words}");
            // As the first one would be with those words, 10 further across for each copy.
            for (k, v) in now[1..].iter().enumerate() {
                let mut wanted = first.clone();
                wanted.set_words(v.words().unwrap().into());
                wanted.shift(10.0 * (k + 1) as f64, 0.0);
                if done == "tied by a rule" {
                    // The rule puts it back over the frame's corner, whatever its length.
                    assert!(geom::map_between(&wanted.paths, &v.paths, 1e-5).is_some(), "{done}, {words}");
                } else {
                    assert!(geom::same_points(&v.paths, &wanted.paths, 1e-5), "{done}, {words}: where it should be");
                }
            }
        }
    }
}

/// Groups copied keep their fill in: what is cut is what's shown.
#[test]
fn the_lines_of_a_copied_group_are_its_members() {
    let (mut h, frame, text) = framed("{a}");
    let a = h.state_mut();
    a.work.selection.shapes = vec![frame, text];
    a.group_selected();
    a.turn_selected(30.0);
    h.run();
    copies(&mut h, 9.0, "");
    for v in &h.state().work.doc.vectors {
        let members = v.members_now().expect("a group whose lines are its members'");
        let lines: Vec<Path> = members.iter().flat_map(|m| m.paths.clone()).collect();
        assert!(geom::same_points(&lines, &v.paths, 1e-9));
    }
}

/// Several texts, and a piece: each copy is a piece of its own.
#[test]
fn copies_of_a_piece_with_several_texts_are_pieces_of_their_own() {
    let (mut h, frame, text) = framed("{a}");
    let a = h.state_mut();
    let more = Prim::Text { at: [4.5, 2.6], height: 0.5, text: "##n##".into(), style: Default::default() };
    let more = a.work.doc.add_vector(more.paths(), more);
    a.work.selection.shapes = vec![frame, text, more];
    a.make_piece();
    h.run();
    copies(&mut h, 1.0, "n\nX\nY");
    let a = h.state();
    let said: Vec<String> = texts(a).iter().filter_map(|v| v.words().map(str::to_string)).collect();
    assert_eq!(said, ["{a}", "##n##", "2", "X", "3", "Y"]);
    let mut pieces: Vec<u64> = a.work.doc.vectors.iter().filter_map(|v| v.piece).collect();
    pieces.dedup();
    assert_eq!(pieces.len(), 3, "{pieces:?}");
}

/// A text set on a curve is filled in too, on the copy of its curve.
#[test]
fn a_text_on_a_curve_is_filled_in() {
    let (mut h, frame, text) = framed("N {a}");
    let a = h.state_mut();
    a.work.doc.vectors.retain(|v| v.id() != frame);
    let line = a.work.doc.add_vector(vec![Path::open(vec![[2.0, 6.0], [8.0, 6.0]])], Prim::Free);
    a.work.selection.shapes = vec![text, line];
    a.start_xform(Xform::TextOnCurve);
    a.apply_xform();
    a.drawing.in_hand.form = LeftForm::None;
    a.work.selection.shapes = vec![text, line];
    h.run();
    copies(&mut h, 1.0, "");
    h.run();
    let a = h.state();
    let set: Vec<(&str, u64)> =
        a.work.doc.vectors.iter().filter_map(|v| v.on_curve.as_ref()).map(|on| (on.text.as_str(), on.curve)).collect();
    assert_eq!(set.iter().map(|s| s.0).collect::<Vec<_>>(), ["N {a}", "N 2", "N 3"]);
    assert!(set[0].1 != set[1].1 && set[1].1 != set[2].1, "each on its own curve: {set:?}");
}

/// When nothing can change from copy to copy, the window says why.
#[test]
fn the_window_says_why_copies_come_out_alike() {
    let (mut h, frame, text) = framed("{b} and {n}");
    h.state_mut().work.selection.shapes = vec![frame, text];
    h.state_mut().open_var_copy();
    h.state_mut().shape_windows.var_copy.as_mut().unwrap().copies.data = "n\nX".into();
    h.run();
    assert!(h.query_by_label("The document has no variable called b: its place in the text stays as it is.").is_some());
    assert!(h.query_by_label("n is a column of the data: write ##n## in the text.").is_some());
    h.state_mut().work.selection.shapes = vec![frame];
    h.run();
    assert!(h.query_by_label_contains("Nothing selected changes from copy to copy").is_some());
}

/// Plates fill a text inside a group, where the group is.
#[test]
fn plates_fill_a_text_in_a_group() {
    let (mut h, frame, text) = framed("Name");
    let a = h.state_mut();
    a.work.selection.shapes = vec![frame, text];
    a.group_selected();
    a.turn_selected(90.0);
    a.open_plates();
    let mut f = a.shape_windows.plates.take().unwrap();
    f.plates.data = "Anna\nBo".into();
    (f.plates.across, f.plates.down, f.plates.auto_count) = (2, 1, false);
    f.plates.texts[0].2 = crate::project::series::plates::Fill::Column(0);
    a.make_plates(&f).unwrap();
    let said: Vec<String> = texts(a).iter().filter_map(|v| v.words().map(str::to_string)).collect();
    assert_eq!(said, ["Anna", "Bo"]);
    let turned: Vec<bool> = a.work.doc.vectors.iter().map(|v| v.members_now().unwrap()[1].paths.len() > 1).collect();
    assert_eq!(turned.len(), 2);
}
