//! Dimensions drawn on the sheet, and the handles that change one once it's drawn: its two ends,
//! how far its line stands from them, and where its text is.

use super::types::Drag;
use crate::geom::{self, P};
use crate::project::dimension::{dot, left_of, Mark, Span};
use crate::project::Vector;
use crate::ui::app::{DrawingBoard, LeftForm, Tool2, Work, Xform};
use crate::ui::theme;
use egui::{Color32, Painter, Pos2, Rect, Stroke, StrokeKind};

mod types;

pub(crate) use types::{Grip, Pull};

/// Draws a dimension again with the handle held now at `to`: whether that changed it.
fn pull_dimension(work: &mut Work, pull: &Pull, to: P) -> bool {
    let Some(i) = work.doc.vectors.iter().position(|v| v.id() == pull.id) else { return false };
    let Some(mut mark) = work.doc.vectors[i].dimension.as_deref().cloned() else { return false };
    let was = pull.span;
    let span = match pull.grip {
        Grip::From => was.between(to, was.b, &mark),
        Grip::To => was.between(was.a, to, &mark),
        Grip::Line => Some(Span { off: dot([to[0] - was.a[0], to[1] - was.a[1]], left_of(was.dir)), ..was }),
        Grip::Text => {
            let (read, moved) = (was.reading(), [to[0] - pull.start[0], to[1] - pull.start[1]]);
            mark.place = [pull.place[0] + dot(moved, read) / was.size, pull.place[1] + dot(moved, left_of(read)) / was.size];
            Some(was)
        }
    };
    let Some(span) = span else { return false };
    let paths = span.paths(&mark);
    if paths == work.doc.vectors[i].paths {
        return false;
    }
    if !pull.changed {
        work.checkpoint();
    }
    work.doc.vectors[i].paths = paths;
    work.doc.vectors[i].dimension = Some(Box::new(mark));
    work.dirty = true;
    let unit = work.doc.job.units.word();
    work.notices.status = tf!("Dimension: {} {}", work.doc.job.shown(span.length()), unit);
    true
}

/// The dimension a shape is, if it's one.
fn dimension_of(v: &Vector) -> Option<(&Mark, Span)> {
    Some((v.dimension.as_deref()?, Span::of(&v.paths)?))
}

/// The dimension whose handles show: the only shape chosen.
fn chosen_dimension<'a>(board: &DrawingBoard, work: &'a Work) -> Option<(u64, &'a Mark, Span)> {
    let [only] = work.selection.shapes.as_slice() else { return None };
    let ready = match &board.in_hand.form {
        LeftForm::None => work.selection.handles_on.as_deref() != Some(work.selection.shapes.as_slice()),
        LeftForm::Xform(f) => f.kind == Xform::Dimension,
        _ => false,
    };
    if board.in_hand.tool != Tool2::Select || !ready {
        return None;
    }
    let v = work.doc.vectors.iter().find(|v| v.id() == *only)?;
    dimension_of(v).map(|(mark, span)| (v.id(), mark, span))
}

/// The chosen dimension's handles, on the screen. While more dimensions are being drawn, its ends
/// have none: the next one often starts right there.
pub(in crate::ui) fn dimension_handles(board: &DrawingBoard, work: &Work) -> Vec<(Grip, Pos2)> {
    let Some((id, _, span)) = chosen_dimension(board, work) else { return Vec::new() };
    let (p, q) = span.line();
    let mut out = Vec::new();
    if matches!(board.in_hand.form, LeftForm::None) {
        out.push((Grip::From, board.view2d.camera.to_screen(span.a)));
        out.push((Grip::To, board.view2d.camera.to_screen(span.b)));
    }
    out.push((Grip::Line, board.view2d.camera.to_screen([(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0])));
    let v = work.doc.vectors.iter().find(|v| v.id() == id);
    if let Some((lo, hi)) = v.and_then(|v| geom::bbox(v.paths.get(5..)?)) {
        out.push((Grip::Text, board.view2d.camera.to_screen([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0])));
    }
    out
}

pub(super) fn paint_dimension_handles(board: &DrawingBoard, work: &Work, painter: &Painter) {
    let edge = Stroke::new(1.5, theme::ACCENT);
    for (grip, at) in dimension_handles(board, work) {
        match grip {
            Grip::From | Grip::To => {
                painter.circle(at, 4.5, Color32::WHITE, edge);
            }
            Grip::Line => {
                let r = egui::vec2(5.5, 5.5);
                let corners =
                    vec![at - egui::vec2(0.0, r.y), at + egui::vec2(r.x, 0.0), at + egui::vec2(0.0, r.y), at - egui::vec2(r.x, 0.0)];
                painter.add(egui::Shape::convex_polygon(corners, Color32::WHITE, edge));
            }
            Grip::Text => {
                let r = Rect::from_center_size(at, egui::vec2(8.0, 8.0));
                painter.rect(r, 1.5, Color32::WHITE, edge, StrokeKind::Middle);
            }
        }
    }
}

/// Changes the chosen dimension by dragging one of its handles: whether the pointer was taken
/// up by that.
pub(super) fn drag_dimension(
    board: &mut DrawingBoard,
    work: &mut Work,
    response: &egui::Response,
    pointer: Option<Pos2>,
    press: Option<Pos2>,
) -> bool {
    let under = |board: &DrawingBoard, work: &Work, at: Pos2| {
        dimension_handles(board, work).into_iter().find(|(_, h)| (*h - at).length() < 8.0).map(|(g, _)| g)
    };
    if response.hover_pos().is_some_and(|p| under(board, work, p).is_some()) {
        response.ctx.set_cursor_icon(egui::CursorIcon::Grab);
    }
    if let Some((at, grip)) = press.and_then(|p| Some((p, under(board, work, p)?))) {
        if let Some((id, mark, span)) = chosen_dimension(board, work) {
            let pull = Pull { id, grip, start: board.view2d.camera.to_world(at), span, place: mark.place, changed: false };
            board.view2d.drag = Drag::Dimension(Box::new(pull));
        }
    }
    let Drag::Dimension(pull) = &board.view2d.drag else { return false };
    let pull = Pull::clone(pull);
    if let Some(p) = pointer {
        let raw = board.view2d.camera.to_world(p);
        let to = if pull.grip == Grip::Text { raw } else { board.view2d.snapped(work, raw) };
        if pull_dimension(work, &pull, to) && !pull.changed {
            board.view2d.drag = Drag::Dimension(Box::new(Pull { changed: true, ..pull }));
        }
    }
    if response.drag_stopped() {
        board.view2d.drag = Drag::None;
    }
    true
}
