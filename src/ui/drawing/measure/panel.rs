//! The panel of the measure tool.

use super::MeasureMode;
use crate::geom::{self, Piece, PieceKind, P};
use crate::i18n::tr;
use crate::project::{Prim, Vector};
use crate::ui::app::{App, Tool2};
use crate::ui::icons::Icon;
use crate::ui::{card, icon_caps, pictured_pills, Pic};
use egui::{pos2, vec2, Color32, Rect, RichText, Sense, Stroke, Ui};

impl App {
    /// The panel of the measure tool, in the left panel while the tool is on.
    pub(crate) fn measure_panel(&mut self, ui: &mut Ui) {
        let unit = self.work.doc.job.unit();
        let zero = self.work.doc.job.origin();
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
            crate::ui::icons::paint(ui.painter(), r, Icon::Measure, true);
            crate::ui::bold_sized(ui, tr("Measure and inspect"), 15.0, crate::ui::theme::TEXT());
        });
        let modes = [MeasureMode::Points, MeasureMode::Shape, MeasureMode::Section];
        let at = modes.iter().position(|m| *m == self.drawing.measure.mode).unwrap_or(0);
        let choices = [
            (Some(Pic::Icon(Icon::Measure)), tr("Two points")),
            (Some(Pic::Icon(Icon::Select)), tr("A shape")),
            (Some(Pic::Icon(Icon::ShowModel)), tr("Model section")),
        ];
        if let Some(k) = pictured_pills(ui, &choices, at) {
            self.drawing.measure.mode = modes[k];
        }
        ui.add_space(2.0);
        match self.drawing.measure.mode {
            MeasureMode::Points => self.points_panel(ui, unit, zero),
            MeasureMode::Shape => self.shape_panel(ui, unit, zero),
            MeasureMode::Section => {
                card(ui, |ui| {
                    hint(
                        ui,
                        tr("Click two points across the model: its height along the line is drawn as a new shape, standing on the line."),
                    );
                    if self.work.model.is_none() && !self.work.model_dirty {
                        hint(ui, tr("There is no 3D model to cut through."));
                    }
                });
            }
        }
        if let Some(c) = self.drawing.measure.cursor {
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr("Pointer")).size(11.0).color(crate::ui::theme::MUTED()));
                ui.label(
                    RichText::new(format!("X {}   Y {}", four_places(c[0] - zero[0]), four_places(c[1] - zero[1]))).size(11.0).monospace(),
                );
            });
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add_space((ui.available_width() - 80.0).max(0.0));
            if crate::ui::wide(ui, tr("Close"), 74.0).clicked() {
                self.drawing.tool = Tool2::Select;
                self.drawing.measure.line = None;
                self.drawing.measure.inspected = None;
            }
        });
    }

    fn points_panel(&mut self, ui: &mut Ui, unit: &str, zero: P) {
        let Some((a, b)) = self.drawing.measure.line else {
            card(ui, |ui| {
                hint(ui, tr("Click the first point, then the second. The points catch on shapes and the grid when snapping is on; hold Alt to place them freely."))
            });
            return;
        };
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let d = dx.hypot(dy);
        let angle = dy.atan2(dx).to_degrees();
        card(ui, |ui| {
            // The distance, large, beside a little picture of the two legs.
            ui.horizontal(|ui| {
                legs_picture(ui, dx, dy);
                ui.vertical(|ui| {
                    ui.label(RichText::new(tr("Distance")).size(11.0).color(crate::ui::theme::MUTED()));
                    ui.label(RichText::new(format!("{} {unit}", four_places(d))).size(22.0).strong().color(crate::ui::theme::TEXT()));
                });
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                tile(ui, tr("Angle"), &format!("{angle:.2}°"));
                tile(ui, tr("Across (X)"), &four_places(dx));
                tile(ui, tr("Up (Y)"), &four_places(dy));
            });
        });
        card(ui, |ui| {
            icon_caps(ui, Icon::Move, tr("The two points"));
            point_row(ui, tr("From"), [a[0] - zero[0], a[1] - zero[1]]);
            point_row(ui, tr("To"), [b[0] - zero[0], b[1] - zero[1]]);
            if crate::ui::worded_button(ui, true, Icon::Copy, tr("Copy the values")).clicked() {
                let text = format!("{} {d:.4} {unit}\t{} {angle:.2}\tX {dx:.4}\tY {dy:.4}", tr("Distance"), tr("Angle"));
                ui.ctx().copy_text(text);
                self.work.notices.status = tr("The values are on the clipboard.").into();
            }
        });
    }

    fn shape_panel(&mut self, ui: &mut Ui, unit: &str, zero: P) {
        let found = self
            .drawing
            .measure
            .inspected
            .as_ref()
            .and_then(|i| self.work.doc.vectors.iter().find(|v| v.id == i.vector).map(|v| (v.clone(), i.path)));
        let (Some(piece), Some((v, pi))) = (self.inspected_piece(), found) else {
            card(ui, |ui| {
                hint(
                    ui,
                    tr("Click on the line of a shape: the piece clicked (straight line, arc or curve) and the whole outline are measured."),
                )
            });
            return;
        };
        piece_card(ui, &piece, unit, zero);
        self.outline_card(ui, &v, pi, unit);
    }

    /// The card of the whole outline the piece belongs to: its area, perimeter, size, nodes and layer.
    fn outline_card(&self, ui: &mut Ui, v: &Vector, pi: usize, unit: &str) {
        let path = &v.paths[pi];
        let perimeter: f64 = path.segments().map(|(a, b)| (b[0] - a[0]).hypot(b[1] - a[1])).sum();
        let (lo, hi) = geom::bbox(std::slice::from_ref(path)).unwrap_or(([0.0; 2], [0.0; 2]));
        card(ui, |ui| {
            icon_caps(ui, Icon::Select, if path.closed { tr("The outline: closed") } else { tr("The outline: open") });
            ui.horizontal(|ui| {
                if path.closed {
                    tile(ui, tr("Area"), &format!("{} {unit}²", four_places(geom::signed_area(&path.pts).abs())));
                }
                tile(ui, tr("Perimeter"), &four_places(perimeter));
            });
            ui.horizontal(|ui| {
                tile(ui, tr("Width"), &four_places(hi[0] - lo[0]));
                tile(ui, tr("Height"), &four_places(hi[1] - lo[1]));
                tile(ui, tr("Nodes"), &path.pts.len().to_string());
            });
            let layer = self.work.doc.layers.get(v.layer).map_or(String::new(), |l| l.name.clone());
            let outlines = v.paths.len();
            let mut line = tf!("Layer: {}", layer);
            if outlines > 1 {
                line += &tf!(" · outline {} of {}", pi + 1, outlines);
            }
            if let Prim::Circle { r, .. } = v.prim {
                line += &tf!(" · a circle of diameter {}", four_places(r * 2.0));
            }
            ui.label(RichText::new(line).size(11.0).color(crate::ui::theme::MUTED()));
        });
    }
}

