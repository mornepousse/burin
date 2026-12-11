//! The shapes as drawn: each in its look, readable on the sheet and on the bench around it.

use super::dashes::dashed_within;
use crate::geom::{self, Path};
use crate::ui::app::App;
use crate::ui::theme;
use egui::{vec2, Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, StrokeKind};

/// How one path of a shape is drawn.
#[derive(Clone, Copy)]
enum PathLook {
    Chosen,
    PieceMate,
    Construction,
    Plain,
}

impl App {
    /// Every visible shape in its own look: chosen ones dashed, the rest by layer colour.
    pub(super) fn paint_vectors(&self, painter: &egui::Painter, sheet: Rect) {
        let in_selected_piece: std::collections::HashSet<u64> =
            self.work.doc.vectors.with_their_pieces(&self.work.selection.shapes).into_iter().collect();
        let all_chosen = self.work.selection.chosen();
        for v in self.visible_vectors() {
            let chosen = all_chosen.has(v.id);
            let piece_mate = !chosen && in_selected_piece.contains(&v.id);
            let colour = self.work.doc.layers.get(v.layer).map_or([24, 26, 30], |l| l.color);
            // Lines under rules show how settled they are: blue can still move, red disagrees.
            let colour = match (self.drawing.rules.conflict, self.drawing.rules.defined.get(&v.id)) {
                (true, Some(_)) => [200, 50, 40],
                (_, Some(false)) => [28, 92, 196],
                _ => colour,
            };
            let line = Stroke::new(1.0, Color32::from_rgb(colour[0], colour[1], colour[2]));
            let look = if chosen {
                PathLook::Chosen
            } else if piece_mate {
                PathLook::PieceMate
            } else if v.construction {
                PathLook::Construction
            } else {
                PathLook::Plain
            };
            for p in &v.paths {
                self.paint_vector_path(painter, sheet, p, look, line);
            }
        }
    }

    fn paint_vector_path(&self, painter: &egui::Painter, sheet: Rect, p: &Path, look: PathLook, line: Stroke) {
        let mut pts = self.drawing.view2d.on_screen(p);
        match look {
            PathLook::Chosen => {
                let dash = Stroke::new(1.2, theme::PICK);
                if p.closed && !pts.is_empty() {
                    pts.push(pts[0]);
                }
                // Too small for dashes to show.
                let reach = Rect::from_points(&pts);
                if reach.width().max(reach.height()) < 12.0 {
                    painter.add(Shape::line(pts, dash));
                    return;
                }
                painter.extend(dashed_within(&pts, dash, 4.0, 3.0, painter.clip_rect()));
            }
            PathLook::PieceMate => {
                if p.closed && !pts.is_empty() {
                    pts.push(pts[0]);
                }
                painter.add(Shape::line(pts, Stroke::new(1.6, theme::PIECE)));
            }
            PathLook::Construction => {
                if p.closed && !pts.is_empty() {
                    pts.push(pts[0]);
                }
                painter.extend(dashed_within(&pts, Stroke::new(1.0, theme::CONSTRUCTION), 9.0, 4.0, painter.clip_rect()));
            }
            PathLook::Plain => {
                // On the sheet a line keeps its layer's colour (the ground is white
                // all round). Off the sheet the ground is the bench's, dark
                // in the dark look: a black or dark blue layer vanished there (a big job
                // of the person's drawn over 17 m). There the line is drawn in its colour
                // made readable on that ground, then again in its own colour within the sheet.
                let reach = pts.iter().fold(Rect::NOTHING, |r, q| r.union(Rect::from_min_max(*q, *q)));
                let shape = |stroke: Stroke| {
                    if p.closed {
                        Shape::closed_line(pts.clone(), stroke)
                    } else {
                        Shape::line(pts.clone(), stroke)
                    }
                };
                if sheet.contains_rect(reach) {
                    painter.add(shape(line));
                } else {
                    painter.add(shape(Stroke::new(1.0, readable_on(line.color, theme::WORKSPACE()))));
                    painter.with_clip_rect(painter.clip_rect().intersect(sheet)).add(shape(line));
                }
            }
        }
    }

