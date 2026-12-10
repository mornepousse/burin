//! Measure and inspect: three choices one under the other (between two
//! points, a span and its contour, a section of the model) with every value as a line of text.
//! Burin's own layout: the three as pictured tabs at the top, the main result written large, the
//! others in small tiles, a little picture of what is measured, and the points as X/Y pairs.

use crate::geom::{self, P};
use crate::i18n::tr;
use crate::model3d::gridtools::section_path;
use crate::shapepiece::piece_of;
use crate::ui::app::{App, Prim, Tool2};
use crate::ui::icons::Icon;
use crate::ui::{card, icon_caps, pictured_pills, Pic};
use egui::{pos2, vec2, Align2, Color32, FontId, Rect, RichText, Sense, Stroke, Ui};

// What a piece of an outline is, is worked out in the core; the rest of the program still asks for it here.
pub(crate) use crate::shapepiece::{Piece, PieceKind};

/// What the measure tool is doing.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub(crate) enum MeasureMode {
    /// The distance between two points.
    #[default]
    Points,
    /// A piece of a shape (line, arc or curve) and the whole outline it belongs to.
    Shape,
    /// The model's height along a line, drawn as a new shape.
    Section,
}

/// The shape clicked with the measure tool: which outline of which shape, and where.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Inspected {
    pub vector: u64,
    pub path: usize,
    pub edge: usize,
}

/// The measure tool: what it measures and what it has been given.
#[derive(Default)]
pub(crate) struct MeasureState {
    pub line: Option<(P, P)>,
    /// What the measure tool measures, where the pointer is, and the shape clicked (`measure.rs`).
    pub mode: crate::ui::drawing::measure::MeasureMode,
    pub cursor: Option<P>,
    pub inspected: Option<crate::ui::drawing::measure::Inspected>,
    /// The first point is placed and the second not yet: the line follows the pointer.
    pub pending: bool,
    /// Where the first point's click was on the screen, to tell a drag from a click.
    pub press: Option<egui::Pos2>,
}

impl App {
    /// The measure tool on the drawing: by mode, two points dragged, a shape clicked, or a line
    /// dragged for a section. The pointer's place is kept to show in the panel.
    pub(super) fn handle_measure(&mut self, response: &egui::Response, pointer: Option<egui::Pos2>, press: Option<egui::Pos2>) {
        if let Some(p) = response.hover_pos().or(pointer) {
            self.measure.cursor = Some(self.snapped(self.to_world(p)));
        }
        if self.measure.mode == MeasureMode::Shape {
            if response.clicked() {
                if let Some(p) = pointer {
                    let reach = (8.0 / self.view2d.scale) as f64;
                    self.measure.inspected = edge_near(self, self.to_world(p), reach);
                    if self.measure.inspected.is_none() {
                        self.status = tr("Click on the line of a shape.").into();
                    }
                }
            }
            return;
        }
        // Two clicks: the first places the first point, the line then follows
        // the pointer, the second click places the other end (the person found holding the button
        // down awkward). Pressing, dragging and letting go far enough away also ends it.
        let now = pointer.map(|p| self.snapped(self.to_world(p)));
        if let (Some((start, _)), Some(now)) = (self.measure.line.filter(|_| self.measure.pending), now) {
            self.measure.line = Some((start, now));
            let d = (now[0] - start[0]).hypot(now[1] - start[1]);
            let angle = (now[1] - start[1]).atan2(now[0] - start[0]).to_degrees();
            self.status = tf!("Distance {:.4} {}, angle {angle:.1} degrees", d, self.doc.job.unit());
        }
        // A click without moving is no drag: it counts as a press where it was.
        let press = press.or_else(|| response.clicked().then_some(pointer).flatten());
        if let Some(p) = press {
            let at = self.snapped(self.to_world(p));
            match self.measure.line.filter(|_| self.measure.pending) {
                Some((start, _)) => self.end_measure(start, at),
                None => {
                    self.measure.line = Some((at, at));
                    self.measure.pending = true;
                    self.measure.press = Some(p);
                    self.status = tr("Click the second point. Escape starts again.").into();
                }
            }
        }
        if response.drag_stopped() && self.measure.pending {
            let far = matches!((self.measure.press, pointer), (Some(a), Some(b)) if a.distance(b) > 6.0);
            if let (true, Some((start, _)), Some(now)) = (far, self.measure.line, now) {
                self.end_measure(start, now);
            }
        }
    }

