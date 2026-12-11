//! Copies of shapes.

use crate::geometry::geom::{self, lerp, Path, P};
use crate::project::{Doc, Prim, Vector};

impl Doc {
    /// Copies these shapes, each point put where `f` says. The copies' numbers.
    pub fn copy_shapes(&mut self, ids: &[u64], f: impl Fn(P) -> P) -> Vec<u64> {
        let items = self.shapes_in_order(ids);
        let mut made = Vec::new();
        let mut pairs = Vec::new();
        for mut v in items {
            let original = v.id;
            v.id = self.new_id();
            pairs.push((original, v.id));
            v.place(&f);
            made.push(v.id);
            self.vectors.push(v);
        }
        self.sort_out_copied_pieces(&made);
        self.join_copies_to_toolpaths(&pairs);
        made
    }

    /// A new circle on `layer`, on the side and sheet being worked on. Gives its number.
    pub fn add_circle_at(&mut self, c: P, r: f64, layer: usize) -> u64 {
        let id = self.new_id();
        self.vectors.push(Vector {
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
            face: self.active_face,
            sheet: self.active_sheet,
        });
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
            copy.id = self.new_id();
            pairs.push((v.id, copy.id));
            copy.layer = layer;
            let place = |p: P| {
                let (x, y) = (p[0] - origin[0], p[1] - origin[1]);
                [at[0] + x * c - y * s, at[1] + x * s + y * c]
            };
            copy.place(&place);
            now.push(copy.id);
            self.vectors.push(copy);
        }
        self.sort_out_copied_pieces(&now);
        self.join_copies_to_toolpaths(&pairs);
        now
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
