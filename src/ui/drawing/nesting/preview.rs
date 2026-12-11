//! What nesting would lay out, shown while its form is open.

use crate::geom::Path;
use crate::project::nesting::NestParts;
use crate::ui::app::{LeftForm, ToolInHand, Work, Xform};
use crate::ui::drawing::canvas::Camera2d;

impl ToolInHand {
    /// The parts nesting would lay out, and their holes, while its form is open.
    pub(in crate::ui::drawing) fn paint_nest_parts(&self, work: &Work, camera: &Camera2d, painter: &egui::Painter) {
        let found = self.form.nest_parts(work);
        let draw = |paths: &[Path], colour: egui::Color32| {
            for p in paths {
                let mut line: Vec<egui::Pos2> = p.pts.iter().map(|q| camera.to_screen(*q)).collect();
                line.push(line[0]);
                painter.add(egui::Shape::line(line, egui::Stroke::new(2.5, colour)));
            }
        };
        draw(&found.outlines, crate::ui::theme::ACCENT);
        draw(&found.holes, crate::ui::theme::NEST_HOLE);
        for p in found.sheet.iter().flatten().filter(|p| p.pts.len() > 1) {
            let mut line: Vec<egui::Pos2> = p.pts.iter().map(|q| camera.to_screen(*q)).collect();
            line.push(line[0]);
            let stroke = egui::Stroke::new(2.5, crate::ui::theme::MUTED());
            painter.extend(crate::ui::drawing::canvas::dashed_within(&line, stroke, 8.0, 5.0, painter.clip_rect()));
        }
    }
}

impl LeftForm {
    /// What nesting would lay out, for showing before it's done: each part's outlines and its holes,
    /// and how many chosen shapes hold nothing closed.
    pub(in crate::ui::drawing) fn nest_parts(&self, work: &Work) -> NestParts {
        let LeftForm::Xform(f) = self else { return NestParts::default() };
        if f.kind != Xform::Nest {
            return NestParts::default();
        }
        NestParts::among(&work.doc.vectors, &work.selection.shapes, f.into_boundary, work.selection.adjust_piece)
    }
}