    /// The second point placed: the measure stays shown, and in a section the shape is drawn.
    fn end_measure(&mut self, start: P, end: P) {
        self.measure.line = Some((start, end));
        self.measure.pending = false;
        self.measure.press = None;
        let d = (end[0] - start[0]).hypot(end[1] - start[1]);
        let angle = (end[1] - start[1]).atan2(end[0] - start[0]).to_degrees();
        self.status = tf!("Distance {:.4} {}, angle {angle:.1} degrees", d, self.doc.job.unit());
        if self.measure.mode == MeasureMode::Section {
            self.make_section(start, end);
        }
    }

    /// Draws the model's section between two points as a new shape, chosen.
    fn make_section(&mut self, a: P, b: P) {
        if self.model_dirty {
            self.refresh_model();
        }
        let Some(grid) = self.model.as_ref() else {
            self.status = tr("There is no 3D model to cut through.").into();
            return;
        };
        let Some(path) = section_path(grid, a, b) else { return };
        let high = path.pts.iter().map(|q| geom::dist2_seg(*q, a, b).sqrt()).fold(0.0, f64::max);
        self.checkpoint();
        let id = self.doc.add_vector(vec![path], Prim::Free);
        self.selected = vec![id];
        self.status = tf!(
            "Drew the model's section: {} long, {} high at most.",
            crate::cam::toolpath::trim((b[0] - a[0]).hypot(b[1] - a[1])),
            crate::cam::toolpath::trim(high)
        );
    }

    /// What the measure tool shows on the drawing: the line between the points, or the piece
    /// clicked, thick, with its ends and its centre.
    pub(super) fn paint_measure(&self, painter: &egui::Painter) {
        if self.tool != Tool2::Measure {
            return;
        }
        let red = Color32::from_rgb(210, 40, 40);
        // Where the pointer's point lands: a smart catch draws its own mark (`paint_snap`); on the
        // grid or free, a small crosshair.
        if self.measure.mode != MeasureMode::Shape {
            if let Some(c) = self.measure.cursor.filter(|_| self.view2d.cursor.is_some_and(|w| self.smart_snap(w).is_none())) {
                let at = self.to_screen(c);
                let ink = Stroke::new(1.2, red);
                painter.line_segment([at - vec2(9.0, 0.0), at - vec2(3.0, 0.0)], ink);
                painter.line_segment([at + vec2(3.0, 0.0), at + vec2(9.0, 0.0)], ink);
                painter.line_segment([at - vec2(0.0, 9.0), at - vec2(0.0, 3.0)], ink);
                painter.line_segment([at + vec2(0.0, 3.0), at + vec2(0.0, 9.0)], ink);
                painter.circle_filled(at, 1.6, red);
            }
        } else if let Some(w) = self.view2d.cursor {
            // The piece a click would take, lit faintly under the pointer.
            let reach = (8.0 / self.view2d.scale) as f64;
            let hover = edge_near(self, w, reach).filter(|h| Some(h) != self.measure.inspected.as_ref());
            if let Some(piece) =
                hover.and_then(|h| self.doc.vectors.iter().find(|v| v.id == h.vector).and_then(|v| piece_of(v.paths.get(h.path)?, h.edge)))
            {
                let pts: Vec<egui::Pos2> = piece.pts.iter().map(|q| self.to_screen(*q)).collect();
                painter.add(egui::Shape::line(pts, Stroke::new(2.5, crate::ui::theme::ACCENT.gamma_multiply(0.55))));
            }
        }
        match self.measure.mode {
            MeasureMode::Points | MeasureMode::Section => {
                if let Some((a, b)) = self.measure.line {
                    let (pa, pb) = (self.to_screen(a), self.to_screen(b));
                    painter.line_segment([pa, pb], Stroke::new(1.5, red));
                    if self.measure.mode == MeasureMode::Points {
                        // The two legs, faint: across then up.
                        let corner = self.to_screen([b[0], a[1]]);
                        let faint = Stroke::new(1.0, Color32::from_rgba_unmultiplied(210, 40, 40, 110));
                        painter.line_segment([pa, corner], faint);
                        painter.line_segment([corner, pb], faint);
                    }
                    for q in [pa, pb] {
                        painter.circle_stroke(q, 3.5, Stroke::new(1.5, red));
                    }
                    let d = (b[0] - a[0]).hypot(b[1] - a[1]);
                    painter.text(
                        pb + vec2(8.0, 8.0),
                        Align2::LEFT_TOP,
                        format!("{d:.4}"),
                        FontId::proportional(12.0),
                        Color32::from_rgb(170, 20, 20),
                    );
                }
            }
            MeasureMode::Shape => {
                if let Some(piece) = self.inspected_piece() {
                    let pts: Vec<egui::Pos2> = piece.pts.iter().map(|q| self.to_screen(*q)).collect();
                    painter.add(egui::Shape::line(pts.clone(), Stroke::new(3.0, crate::ui::theme::ACCENT)));
                    for q in [pts[0], pts[pts.len() - 1]] {
                        painter.circle_filled(q, 3.5, crate::ui::theme::ACCENT);
                    }
                    if let PieceKind::Arc { c, .. } = piece.kind {
                        let cc = self.to_screen(c);
                        painter.line_segment([cc - vec2(5.0, 0.0), cc + vec2(5.0, 0.0)], Stroke::new(1.5, crate::ui::theme::ACCENT));
                        painter.line_segment([cc - vec2(0.0, 5.0), cc + vec2(0.0, 5.0)], Stroke::new(1.5, crate::ui::theme::ACCENT));
                    }
                }
            }
        }
    }

