//! The toolpaths over the drawing: thin lines with arrows for their direction and a mark where each starts.

use super::tabs::paint_tabs;
use super::Camera2d;
use crate::cam::toolpath::Op;
use crate::project::{Doc, Toolpath};
use crate::ui::app::{Machining, RightMode, Work};
use crate::ui::theme;
use egui::{vec2, Color32, Pos2, Rect, Stroke, StrokeKind};

/// How far apart the direction arrows are drawn along a toolpath, in pixels on screen.
const ARROW_SPACING: f32 = 72.0;

/// Moves shorter than this on the screen, in pixels, don't show: they are joined to the next.
pub(crate) const MOST_UNSEEN_PIXELS: f32 = 1.5;

pub(super) fn paint_toolpaths_2d(camera: &Camera2d, work: &Work, machining: &Machining, painter: &egui::Painter) {
    let view = painter.clip_rect().expand(12.0);
    // The tabs of the toolpath being set up, where they will be, while its form is open.
    if let RightMode::Op { op, .. } = &machining.right {
        if op.tabs {
            paint_tabs(camera, painter, op, &crate::cam::toolpath::tabs_to_show(op), view);
            if machining.tp_list.placing_tabs {
                placing_tabs_banner(painter, painter.clip_rect());
            }
        }
        // A moulding being set up: the strip each rail carves, and its profile picked out.
        if op.kind == crate::cam::toolpath::OpKind::Moulding {
            paint_moulding_setup(camera, work, painter, op);
        }
    }
    for tp in work.doc.toolpaths.iter().filter(|t| t.visible && work.doc.side().has_toolpath(t)) {
        paint_toolpath_lines(camera, painter, tp, view);
        if tp.op.tabs {
            paint_tabs(camera, painter, &tp.op, &tp.op.tab_spots, view);
        }
        if let Some(i) = tp.moves().iter().position(|m| !m.rapid) {
            let start = tp.moves()[i.saturating_sub(1)].p;
            let r = Rect::from_center_size(camera.to_screen([start[0], start[1]]), vec2(8.0, 8.0));
            painter.rect_filled(r, 0.0, Color32::from_rgb(46, 160, 72));
            painter.rect_stroke(r, 0.0, Stroke::new(1.0, theme::SHEET_INK), StrokeKind::Inside);
        }
    }
}

/// Filled: each cut of the shown toolpaths as wide as its tool, to see what will be taken away.
pub(super) fn paint_solid_previews(camera: &Camera2d, doc: &Doc, painter: &egui::Painter) {
    for tp in doc.toolpaths.iter().filter(|t| t.visible && doc.side().has_toolpath(t)) {
        let width = (tp.op.tool.dia as f32 * camera.scale).max(1.0);
        let fill = Color32::from_rgba_unmultiplied(196, 96, 96, 70);
        let mut run: Vec<Pos2> = Vec::new();
        for m in crate::cam::toolpath::working_moves(tp.moves()) {
            let q = camera.to_screen([m.p[0], m.p[1]]);
            if m.rapid {
                if run.len() >= 2 {
                    painter.add(egui::Shape::line(std::mem::take(&mut run), Stroke::new(width, fill)));
                }
                run.clear();
            }
            if run.last().is_none_or(|l| (*l - q).length() >= MOST_UNSEEN_PIXELS) {
                run.push(q);
            }
        }
        if run.len() >= 2 {
            painter.add(egui::Shape::line(run, Stroke::new(width, fill)));
        }
    }
}

/// A moulding being set up: the strip each rail carves, dashed, and its profile.
fn paint_moulding_setup(camera: &Camera2d, work: &Work, painter: &egui::Painter, op: &Op) {
    let mut shaped = op.clone();
    shaped.paths = work.doc.vectors.op_paths(op, &work.selection.shapes, work.doc.model());
    let edge = egui::Stroke::new(1.2, theme::HUE_AMBER());
    for band in crate::cam::toolpath::moulding_band(&shaped) {
        for side in band {
            let pts: Vec<Pos2> = side.iter().map(|q| camera.to_screen(*q)).collect();
            painter.add(egui::Shape::dashed_line(&pts, edge, 6.0, 4.0));
        }
    }
    if let Some((profile, _)) = crate::cam::toolpath::moulding_parts(&shaped) {
        let mut pts: Vec<Pos2> = profile.pts.iter().map(|q| camera.to_screen(*q)).collect();
        if profile.closed {
            pts.extend(pts.first().copied());
        }
        painter.add(egui::Shape::line(pts, egui::Stroke::new(2.5, theme::HUE_AMBER())));
    }
}

