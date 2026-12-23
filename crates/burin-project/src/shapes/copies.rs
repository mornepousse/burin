//! Copies of shapes.

use crate::{Doc, Prim, Vector};
use burin_geometry::geom::{self, lerp, Path, P};

impl Doc {
    /// Copies these shapes, each point put where `f` says. The copies' numbers.
    pub fn copy_shapes(&mut self, ids: &[u64], f: impl Fn(P) -> P) -> Vec<u64> {
        let items = self.vectors.in_order(ids);
        let mut made = Vec::new();
        let mut pairs = Vec::new();
        for mut v in items {
            let original = v.id();
            v.set_id(self.new_id());
            pairs.push((original, v.id()));
            v.place(&f);
            made.push(v.id());
            self.vectors.push(v);
        }
        self.pieces_mut().sort_out_copies(&made);
        self.join_copies_to_toolpaths(&pairs);
        made
    }

    /// Copies of `items` put exactly where they are, as a paste or an Alt-drag makes them: each a
    /// number of its own, on its own layer (the person's report: a selection over several layers came
    /// back on one), or the active one when that layer is gone or locked; on the sheet and side
    /// showing; in pieces and toolpaths as their originals are. The copies' numbers.
    pub fn paste_copies(&mut self, items: Vec<Vector>) -> Vec<u64> {
        let mut made = Vec::new();
        let mut pairs = Vec::new();
        for mut v in items {
            let original = v.id();
            self.renumber(&mut v);
            pairs.push((original, v.id()));
            if !self.layers.get(v.layer).is_some_and(|l| !l.locked) {
                v.layer = self.active_layer;
            }
            v.sheet = self.active_sheet;
            v.face = self.active_face;
            made.push(v.id());
            self.vectors.push(v);
        }
        self.pieces_mut().sort_out_copies(&made);
        self.join_copies_to_toolpaths(&pairs);
        made
    }

    /// A new circle on `layer`, on the side and sheet being worked on. Gives its number.
    pub fn add_circle_at(&mut self, c: P, r: f64, layer: usize) -> u64 {
        let id = self.new_id();
        self.vectors.push(Vector::new(id, vec![Path::closed(geom::circle(c, r))], Prim::Circle { c, r }).placed(
            layer,
            self.active_face,
            self.active_sheet,
        ));
        id
    }

    /// Copies `others` onto `layer` with their middle, `origin`, put at `at` and turned by the
    /// cosine and sine in `turn`. Gives the copies' numbers.
    pub fn copy_shapes_to(&mut self, others: &[Vector], origin: P, at: P, turn: (f64, f64), layer: usize) -> Vec<u64> {
        let (c, s) = turn;
        let mut now = Vec::new();
        let mut pairs = Vec::new();
        for v in others {
            let mut copy = v.clone();
            copy.set_id(self.new_id());
            pairs.push((v.id(), copy.id()));
            copy.layer = layer;
            let place = |p: P| {
                let (x, y) = (p[0] - origin[0], p[1] - origin[1]);
                [at[0] + x * c - y * s, at[1] + x * s + y * c]
            };
            copy.place(&place);
            now.push(copy.id());
            self.vectors.push(copy);
        }
        self.pieces_mut().sort_out_copies(&now);
        self.join_copies_to_toolpaths(&pairs);
        now
    }

    /// A copy in a piece is cut by the same toolpaths as what it was copied from. They then count
    /// as out of date, as for any change of shape, until Recalculate. A copied text on a curve
    /// follows the copy of the curve.
    pub fn join_copies_to_toolpaths(&mut self, pairs: &[(u64, u64)]) {
        for v in self.vectors.iter_mut().filter(|v| pairs.iter().any(|(_, copy)| *copy == v.id())) {
            if let Some(on) = &mut v.on_curve {
                on.curve = pairs.iter().find(|(of, _)| *of == on.curve).map_or(on.curve, |(_, copy)| *copy);
            }
        }
        let in_piece: Vec<(u64, u64)> =
            pairs.iter().copied().filter(|(_, copy)| self.vectors.iter().any(|v| v.id() == *copy && v.piece.is_some())).collect();
        for t in &mut self.toolpaths {
            for (original, copy) in &in_piece {
                if t.op.source.contains(original) && !t.op.source.contains(copy) {
                    t.op.source.push(*copy);
                }
            }
        }
    }
}

/// The point and direction `s` along a polyline.
pub fn along(pts: &[P], s: f64) -> (P, P) {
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