/// The card of the piece clicked: what it is, its length, its ends and, for an arc, its centre and radius.
fn piece_card(ui: &mut Ui, piece: &Piece, unit: &str, zero: P) {
    let rel = |q: P| [q[0] - zero[0], q[1] - zero[1]];
    card(ui, |ui| {
        let (kind, pic) = match piece.kind {
            PieceKind::Line => (tr("Straight line"), Icon::Lines),
            PieceKind::Arc { .. } => (tr("Arc"), Icon::Arc),
            PieceKind::Curve => (tr("Curve"), Icon::Curve),
        };
        icon_caps(ui, pic, kind);
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Length")).size(11.0).color(crate::ui::theme::MUTED()));
            ui.label(RichText::new(format!("{} {unit}", four_places(piece.length))).size(20.0).strong());
        });
        point_row(ui, tr("Starts at"), rel(piece.pts[0]));
        point_row(ui, tr("Ends at"), rel(piece.pts[piece.pts.len() - 1]));
        if let PieceKind::Arc { c, r } = piece.kind {
            point_row(ui, tr("Centre"), rel(c));
            ui.horizontal(|ui| {
                tile(ui, tr("Radius"), &four_places(r));
                tile(ui, tr("Diameter"), &four_places(r * 2.0));
            });
        }
    });
}

/// A number as the panel shows it: four places, no trailing zeros past one.
fn four_places(v: f64) -> String {
    let s = format!("{v:.4}");
    let t = s.trim_end_matches('0');
    if t.ends_with('.') {
        format!("{t}0")
    } else {
        t.to_string()
    }
}

fn hint(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).size(11.5).color(crate::ui::theme::MUTED())).wrap());
}

/// A small box with a name over a value.
fn tile(ui: &mut Ui, name: &str, value: &str) {
    egui::Frame::new().fill(crate::ui::theme::INPUT()).corner_radius(6).inner_margin(egui::Margin::symmetric(6, 3)).show(ui, |ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new(name).size(10.5).color(crate::ui::theme::MUTED()));
            ui.label(RichText::new(value).size(13.0).strong().monospace());
        });
    });
}

/// A point as "name  X …  Y …", counted from the job's zero.
fn point_row(ui: &mut Ui, name: &str, q: P) {
    ui.horizontal(|ui| {
        ui.add_sized(vec2(70.0, 16.0), egui::Label::new(RichText::new(name).size(11.5).color(crate::ui::theme::MUTED())));
        ui.label(RichText::new(format!("X {}", four_places(q[0]))).monospace());
        ui.label(RichText::new(format!("Y {}", four_places(q[1]))).monospace());
    });
}

/// A little picture of the measure: the line between the points and its two legs, across then up,
/// in the direction they go.
fn legs_picture(ui: &mut Ui, dx: f64, dy: f64) {
    let (r, _) = ui.allocate_exact_size(vec2(64.0, 52.0), Sense::hover());
    let p = ui.painter_at(r);
    p.rect_filled(r, 6.0, crate::ui::theme::INPUT());
    let inner = r.shrink(10.0);
    let big = dx.abs().max(dy.abs()).max(geom::NIL);
    let (w, h) = ((dx.abs() / big) as f32 * inner.width(), (dy.abs() / big) as f32 * inner.height());
    let a = pos2(if dx >= 0.0 { inner.left() } else { inner.right() }, if dy >= 0.0 { inner.bottom() } else { inner.top() });
    let b = a + vec2(if dx >= 0.0 { w } else { -w }, if dy >= 0.0 { -h } else { h });
    let corner = pos2(b.x, a.y);
    let faint = Stroke::new(1.0, crate::ui::theme::MUTED());
    p.line_segment([a, corner], faint);
    p.line_segment([corner, b], faint);
    p.line_segment([a, b], Stroke::new(2.0, Color32::from_rgb(220, 70, 60)));
    p.circle_filled(a, 2.5, crate::ui::theme::ACCENT);
    p.circle_filled(b, 2.5, crate::ui::theme::ACCENT);
    let _ = Rect::NOTHING;
}