    /// The piece clicked, if its shape is still there.
    pub(crate) fn inspected_piece(&self) -> Option<Piece> {
        let i = self.measure.inspected.as_ref()?;
        let v = self.doc.vectors.iter().find(|v| v.id == i.vector)?;
        piece_of(v.paths.get(i.path)?, i.edge)
    }

    /// The panel of the measure tool, in the left panel while the tool is on.
    pub(crate) fn measure_panel(&mut self, ui: &mut Ui) {
        let unit = self.doc.job.unit();
        let zero = self.doc.job.origin();
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
            crate::ui::icons::paint(ui.painter(), r, Icon::Measure, true);
            crate::ui::bold_sized(ui, tr("Measure and inspect"), 15.0, crate::ui::theme::TEXT());
        });
        let modes = [MeasureMode::Points, MeasureMode::Shape, MeasureMode::Section];
        let at = modes.iter().position(|m| *m == self.measure.mode).unwrap_or(0);
        let choices = [
            (Some(Pic::Icon(Icon::Measure)), tr("Two points")),
            (Some(Pic::Icon(Icon::Select)), tr("A shape")),
            (Some(Pic::Icon(Icon::ShowModel)), tr("Model section")),
        ];
        if let Some(k) = pictured_pills(ui, &choices, at) {
            self.measure.mode = modes[k];
        }
        ui.add_space(2.0);
        match self.measure.mode {
            MeasureMode::Points => self.points_panel(ui, unit, zero),
            MeasureMode::Shape => self.shape_panel(ui, unit, zero),
            MeasureMode::Section => {
                card(ui, |ui| {
                    hint(
                        ui,
                        tr("Click two points across the model: its height along the line is drawn as a new shape, standing on the line."),
                    );
                    if self.model.is_none() && !self.model_dirty {
                        hint(ui, tr("There is no 3D model to cut through."));
                    }
                });
            }
        }
        if let Some(c) = self.measure.cursor {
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
                self.tool = Tool2::Select;
                self.measure.line = None;
                self.measure.inspected = None;
            }
        });
    }

    fn points_panel(&mut self, ui: &mut Ui, unit: &str, zero: P) {
        let Some((a, b)) = self.measure.line else {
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
                self.status = tr("The values are on the clipboard.").into();
            }
        });
    }

    fn shape_panel(&mut self, ui: &mut Ui, unit: &str, zero: P) {
        let found =
            self.measure.inspected.as_ref().and_then(|i| self.doc.vectors.iter().find(|v| v.id == i.vector).map(|v| (v.clone(), i.path)));
        let (Some(piece), Some((v, pi))) = (self.inspected_piece(), found) else {
            card(ui, |ui| {
                hint(
                    ui,
                    tr("Click on the line of a shape: the piece clicked (straight line, arc or curve) and the whole outline are measured."),
                )
            });
            return;
        };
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
            let layer = self.doc.layers.get(v.layer).map_or(String::new(), |l| l.name.clone());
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

/// The edge of the visible shapes nearest `w`, within `reach`: (shape, outline, edge).
fn edge_near(app: &App, w: P, reach: f64) -> Option<Inspected> {
    let mut best: Option<(f64, Inspected)> = None;
    for v in app.visible_vectors() {
        for (pi, p) in v.paths.iter().enumerate() {
            let n = p.pts.len();
            let edges = if p.closed { n } else { n.saturating_sub(1) };
            for k in 0..edges {
                let d = geom::dist2_seg(w, p.pts[k], p.pts[(k + 1) % n]);
                if d <= reach * reach && best.as_ref().is_none_or(|(old, _)| d < *old) {
                    best = Some((d, Inspected { vector: v.id, path: pi, edge: k }));
                }
            }
        }
    }
    best.map(|(_, i)| i)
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
