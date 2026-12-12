//! The numbered entities of a STEP file.

use super::keys::{k3, CornerKey, EdgeKey};
use burin_geometry::geom::Circle;
use std::collections::HashMap;

/// Numbered STEP entities, each point, vertex and edge written once.
pub(super) struct Writer {
    pub(super) lines: Vec<String>,
    pub(super) vertices: HashMap<CornerKey, usize>,
    pub(super) edges: HashMap<EdgeKey, (usize, CornerKey)>,
}

impl Writer {
    pub(super) fn add(&mut self, entity: &str) -> usize {
        self.lines.push(format!("#{}={entity};", self.lines.len() + 1));
        self.lines.len()
    }
    fn point(&mut self, p: [f64; 3]) -> usize {
        self.add(&format!("CARTESIAN_POINT('',({:.6},{:.6},{:.6}))", p[0], p[1], p[2]))
    }
    fn direction(&mut self, d: [f64; 3]) -> usize {
        self.add(&format!("DIRECTION('',({:.9},{:.9},{:.9}))", d[0], d[1], d[2]))
    }
    pub(super) fn placement(&mut self, at: [f64; 3], axis: [f64; 3], along: [f64; 3]) -> usize {
        let o = self.point(at);
        let n = self.direction(axis);
        let r = self.direction(along);
        self.add(&format!("AXIS2_PLACEMENT_3D('',#{o},#{n},#{r})"))
    }
    fn vertex(&mut self, p: [f64; 3]) -> usize {
        if let Some(v) = self.vertices.get(&k3(p)) {
            return *v;
        }
        let at = self.point(p);
        let v = self.add(&format!("VERTEX_POINT('',#{at})"));
        self.vertices.insert(k3(p), v);
        v
    }
    /// The edge through `pts` (a line, or an arc of `circle` at their height), and whether it
    /// runs their way.
    pub(super) fn edge(&mut self, pts: &[[f64; 3]], circle: Option<(usize, Circle)>) -> (usize, bool) {
        let (a, b) = (pts[0], pts[pts.len() - 1]);
        let (ka, kb) = (k3(a), k3(b));
        let middle = pts[1..pts.len() - 1].iter().map(|p| k3(*p)).min();
        let key = (ka.min(kb), ka.max(kb), circle.map_or(usize::MAX, |c| c.0), circle.and(middle));
        if let Some((e, from)) = self.edges.get(&key) {
            return (*e, *from == ka);
        }
        let (va, vb) = (self.vertex(a), self.vertex(b));
        let e = match circle {
            None => {
                let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(burin_geometry::geom::NIL);
                let o = self.point(a);
                let dir = self.direction(d.map(|v| v / len));
                let vector = self.add(&format!("VECTOR('',#{dir},{len:.6})"));
                let line = self.add(&format!("LINE('',#{o},#{vector})"));
                self.add(&format!("EDGE_CURVE('',#{va},#{vb},#{line},.T.)"))
            }
            Some((_, c)) => {
                let m = pts[1];
                let anticlockwise = (a[0] - c.c[0]) * (m[1] - c.c[1]) - (a[1] - c.c[1]) * (m[0] - c.c[0]) > 0.0;
                let axis = self.placement([c.c[0], c.c[1], a[2]], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
                let curve = self.add(&format!("CIRCLE('',#{axis},{:.6})", c.r));
                self.add(&format!("EDGE_CURVE('',#{va},#{vb},#{curve},{})", if anticlockwise { ".T." } else { ".F." }))
            }
        };
        self.edges.insert(key, (e, ka));
        (e, true)
    }
    pub(super) fn bound(&mut self, edges: &[(usize, bool)], outer: bool) -> usize {
        let oriented: Vec<String> = edges
            .iter()
            .map(|(e, way)| format!("#{}", self.add(&format!("ORIENTED_EDGE('',*,*,#{e},{})", if *way { ".T." } else { ".F." }))))
            .collect();
        let lp = self.add(&format!("EDGE_LOOP('',({}))", oriented.join(",")));
        self.add(&format!("{}('',#{lp},.T.)", if outer { "FACE_OUTER_BOUND" } else { "FACE_BOUND" }))
    }
}
