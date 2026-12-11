//! Values typed while dragging: Enter makes the move, turn or resize exact.

use crate::geom::{self, P};
use crate::project::Prim;
use crate::ui::app::App;
use crate::ui::drawing::types::Drag;

impl App {
    /// While dragging with the select tool, a value can be typed and Enter makes it exact: a distance along the drag or `x,y` for a move, an angle for a
    /// turn, a percentage for a resize. Escape forgets what was typed. True when Enter finished the drag.
    pub(super) fn typed_value(&mut self, ctx: &egui::Context) -> bool {
        if !matches!(self.drawing.view2d.drag, Drag::Move { .. } | Drag::Rotate { .. } | Drag::Scale { .. } | Drag::Node { .. }) {
            self.drawing.typed.clear();
            return false;
        }
        let (text, enter, escape, back) = ctx.input(|i| {
            let text: String = i.events.iter().filter_map(|e| if let egui::Event::Text(t) = e { Some(t.clone()) } else { None }).collect();
            (text, i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape), i.key_pressed(egui::Key::Backspace))
        });
        // Sums too ("8*3" is 24): the signs of arithmetic and brackets come in with the digits.
        self.drawing
            .typed
            .extend(text.chars().filter(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | ',' | ';' | '+' | '*' | '/' | '(' | ')')));
        if back {
            self.drawing.typed.pop();
        }
        if escape {
            self.drawing.typed.clear();
        }
        if !enter || self.drawing.typed.is_empty() {
            return false;
        }
        let Some(values) = typed_numbers(&self.drawing.typed) else {
            self.work.notices.status = tf!("Can't read {} as a value.", self.drawing.typed);
            self.drawing.typed.clear();
            return false;
        };
        match self.drawing.view2d.drag.clone() {
            Drag::Move { last, start } => self.typed_move(last, start, &values),
            Drag::Rotate { centre, orig, .. } => {
                self.turn_from(&orig, centre, values[0]);
                self.work.notices.status = tf!("Turned {:.1} degrees", values[0]);
            }
            Drag::Node { id, path, index, start } => self.typed_point_move(id, path, index, start, &values),
            Drag::Scale { anchor, angle, orig, .. } => {
                let (sx, sy) = match values.as_slice() {
                    [x, y] => (x / 100.0, y / 100.0),
                    [p] => (p / 100.0, p / 100.0),
                    _ => (1.0, 1.0),
                };
                self.stretch_from(&orig, anchor, [sx, sy], angle);
                self.work.notices.status = tf!("Resized to {}%", crate::cam::toolpath::trim(sx * 100.0));
            }
            _ => {}
        }
        self.drawing.typed.clear();
        self.drawing.view2d.drag = Drag::None;
        true
    }

    /// The move under way becomes exactly what was typed: that far along the drag, or `x,y`.
    fn typed_move(&mut self, last: P, start: P, values: &[f64]) {
        let so_far = [last[0] - start[0], last[1] - start[1]];
        let wanted = match values {
            [x, y] => [*x, *y],
            [d] => {
                let len = so_far[0].hypot(so_far[1]);
                if len > geom::NIL {
                    [so_far[0] / len * d, so_far[1] / len * d]
                } else {
                    [*d, 0.0]
                }
            }
            _ => so_far,
        };
        self.work.translate_selected(wanted[0] - so_far[0], wanted[1] - so_far[1]);
        self.work.notices.status = tf!("Moved {}, {}", crate::cam::toolpath::trim(wanted[0]), crate::cam::toolpath::trim(wanted[1]));
    }

    /// The point being dragged goes exactly where was typed.
    fn typed_point_move(&mut self, id: u64, path: usize, index: usize, start: P, values: &[f64]) {
        // One value: that far from where it was, towards the mouse; two: by that much each way.
        let now = self.work.doc.vectors.iter().find(|v| v.id == id).map_or(start, |v| v.paths[path].pts[index]);
        let wanted = match values {
            [x, y] => [start[0] + x, start[1] + y],
            [d] => {
                let (dx, dy) = (now[0] - start[0], now[1] - start[1]);
                let len = dx.hypot(dy);
                if len > geom::NIL {
                    [start[0] + dx / len * d, start[1] + dy / len * d]
                } else {
                    [start[0] + d, start[1]]
                }
            }
            _ => now,
        };
        if let Some(v) = self.work.doc.vectors.iter_mut().find(|v| v.id == id) {
            v.paths[path].pts[index] = wanted;
            v.prim = Prim::Free;
        }
        self.work.notices.status =
            tf!("Moved the point to {}, {}", crate::cam::toolpath::trim(wanted[0]), crate::cam::toolpath::trim(wanted[1]));
    }
}

/// What can be typed while dragging: a number, or two separated by a comma.
pub(crate) fn typed_numbers(text: &str) -> Option<Vec<f64>> {
    let values: Option<Vec<f64>> = text.split([',', ';']).map(crate::ui::typed_value).collect();
    values.filter(|v| (1..=2).contains(&v.len()))
}
