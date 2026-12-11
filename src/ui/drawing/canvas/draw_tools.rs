//! The pointer while a Draw form is open: a point per click for lines and curves, a click or a drag for the other shapes.

use super::pointer::PointerNow;
use crate::geom::{self, P};
use crate::project::{DrawKind, Job};
use crate::ui::app::{App, DrawingBoard, LeftForm, Work};
use crate::ui::drawing::types::Drag;
use crate::ui::model::viewprefs::ShownState;
use egui::Pos2;

impl DrawingBoard {
    /// A click places a new shape of the form's size there, held by the form's chosen point
    /// (its middle unless another is chosen): holes on a square's corners take one click each. True
    /// when there was a click to place it at; the shape is then to be made.
    fn place_drawn_shape(&mut self, work: &Work, shown: &ShownState, pointer: Option<Pos2>) -> bool {
        if let (Some(p), LeftForm::Draw(f)) = (pointer, &self.left) {
            let world = self.view2d.snapped(work, shown, self.view2d.to_world(p));
            let off = if f.kind == DrawKind::Text {
                [0.0, 0.0]
            } else {
                f.prim().and_then(|q| geom::bbox(&q.paths())).map_or([0.0, 0.0], |(lo, hi)| {
                    let a = f.anchor.of_box(lo, hi);
                    [a[0] - f.c[0], a[1] - f.c[1]]
                })
            };
            if let LeftForm::Draw(f) = &mut self.left {
                f.c = [world[0] - off[0], world[1] - off[1]];
                (f.editing, f.by) = (None, geom::Linear::NONE);
                // Placed by the click, not by a sum.
                f.formulas.remove("x");
                f.formulas.remove("y");
            }
            return true;
        }
        false
    }

    /// The form's shape takes the size dragged, from `start` to `now`.
    fn size_form_by_drag(&mut self, job: &Job, start: P, now: P) {
        // Sizes dragged go by whole millimetres (sixteenths of an inch), so no 4.973 comes of a
        // drag; Alt, which lets the pointer go free of snapping, lets the size go free too.
        let step = if self.view2d.snap_held_off {
            0.0
        } else if job.units == crate::project::Units::Mm {
            1.0
        } else {
            0.0625
        };
        let whole = |v: f64| if step > 0.0 { ((v / step).round() * step).max(step) } else { v };
        let use_dia = matches!(&self.left, LeftForm::Draw(f) if f.use_dia);
        if let LeftForm::Draw(f) = &mut self.left {
            let radius = (now[0] - start[0]).hypot(now[1] - start[1]);
            // A circle's size goes by whole diameters when it is given as a diameter.
            let radius = if use_dia && f.kind == DrawKind::Circle { whole(radius * 2.0) / 2.0 } else { whole(radius) };
            let now = [
                start[0] + whole((now[0] - start[0]).abs()) * (now[0] - start[0]).signum(),
                start[1] + whole((now[1] - start[1]).abs()) * (now[1] - start[1]).signum(),
            ];
            match f.kind {
                DrawKind::Rect => {
                    f.c = [(start[0] + now[0]) / 2.0, (start[1] + now[1]) / 2.0];
                    f.w = (now[0] - start[0]).abs();
                    f.h = (now[1] - start[1]).abs();
                }
                DrawKind::Ellipse => {
                    f.c = start;
                    f.rx = (now[0] - start[0]).abs();
                    f.ry = (now[1] - start[1]).abs();
                }
                DrawKind::Star => {
                    f.c = start;
                    f.r = radius;
                    f.inner = radius * 0.45;
                }
                DrawKind::Arc => {
                    f.c = start;
                    f.r = radius;
                    f.start = (now[1] - start[1]).atan2(now[0] - start[0]).to_degrees();
                }
                DrawKind::Text => {}
                DrawKind::Code => {
                    f.c = [start[0].min(now[0]), start[1].min(now[1])];
                    let (w, h) = ((now[0] - start[0]).abs(), (now[1] - start[1]).abs());
                    crate::ui::drawing::codes::dragged(&mut f.code, w, h);
                }
                _ => {
                    f.c = start;
                    f.r = radius;
                }
            }
        }
    }
}

