//! The pointer while a Draw form is open: a point per click for lines and curves, a click or a drag for the other shapes.

use super::pointer::PointerNow;
use super::View2dState;
use crate::geom::{self, P};
use crate::project::{DrawKind, Job};
use crate::ui::app::{DrawingBoard, LeftForm, ToolInHand, Work};
use crate::ui::drawing::codes::CodesState;
use crate::ui::drawing::types::Drag;
use egui::Pos2;

/// The step a dragged size goes by. With the grid's snap on, the grid's step at this zoom (the
/// one the pointer snaps to); off, whole millimetres (sixteenths of an inch), so no 4.973 comes of
/// a drag, but finer when zoomed in so far that the grid following the zoom has a finer step:
/// very small shapes can be drawn. Never forced up to a whole millimetre (the person was held on it).
/// Alt, which lets the pointer go free of snapping, lets the size go free too.
fn drag_size_step(job: &Job, view2d: &View2dState) -> f64 {
    if view2d.snap_held_off {
        return 0.0;
    }
    if view2d.snap {
        return view2d.grid_steps().0;
    }
    let whole: f64 = if job.units == crate::project::Units::Mm { 1.0 } else { 0.0625 };
    whole.min(super::view2d_state::zoom_grid_step(view2d.camera.scale))
}

impl ToolInHand {
    /// A click places a new shape of the form's size there, held by the form's chosen point
    /// (its middle unless another is chosen): holes on a square's corners take one click each. True
    /// when there was a click to place it at; the shape is then to be made.
    fn place_drawn_shape(&mut self, work: &Work, view2d: &View2dState, pointer: Option<Pos2>) -> bool {
        if let (Some(p), LeftForm::Draw(f)) = (pointer, &self.form) {
            let world = view2d.snapped(work, view2d.camera.to_world(p));
            let off = if f.kind == DrawKind::Text {
                [0.0, 0.0]
            } else {
                f.prim().and_then(|q| geom::bbox(&q.paths())).map_or([0.0, 0.0], |(lo, hi)| {
                    let a = f.anchor.of_box(lo, hi);
                    [a[0] - f.c[0], a[1] - f.c[1]]
                })
            };
            if let LeftForm::Draw(f) = &mut self.form {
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
    fn size_form_by_drag(&mut self, job: &Job, view2d: &View2dState, start: P, now: P) {
        let step = drag_size_step(job, view2d);
        let whole = |v: f64| if step > 0.0 { (v / step).round() * step } else { v };
        let use_dia = matches!(&self.form, LeftForm::Draw(f) if f.use_dia);
        if let LeftForm::Draw(f) = &mut self.form {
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

    /// Polyline and curve tools: a point per click, a double click or Enter-like key finishes.
    pub(super) fn handle_line_tool(&mut self, work: &mut Work, view2d: &View2dState, now: &PointerNow) {
        let ctx = &now.response.ctx;
        if now.response.secondary_clicked() {
            self.finish_line(work, false);
            self.form = LeftForm::None;
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Space)) && !ctx.egui_wants_keyboard_input() {
            self.finish_line(work, false);
            return;
        }
        let let_go = now.response.drag_stopped() || !ctx.input(|i| i.pointer.primary_down());
        if self.pull_line_point(work, view2d, now, let_go) {
            return;
        }
        if now.response.double_clicked() {
            self.finish_line(work, false);
        } else if now.response.clicked() {
            if let Some(p) = now.pointer {
                let last = match &self.form {
                    LeftForm::Draw(f) => f.points.last().copied(),
                    _ => None,
                };
                let world = view2d.line_point(work, view2d.camera.to_world(p), last).0;
                let first = match &self.form {
                    LeftForm::Draw(f) => f.points.first().copied(),
                    _ => None,
                };
                let count = match &self.form {
                    LeftForm::Draw(f) => f.points.len(),
                    _ => 0,
                };
                let closes = first.is_some_and(|f| count >= 3 && (view2d.camera.to_screen(f) - p).length() < 8.0);
                if closes {
                    self.finish_line(work, true);
                } else {
                    self.add_line_point(world);
                }
            }
        }
    }
}

impl DrawingBoard {
    /// The pointer while a shape's form is open: a click or a drag draws it, Shift + click loads one into the form.
    pub(super) fn handle_draw(&mut self, work: &mut Work, codes: &mut CodesState, now: &PointerNow, shift: bool) {
        let (response, pointer) = (now.response, now.pointer);
        // Shift + click loads an existing shape into the form.
        if shift && response.clicked() {
            if let Some(id) = pointer.and_then(|p| self.view2d.camera.pick(work, p)) {
                let shape = work.doc.vectors.iter().find(|v| v.id() == id).cloned();
                if let (Some(shape), LeftForm::Draw(f)) = (shape, &mut self.in_hand.form) {
                    if f.load_shape(&shape) {
                        f.formulas.clear();
                        work.doc.shape_formulas.into_form(f);
                        work.selection.shapes = vec![id];
                    } else {
                        work.notices.status = crate::i18n::tr("That shape is a different kind, so this form can't edit it.").into();
                    }
                }
            }
            return;
        }
        if response.clicked() {
            if self.in_hand.place_drawn_shape(work, &self.view2d, pointer) {
                self.apply_draw(work, codes);
            }
            return;
        }
        if let Some(p) = now.press {
            let start = self.view2d.snapped(work, self.view2d.camera.to_world(p));
            self.view2d.drag = Drag::Draw { start };
            if let LeftForm::Draw(f) = &mut self.in_hand.form {
                (f.editing, f.by) = (None, geom::Linear::NONE);
                // Drawn by hand: its size and place come from the drag, not from sums.
                f.formulas.clear();
            }
        }
        if let (Drag::Draw { start }, Some(p)) = (&self.view2d.drag, pointer) {
            let start = *start;
            let to = self.view2d.snapped(work, self.view2d.camera.to_world(p));
            self.in_hand.size_form_by_drag(&work.doc.job, &self.view2d, start, to);
            if response.drag_stopped() {
                self.view2d.drag = Drag::None;
                let valid = match &self.in_hand.form {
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
                    self.apply_draw(work, codes);
                }
            }
        }
    }
}
