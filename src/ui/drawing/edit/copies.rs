//! Copies of the chosen shapes: in rows and columns, round a centre, along a line.

use crate::geom::{self, lerp, Path, P};
use crate::ui::app::*;

impl App {
    pub(super) fn copy_selection(&mut self, f: impl Fn(P) -> P, prim_kept: bool) -> Vec<u64> {
        let items = self.selection_in_click_order();
        let mut made = Vec::new();
        let mut pairs = Vec::new();
        for mut v in items {
            let original = v.id;
            v.id = self.doc.new_id();
            pairs.push((original, v.id));
            let before = v.paths.clone();
            v.carry_turn(&f);
            for p in v.paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
                *p = f(*p);
            }
            if !prim_kept {
                // A copy that's still the same kind of shape stays one.
                v.prim = v.prim.following(&before, &v.paths);
            }
            made.push(v.id);
            self.doc.vectors.push(v);
        }
        self.doc.sort_out_copied_pieces(&made);
        self.doc.join_copies_to_toolpaths(&pairs);
        made
    }

    pub(super) fn array_copy(&mut self, f: &XformForm, lo: P, hi: P) {
        self.checkpoint();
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
                made.extend(self.copy_selection(move |p| [p[0] + dx, p[1] + dy], false));
            }
        }
        self.finish_copies(made, f.group);
    }

    pub(super) fn circular_copy(&mut self, f: &XformForm) {
        self.checkpoint();
        let c = [f.dx, f.dy];
        let step = if f.total_angle { f.angle / f.count.max(1) as f64 } else { f.angle };
        let (lo, hi) = self.selected_bbox().unwrap_or((c, c));
        let middle = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
        let mut made = Vec::new();
        for i in 1..f.count.max(1) {
            // A positive angle goes clockwise.
            let (s, k) = (-step * i as f64).to_radians().sin_cos();
            let rotate = f.rotate_copies;
            made.extend(self.copy_selection(
                move |p| {
                    if rotate {
                        let (x, y) = (p[0] - c[0], p[1] - c[1]);
                        [c[0] + x * k - y * s, c[1] + x * s + y * k]
                    } else {
                        let (x, y) = (middle[0] - c[0], middle[1] - c[1]);
                        [p[0] + (c[0] + x * k - y * s - middle[0]), p[1] + (c[1] + x * s + y * k - middle[1])]
                    }
                },
                false,
            ));
        }
        self.finish_copies(made, f.group);
    }

    /// The originals stay selected with their copies, and go in the group with them.
    fn finish_copies(&mut self, made: Vec<u64>, group: bool) {
        self.selected.extend(made);
        if group && self.selected.len() > 1 {
            let chosen = self.selected.clone();
            self.keep_rules(|a| a.group_now(chosen));
        }
    }

    /// Copies the first selected object, or small circles, along the last selected shape.
    pub(super) fn copy_along(&mut self, f: &XformForm) {
        let items = self.selection_in_click_order();
        let Some(rail) = items.last().and_then(|v| v.paths.first()).cloned() else { return };
        let others: Vec<Vector> = items[..items.len() - 1].to_vec();
        if !f.copy_circles && others.is_empty() {
            self.status = crate::i18n::tr("Select the object to copy first, then the shape to copy along.").into();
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
        self.checkpoint();
        let layer = if f.new_layer {
            self.doc.layers.push(Layer::named("Copies"));
            self.doc.layers.len() - 1
        } else {
            self.doc.active_layer
        };
        let (blo, bhi) = geom::bbox(others.iter().flat_map(|v| v.paths.iter())).unwrap_or(([0.0, 0.0], [0.0, 0.0]));
        let origin = [(blo[0] + bhi[0]) / 2.0, (blo[1] + bhi[1]) / 2.0];
        let mut made = Vec::new();
        for i in 0..count {
            let (at, dir) = along(&route, spacing * i as f64);
            if f.copy_circles {
                made.push(self.add_circle_at(at, f.size / 2.0, layer));
                continue;
            }
            let (c, s) = if f.align { (dir[0], dir[1]) } else { (1.0, 0.0) };
            made.extend(self.copy_shapes_to(&others, origin, at, (c, s), layer));
        }
        self.selected = made;
    }

    /// A new circle on `layer`, on the side and sheet being worked on. Gives its number.
    fn add_circle_at(&mut self, c: P, r: f64, layer: usize) -> u64 {
        let id = self.doc.new_id();
        self.doc.vectors.push(Vector {
            id,
            paths: vec![Path::closed(geom::circle(c, r))],
            layer,
            prim: Prim::Circle { c, r },
            construction: false,
            members: Vec::new(),
            dimension: None,
            on_curve: None,
            turn: 0.0,
            piece: None,
            face: self.doc.active_face,
            sheet: self.doc.active_sheet,
        });
        id
    }

    /// Copies `others` onto `layer` with their middle, `origin`, put at `at` and turned by the
    /// cosine and sine in `turn`. Gives the copies' numbers.
    fn copy_shapes_to(&mut self, others: &[Vector], origin: P, at: P, turn: (f64, f64), layer: usize) -> Vec<u64> {
        let (c, s) = turn;
        let mut now = Vec::new();
        let mut pairs = Vec::new();
        for v in others {
            let mut copy = v.clone();
            copy.id = self.doc.new_id();
            pairs.push((v.id, copy.id));
            copy.layer = layer;
            copy.prim = Prim::Free;
            let place = |p: P| {
                let (x, y) = (p[0] - origin[0], p[1] - origin[1]);
                [at[0] + x * c - y * s, at[1] + x * s + y * c]
            };
            copy.turn = crate::ui::drawing::turnedbox::squared(v.turned());
            copy.carry_turn(&place);
            for p in copy.paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
                *p = place(*p);
            }
            now.push(copy.id);
            self.doc.vectors.push(copy);
        }
        self.doc.sort_out_copied_pieces(&now);
        self.doc.join_copies_to_toolpaths(&pairs);
        now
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

/// The point and direction `s` along a polyline.
fn along(pts: &[P], s: f64) -> (P, P) {
    let mut left = s.max(0.0);
    for w in pts.windows(2) {
        let d = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        if left <= d || std::ptr::eq(w.as_ptr(), pts[pts.len() - 2..].as_ptr()) {
            let t = if d > 0.0 { (left / d).min(1.0) } else { 0.0 };
            let k = d.max(geom::NIL);
            return (lerp(w[0], w[1], t), [(w[1][0] - w[0][0]) / k, (w[1][1] - w[0][1]) / k]);
        }
        left -= d;
    }
    (pts[0], [1.0, 0.0])
}