/// One toolpath's cutting moves as lines, with arrows showing which way the tool goes.
fn paint_toolpath_lines(camera: &Camera2d, painter: &egui::Painter, tp: &Toolpath, view: Rect) {
    let line = Stroke::new(1.0, Color32::from_rgb(196, 96, 96));
    let mut drawn = std::collections::HashSet::new();
    let mut line_points: Vec<Pos2> = Vec::new();
    let mut at_screen: Option<Pos2> = None;
    let mut run = ARROW_SPACING / 2.0;
    let flush = |points: &mut Vec<Pos2>| {
        if points.len() >= 2 {
            painter.add(egui::Shape::line(std::mem::take(points), line));
        } else {
            points.clear();
        }
    };
    for m in crate::cam::toolpath::working_moves(tp.moves()) {
        let q = camera.to_screen([m.p[0], m.p[1]]);
        if m.rapid {
            flush(&mut line_points);
            run = ARROW_SPACING / 2.0;
            at_screen = Some(q);
            continue;
        }
        let Some(p) = at_screen else {
            at_screen = Some(q);
            continue;
        };
        // What can't be seen isn't drawn: moves too small to show, and those off the screen.
        let d = q - p;
        let len = d.length();
        if len < MOST_UNSEEN_PIXELS {
            continue;
        }
        at_screen = Some(q);
        if off_to_one_side(p, q, view) {
            flush(&mut line_points);
            continue;
        }
        if line_points.is_empty() {
            line_points.push(p);
        }
        line_points.push(q);
        run = paint_arrows_along(painter, p, q, run, &mut drawn);
    }
    flush(&mut line_points);
}

/// Whether a line can't cross the view, both its ends being beyond the same edge.
pub(crate) fn off_to_one_side(p: Pos2, q: Pos2, view: Rect) -> bool {
    (p.x < view.left() && q.x < view.left())
        || (p.x > view.right() && q.x > view.right())
        || (p.y < view.top() && q.y < view.top())
        || (p.y > view.bottom() && q.y > view.bottom())
}

/// The arrows along one move from `p` to `q`, the first `run` pixels in; gives how far into the
/// next move its first arrow goes. Passes stacked at the same place share their arrows (`drawn`).
fn paint_arrows_along(painter: &egui::Painter, p: Pos2, q: Pos2, run: f32, drawn: &mut std::collections::HashSet<(i32, i32)>) -> f32 {
    let arrow = Stroke::new(1.0, theme::SHEET_INK);
    let d = q - p;
    let len = d.length();
    let dir = d / len;
    let side = vec2(-dir.y, dir.x);
    let mut along = run;
    while along <= len {
        let at = p + dir * along;
        // Passes stacked at the same place share their arrows.
        if drawn.insert(((at.x / (ARROW_SPACING * 0.6)) as i32, (at.y / (ARROW_SPACING * 0.6)) as i32)) {
            painter.line_segment([at - dir * 5.0 + side * 3.5, at], arrow);
            painter.line_segment([at - dir * 5.0 - side * 3.5, at], arrow);
        }
        along += ARROW_SPACING;
    }
    along - len
}

/// The words across the top of the drawing while tabs are put by hand, so the mode is plain to see
/// where the clicks go.
fn placing_tabs_banner(painter: &egui::Painter, view: egui::Rect) {
    let words = painter.layout_no_wrap(
        crate::i18n::tr("Placing tabs: click a shape to add one, a tab to take it off").to_string(),
        egui::FontId::proportional(14.0),
        crate::ui::theme::ON_ACCENT,
    );
    let at = egui::pos2(view.center().x - words.size().x / 2.0, view.top() + 12.0);
    let back = egui::Rect::from_min_size(at, words.size()).expand2(egui::vec2(12.0, 6.0));
    painter.rect_filled(back, 6.0, crate::ui::theme::ACCENT);
    painter.galley(at, words, crate::ui::theme::ON_ACCENT);
}
