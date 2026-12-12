//! Warnings about the codes that toolpaths cut.

use super::*;
use crate::codes::{Code, CodeKind, CodeRemark};
use crate::model3d::relief::ToolKind;
use crate::project::toolpaths::{check_codes, Level};

/// A code 42 mm wide (a QR code of 21 squares and 8 of empty room), chosen: squares of 1.45 mm.
fn job_with(text: &str) -> App {
    let mut a = new_job();
    a.work.doc.job.units = crate::project::Units::Mm;
    a.work.doc.job.set_width(100.0);
    a.work.doc.job.set_height(100.0);
    a.work.doc.job.set_thickness(10.0);
    let prim = Prim::Code { at: [10.0, 10.0], code: Code::new(CodeKind::Qr, text, 42.0) };
    let id = a.work.doc.add_vector(prim.paths(), prim);
    a.work.selection.shapes = vec![id];
    a
}

/// Pockets what is chosen with a flat tool so wide, and what is said about it.
fn pocketed(a: &mut App, wide: f64) -> Vec<(Level, String)> {
    let mut tool = crate::cam::toolpath::default_tools().into_iter().find(|t| t.metric && t.kind == ToolKind::EndMill).unwrap();
    (tool.dia, tool.pass_depth) = (wide, 1.0);
    let op = crate::cam::toolpath::blank_op(OpKind::Pocket, "Code".into(), tool, 0.5, Vec::new());
    a.machining.right = RightMode::Op { op: Box::new(op), editing: None, tab: 0, error: None };
    a.calculate_op();
    let tp = a.work.doc.toolpaths.last().expect("calculated");
    check_codes(&a.work.doc, tp).into_iter().map(|f| (f.level, f.text)).collect()
}

fn danger(remark: CodeRemark) -> (Level, String) {
    (Level::Danger, remark.text().into())
}

#[test]
fn a_tool_too_wide_for_a_code_is_pointed_out() {
    let mut a = job_with("A-0001");
    assert_eq!(pocketed(&mut a, 1.6), [danger(CodeRemark::TooFine)]);
    assert_eq!(a.work.notices.message.take().as_deref(), Some(CodeRemark::TooFine.text()));
    assert_eq!(pocketed(&mut a, 1.0), [], "a small tool finishes what the large one left");
    assert_eq!(a.work.notices.message, None);
    assert_eq!(check_codes(&a.work.doc, &a.work.doc.toolpaths[0]), [], "and nothing is said of the large one now");
}

#[test]
fn a_mark_left_in_a_code_is_pointed_out() {
    let mut a = job_with("A-{a}");
    assert_eq!(pocketed(&mut a, 1.0), [danger(CodeRemark::Unfilled)]);
    assert_eq!(a.work.notices.message.as_deref(), Some(CodeRemark::Unfilled.text()));
}

/// Made smaller in a group, or mirrored: the code as it stands is what is looked at.
#[test]
fn a_code_in_a_group_is_looked_at_as_it_stands() {
    let mut a = job_with("A-0001");
    let frame = Prim::Rect { c: [31.0, 31.0], w: 50.0, h: 50.0, corner: 0.0 };
    let frame = a.work.doc.add_vector(frame.paths(), frame);
    a.work.selection.shapes.push(frame);
    a.group_selected();
    a.work.map_selected(|p| [-0.5 * p[0] + 80.0, 0.5 * p[1]]);
    let mirrored = (Level::Check, CodeRemark::Mirrored.text().to_string());
    assert_eq!(pocketed(&mut a, 1.0), [mirrored, danger(CodeRemark::TooFine)]);
}