    /// A frame around each piece with something selected in it.
    pub(super) fn paint_piece_frames(&self, painter: &egui::Painter) {
        let mut pieces: Vec<u64> = self.work.chosen_vectors().filter_map(|v| v.piece).collect();
        pieces.sort_unstable();
        pieces.dedup();
        for piece in pieces {
            let lines = self.work.doc.vectors.iter().filter(|v| v.piece == Some(piece)).flat_map(|v| v.paths.iter());
            let Some((lo, hi)) = geom::bbox(lines) else { continue };
            let (a, b) = (self.drawing.view2d.to_screen(lo), self.drawing.view2d.to_screen(hi));
            let frame = Rect::from_two_pos(a, b).expand(7.0);
            let corners = [frame.left_top(), frame.right_top(), frame.right_bottom(), frame.left_bottom(), frame.left_top()];
            painter.extend(dashed_within(&corners, Stroke::new(1.2, theme::PIECE), 7.0, 4.0, painter.clip_rect()));
            let name = self.work.doc.pieces().name(piece);
            let label = if self.work.selection.adjust_piece { tf!("{}: adjusting", name) } else { name };
            painter.text(frame.left_top() + vec2(2.0, -3.0), Align2::LEFT_BOTTOM, label, FontId::proportional(12.0), theme::PIECE);
        }
    }

    /// What the vector validator found.
    pub(super) fn paint_issues(&self, painter: &egui::Painter) {
        for issue in &self.drawing.issues {
            let colour = match issue.kind {
                crate::project::shapes::IssueKind::ZeroLength => theme::RAPID,
                crate::project::shapes::IssueKind::Overlap => theme::WARNING,
                crate::project::shapes::IssueKind::Intersection => Color32::from_rgb(30, 120, 220),
            };
            let at = self.drawing.view2d.to_screen(issue.at);
            painter.rect_stroke(Rect::from_center_size(at, vec2(9.0, 9.0)), 1.0, Stroke::new(1.6, colour), StrokeKind::Inside);
        }
    }

    pub(super) fn paint_model_outline(&self, painter: &egui::Painter, _model: &crate::model3d::relief::Grid) {
        let line = Stroke::new(1.0, Color32::from_rgb(120, 160, 110));
        for c in self.work.doc.components.iter().filter(|c| self.work.doc.model().has(c)) {
            for p in &c.paths {
                let mut pts: Vec<Pos2> = p.pts.iter().map(|q| self.drawing.view2d.to_screen(*q)).collect();
                if p.closed && !pts.is_empty() {
                    pts.push(pts[0]);
                }
                painter.add(Shape::line(pts, line));
            }
        }
    }
}

/// `colour` as it can be read on `ground`: itself when it stands out by 3 to 1 at least (WCAG's
/// least for lines and large text), otherwise mixed toward white on a dark ground (black on a
/// light one) just enough, so a layer's hue stays recognisable.
pub(super) fn readable_on(colour: Color32, ground: Color32) -> Color32 {
    if contrast(colour, ground) >= 3.0 {
        return colour;
    }
    let toward: f32 = if luminance(ground) < 0.2 { 255.0 } else { 0.0 };
    let mix = |v: u8, t: f32| (v as f32 + (toward - v as f32) * t).round() as u8;
    (1..=20)
        .map(|k| k as f32 / 20.0)
        .map(|t| Color32::from_rgb(mix(colour.r(), t), mix(colour.g(), t), mix(colour.b(), t)))
        .find(|c| contrast(*c, ground) >= 3.0)
        .unwrap_or(if toward > 0.0 { Color32::WHITE } else { Color32::BLACK })
}

/// Relative brightness as the eye sees it (WCAG), 0 black to 1 white.
fn luminance(c: Color32) -> f32 {
    let lin = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.039_28 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

/// How far apart two colours stand (WCAG contrast ratio, 1 to 21).
pub(super) fn contrast(a: Color32, b: Color32) -> f32 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}
