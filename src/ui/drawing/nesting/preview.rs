//! What nesting would lay out, shown while its form is open.

use crate::geom::Path;
use crate::project::nesting::NestParts;
use crate::ui::app::{App, LeftForm, Xform};

impl App {
    /// What nesting would lay out, for showing before it's done: each part's outlines and its holes,
    /// and how many chosen shapes hold nothing closed.
    pub(in crate::ui::drawing) fn nest_parts(&self) -> NestParts {
        let LeftForm::Xform(f) = &self.drawing.left else { return NestParts::default() };
        if f.kind != Xform::Nest {
            return NestParts::default();
        }
        NestParts::among(&self.work.doc.vectors, &self.work.selection.shapes, f.into_boundary, self.work.selection.adjust_piece)
    }

    /// The parts nesting would lay out, and their holes, while its form is open.
    pub(in crate::ui::drawing) fn paint_nest_parts(&self, painter: &egui::Painter) {
        let found = self.nest_parts();
        let draw = |paths: &[Path], colour: egui::Color32| {
            for p in paths {
                let mut line: Vec<egui::Pos2> = p.pts.iter().map(|q| self.drawing.view2d.to_screen(*q)).collect();
                line.push(line[0]);
                painter.add(egui::Shape::line(line, egui::Stroke::new(2.5, colour)));
            }
        };
        draw(&found.outlines, crate::ui::theme::ACCENT);
        draw(&found.holes, crate::ui::theme::NEST_HOLE);
        for p in found.sheet.iter().flatten().filter(|p| p.pts.len() > 1) {
            let mut line: Vec<egui::Pos2> = p.pts.iter().map(|q| self.drawing.view2d.to_screen(*q)).collect();
            line.push(line[0]);
            let stroke = egui::Stroke::new(2.5, crate::ui::theme::MUTED());
            painter.extend(crate::ui::drawing::canvas::dashed_within(&line, stroke, 8.0, 5.0, painter.clip_rect()));
        }
    }
}
