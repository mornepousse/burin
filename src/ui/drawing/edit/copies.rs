//! Copies of the chosen shapes: in rows and columns, round a centre, along a line.

use crate::geom::{self, P};
use crate::project::shapes::along;
use crate::project::{Layer, Vector};
use crate::ui::app::*;
use crate::ui::drawing::selection_edit::groups::group_now;

impl App {
    pub(super) fn copy_selection(&mut self, f: impl Fn(P) -> P) -> Vec<u64> {
        self.work.doc.copy_shapes(&self.work.selection.shapes, f)
    }

    pub(super) fn array_copy(&mut self, f: &XformForm, lo: P, hi: P) {
        self.work.checkpoint();
        let (w, h) = if f.use_offset { (f.dx, f.dy) } else { (hi[0] - lo[0] + f.dx, hi[1] - lo[1] + f.dy) };
        // To the left and downwards when asked.
        let (w, h) = (if f.copy_left { -w } else { w }, if f.copy_down { -h } else { h });
        let mut made = Vec::new();
        for row in 0..f.rows.max(1) {
            for col in 0..f.cols.max(1) {
                if row == 0 && col == 0 {
                    continue;
                }
                let dx = col as f64 * w + row as f64 * f.shift[0];
                let dy = row as f64 * h + col as f64 * f.shift[1];
                made.extend(self.copy_selection(move |p| [p[0] + dx, p[1] + dy]));
            }
        }
        self.finish_copies(made, f.group);
    }

    pub(super) fn circular_copy(&mut self, f: &XformForm) {
        self.work.checkpoint();
        let c = [f.dx, f.dy];
        let step = if f.total_angle { f.angle / f.count.max(1) as f64 } else { f.angle };
        let (lo, hi) = self.work.selected_bbox().unwrap_or((c, c));
        let middle = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
        let mut made = Vec::new();
        for i in 1..f.count.max(1) {
            // A positive angle goes clockwise.
            let (s, k) = (-step * i as f64).to_radians().sin_cos();
            let rotate = f.rotate_copies;
            made.extend(self.copy_selection(move |p| {
                if rotate {
                    let (x, y) = (p[0] - c[0], p[1] - c[1]);
                    [c[0] + x * k - y * s, c[1] + x * s + y * k]
                } else {
                    let (x, y) = (middle[0] - c[0], middle[1] - c[1]);
                    [p[0] + (c[0] + x * k - y * s - middle[0]), p[1] + (c[1] + x * s + y * k - middle[1])]
                }
            }));
        }
        self.finish_copies(made, f.group);
    }

    /// The originals stay selected with their copies, and go in the group with them.
    fn finish_copies(&mut self, made: Vec<u64>, group: bool) {
        self.work.selection.shapes.extend(made);
        if group && self.work.selection.shapes.len() > 1 {
            let chosen = self.work.selection.shapes.clone();
            self.drawing.rules.keep(&mut self.work, |work| group_now(work, chosen));
        }
    }

    /// Copies the first selected object, or small circles, along the last selected shape.
    pub(super) fn copy_along(&mut self, f: &XformForm) {
        let items = self.selection_in_click_order();
        let Some(rail) = items.last().and_then(|v| v.paths.first()).cloned() else { return };
        let others: Vec<Vector> = items[..items.len() - 1].to_vec();
        if !f.copy_circles && others.is_empty() {
            self.work.notices.status = crate::i18n::tr("Select the object to copy first, then the shape to copy along.").into();
            return;
        }
        let mut route = rail.pts.clone();
        if rail.closed {
            route.push(route[0]);
        }
        if f.reverse {
            route.reverse();
        }
        let (count, spacing) = copies_along(f, geom::polyline_length(&route), rail.closed);
        self.work.checkpoint();
        let layer = if f.new_layer {
            self.work.doc.layers.push(Layer::named(crate::i18n::tr("Copies")));
            self.work.doc.layers.len() - 1
        } else {
            self.work.doc.active_layer
        };
        let (blo, bhi) = geom::bbox(others.iter().flat_map(|v| v.paths.iter())).unwrap_or(([0.0, 0.0], [0.0, 0.0]));
        let origin = [(blo[0] + bhi[0]) / 2.0, (blo[1] + bhi[1]) / 2.0];
        let mut made = Vec::new();
        for i in 0..count {
            let (at, dir) = along(&route, spacing * i as f64);
            if f.copy_circles {
                made.push(self.work.doc.add_circle_at(at, f.size / 2.0, layer));
                continue;
            }
            let (c, s) = if f.align { (dir[0], dir[1]) } else { (1.0, 0.0) };
            made.extend(self.work.doc.copy_shapes_to(&others, origin, at, (c, s), layer));
        }
        self.work.selection.shapes = made;
    }
}

/// How many copies go along a line `total` long, and how far apart.
fn copies_along(f: &XformForm, total: f64, closed: bool) -> (usize, f64) {
    let count = if f.by_number { f.count.max(1) } else { ((total / f.distance.max(geom::NEAR)).floor() as usize).max(1) };
    let spacing = if f.by_number || f.even {
        total / if closed { count as f64 } else { (count.max(2) - 1) as f64 }
    } else {
        f.distance.max(geom::NEAR)
    };
    (count, spacing)
}
