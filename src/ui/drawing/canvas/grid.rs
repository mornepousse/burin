//! The grid: its spacing at this zoom, and its lines.

use crate::geom::{self};
use crate::ui::app::App;
use crate::ui::theme;
use egui::{pos2, Rect, Stroke};

impl App {
    /// The grid's fine and bold spacings at this zoom, in job units.
    pub(crate) fn grid_steps(&self) -> (f64, f64) {
        if self.drawing.view2d.grid_spacing > 0.0 {
            return (self.drawing.view2d.grid_spacing, self.drawing.view2d.grid_spacing * 5.0);
        }
        let fine = geom::nice_step(16.0 / self.drawing.view2d.scale as f64);
        (fine, fine * 5.0)
    }

    /// The spacing the grid is drawn at: a set spacing, five times over as often as needed so the
    /// lines stay at least 6 pixels apart when zoomed out.
    fn grid_drawn_steps(&self) -> (f64, f64) {
        let (mut fine, _) = self.grid_steps();
        while fine * (self.drawing.view2d.scale as f64) < 6.0 && fine > 0.0 {
            fine *= 5.0;
        }
        (fine, fine * 5.0)
    }

    /// Fine and bold grid lines across the whole view, tuned to read on the sheet and around it.
    pub(super) fn paint_grid(&self, painter: &egui::Painter, rect: Rect, sheet: Rect) {
        let (fine, _) = self.grid_drawn_steps();
        let (lo, hi) = (self.to_world(rect.left_bottom()), self.to_world(rect.right_top()));
        // The grid counts from the X/Y zero, like the rulers.
        let zero = self.work.doc.job.origin();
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
                    if (i.rem_euclid(5) == 0) == bold {
                        let x = self.to_screen([zero[0] + i as f64 * fine, 0.0]).x.round() + 0.5;
                        target.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], stroke);
                    }
                    i += 1;
                }
                let mut j = ((lo[1] - zero[1]) / fine).floor() as i64;
                while zero[1] + j as f64 * fine <= hi[1] {
                    if (j.rem_euclid(5) == 0) == bold {
                        let y = self.to_screen([0.0, zero[1] + j as f64 * fine]).y.round() + 0.5;
                        target.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], stroke);
                    }
                    j += 1;
                }
            }
        }
    }
}
