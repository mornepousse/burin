//! The grid: its spacing at this zoom, and its lines.

use super::View2dState;
use crate::project::Doc;
use crate::ui::theme;
use egui::{pos2, Rect, Stroke};

/// Fine and bold grid lines across the whole view, tuned to read on the sheet and around it.
pub(super) fn paint_grid(view2d: &View2dState, doc: &Doc, painter: &egui::Painter, rect: Rect, sheet: Rect) {
    let (fine, bold_step) = view2d.grid_drawn_steps();
    // Every this many fine lines is a bold one: five, or the set spacing when it is cut finer.
    let every = ((bold_step / fine).round() as i64).max(1);
    let (lo, hi) = (view2d.camera.to_world(rect.left_bottom()), view2d.camera.to_world(rect.right_top()));
    // The grid counts from the X/Y zero, like the rulers.
    let zero = doc.job.origin();
    let on_sheet = painter.with_clip_rect(sheet.intersect(rect));
    let colours = |bold: bool, paper: bool| match (bold, paper) {
        (false, true) => theme::GRID_FINE,
        (true, true) => theme::GRID_BOLD,
        (false, false) => theme::GRID_FINE_DARK(),
        (true, false) => theme::GRID_BOLD_DARK(),
    };
    for paper in [false, true] {
        let target = if paper { &on_sheet } else { painter };
        for bold in [false, true] {
            let stroke = Stroke::new(1.0, colours(bold, paper));
            let mut i = ((lo[0] - zero[0]) / fine).floor() as i64;
            while zero[0] + i as f64 * fine <= hi[0] {
                if (i.rem_euclid(every) == 0) == bold {
                    let x = view2d.camera.to_screen([zero[0] + i as f64 * fine, 0.0]).x.round() + 0.5;
                    target.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], stroke);
                }
                i += 1;
            }
            let mut j = ((lo[1] - zero[1]) / fine).floor() as i64;
            while zero[1] + j as f64 * fine <= hi[1] {
                if (j.rem_euclid(every) == 0) == bold {
                    let y = view2d.camera.to_screen([0.0, zero[1] + j as f64 * fine]).y.round() + 0.5;
                    target.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], stroke);
                }
                j += 1;
            }
        }
    }
}