impl App {
    /// Polyline and curve tools: a point per click, a double click or Enter-like key finishes.
    pub(super) fn handle_line_tool(&mut self, ui: &egui::Ui, response: &egui::Response, now: &PointerNow) {
        let (press, pointer) = (now.press, now.pointer);
        if response.secondary_clicked() {
            self.drawing.finish_line(&mut self.work, false);
            self.drawing.left = LeftForm::None;
            return;
        }
        if ui.input(|i| i.key_pressed(egui::Key::Space)) && !ui.ctx().egui_wants_keyboard_input() {
            self.drawing.finish_line(&mut self.work, false);
            return;
        }
        let let_go = response.drag_stopped() || !ui.input(|i| i.pointer.primary_down());
        if crate::ui::drawing::linetool::pull_line_point(&mut self.drawing, &self.work, &self.layout.shown, press, pointer, let_go) {
            return;
        }
        if response.double_clicked() {
            self.drawing.finish_line(&mut self.work, false);
        } else if response.clicked() {
            if let Some(p) = pointer {
                let last = match &self.drawing.left {
                    LeftForm::Draw(f) => f.points.last().copied(),
                    _ => None,
                };
                let world = self.drawing.view2d.line_point(&self.work, &self.layout.shown, self.drawing.view2d.to_world(p), last).0;
                let first = match &self.drawing.left {
                    LeftForm::Draw(f) => f.points.first().copied(),
                    _ => None,
                };
                let count = match &self.drawing.left {
                    LeftForm::Draw(f) => f.points.len(),
                    _ => 0,
                };
                let closes = first.is_some_and(|f| count >= 3 && (self.drawing.view2d.to_screen(f) - p).length() < 8.0);
                if closes {
                    self.drawing.finish_line(&mut self.work, true);
                } else {
                    self.drawing.add_line_point(world);
                }
            }
        }
    }

    pub(super) fn handle_draw(&mut self, response: &egui::Response, pointer: Option<Pos2>, press: Option<Pos2>, shift: bool) {
        // Shift + click loads an existing shape into the form.
        if shift && response.clicked() {
            if let Some(id) = pointer.and_then(|p| self.drawing.view2d.pick(&self.work, p)) {
                let shape = self.work.doc.vectors.iter().find(|v| v.id == id).cloned();
                if let (Some(shape), LeftForm::Draw(f)) = (shape, &mut self.drawing.left) {
                    if f.load_shape(&shape) {
                        f.formulas.clear();
                        self.work.doc.shape_formulas.into_form(f);
                        self.work.selection.shapes = vec![id];
                    } else {
                        self.work.notices.status = crate::i18n::tr("That shape is a different kind, so this form can't edit it.").into();
                    }
                }
            }
            return;
        }
        if response.clicked() {
            if self.drawing.place_drawn_shape(&self.work, &self.layout.shown, pointer) {
                self.drawing.apply_draw(&mut self.work, &mut self.shape_windows.codes);
            }
            return;
        }
        if let Some(p) = press {
            let start = self.drawing.view2d.snapped(&self.work, &self.layout.shown, self.drawing.view2d.to_world(p));
            self.drawing.view2d.drag = Drag::Draw { start };
            if let LeftForm::Draw(f) = &mut self.drawing.left {
                (f.editing, f.by) = (None, geom::Linear::NONE);
                // Drawn by hand: its size and place come from the drag, not from sums.
                f.formulas.clear();
            }
        }
        if let (Drag::Draw { start }, Some(p)) = (&self.drawing.view2d.drag, pointer) {
            let start = *start;
            let now = self.drawing.view2d.snapped(&self.work, &self.layout.shown, self.drawing.view2d.to_world(p));
            self.drawing.size_form_by_drag(&self.work.doc.job, start, now);
            if response.drag_stopped() {
                self.drawing.view2d.drag = Drag::None;
                let valid = match &self.drawing.left {
                    LeftForm::Draw(f) => match f.kind {
                        DrawKind::Rect => f.w > 0.0 && f.h > 0.0,
                        DrawKind::Ellipse => f.rx > 0.0 && f.ry > 0.0,
                        DrawKind::Text => false,
                        DrawKind::Code => f.prim().is_some_and(|p| !p.paths().is_empty()),
                        _ => f.r > 0.0,
                    },
                    _ => false,
                };
                if valid {
                    self.drawing.apply_draw(&mut self.work, &mut self.shape_windows.codes);
                }
            }
        }
    }
}
