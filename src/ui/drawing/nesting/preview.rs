//! What nesting would lay out, shown while its form is open.

use crate::geom::{self, Path, P};
use crate::ui::app::{App, LeftForm, Xform};

/// What nesting would lay out, as `nest_parts` finds it.
#[derive(Default)]
pub(in crate::ui::drawing) struct NestParts {
    pub parts: usize,
    pub left_out: usize,
    outlines: Vec<Path>,
    pub holes: Vec<Path>,
    /// The outline to nest in, when one was chosen.
    sheet: Option<Vec<Path>>,
}

impl App {
    /// What nesting would lay out, for showing before it's done: each part's outlines and its holes,
    /// and how many chosen shapes hold nothing closed.
    pub(in crate::ui::drawing) fn nest_parts(&self) -> NestParts {
        let mut out = NestParts::default();
        let LeftForm::Xform(f) = &self.left else { return out };
        if f.kind != Xform::Nest {
            return out;
        }
        let mut items = self.selection_in_click_order();
        if f.into_boundary {
            out.sheet = items.pop().map(|v| v.paths);
        }
        for b in self.blocks(&items, None) {
            let shapes = self.doc.vectors.iter().filter(|v| b.ids.contains(&v.id));
            let closed: Vec<&Path> = shapes.flat_map(|v| v.paths.iter()).filter(|p| p.closed && p.pts.len() > 2).collect();
            if closed.is_empty() {
                out.left_out += 1;
                continue;
            }
            out.parts += 1;
            let boxes: Vec<Option<(P, P)>> = closed.iter().map(|p| geom::bbox(std::slice::from_ref(*p))).collect();
            for (k, p) in closed.iter().enumerate() {
                // Inside an odd number of the others, it's a hole.
                let at = p.pts[0];
                let around = closed.iter().enumerate().filter(|(o, q)| {
                    let near = |(lo, hi): (P, P)| at[0] >= lo[0] && at[0] <= hi[0] && at[1] >= lo[1] && at[1] <= hi[1];
                    *o != k && boxes[*o].is_some_and(near) && geom::inside_even_odd(std::iter::once(**q), at)
                });
                if around.count() % 2 == 1 {
                    out.holes.push((*p).clone());
                } else {
                    out.outlines.push((*p).clone());
                }
            }
        }
        out
    }

    /// The parts nesting would lay out, and their holes, while its form is open.
    pub(in crate::ui::drawing) fn paint_nest_parts(&self, painter: &egui::Painter) {
        let found = self.nest_parts();
        let draw = |paths: &[Path], colour: egui::Color32| {
            for p in paths {
                let mut line: Vec<egui::Pos2> = p.pts.iter().map(|q| self.to_screen(*q)).collect();
                line.push(line[0]);
                painter.add(egui::Shape::line(line, egui::Stroke::new(2.5, colour)));
            }
        };
        draw(&found.outlines, crate::ui::theme::ACCENT);
        draw(&found.holes, crate::ui::theme::NEST_HOLE);
        for p in found.sheet.iter().flatten().filter(|p| p.pts.len() > 1) {
            let mut line: Vec<egui::Pos2> = p.pts.iter().map(|q| self.to_screen(*q)).collect();
            line.push(line[0]);
            let stroke = egui::Stroke::new(2.5, crate::ui::theme::MUTED());
            painter.extend(crate::ui::drawing::canvas::dashed_within(&line, stroke, 8.0, 5.0, painter.clip_rect()));
        }
    }
}
