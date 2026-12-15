//! One rule of the drawing: how it nudges its points towards holding, and how far it is from holding.

use super::body::{body_of, node_usable, Body};
use super::kind::Kind;
use super::vars::{keep_target, line_gap, pull, rotate_seg, seg_angle, seg_len, set_len, to_line, Vars};
use crate::{Doc, Elem};
use burin_geometry::geom::P;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Constraint {
    pub kind: Kind,
    pub items: Vec<Elem>,
    pub value: f64,
    /// Where a fixed point stays.
    pub at: P,
    /// How far a dimension's label was dragged from its usual place.
    #[serde(default)]
    pub place: P,
    /// The sum a dimension's value was typed as (`{name}` of a variable, say): changing the
    /// variable changes the dimension.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub formula: String,
    /// A reference dimension: the other rules already set it, so it is shown (in brackets) and
    /// its value follows the drawing, but it never moves anything.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub driven: bool,
    /// For each item that is a circle's centre, where a distance meets that circle: its centre
    /// (the default, and when this is empty), the edge nearer the other item, or the far edge.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edges: Vec<Edge>,
}

/// Where a distance meets a circle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Edge {
    #[default]
    Centre,
    Near,
    Far,
}

impl Edge {
    /// What it adds to the distance measured from the centre, for a circle of radius `r`.
    pub fn allowance(self, r: f64) -> f64 {
        match self {
            Edge::Centre => 0.0,
            Edge::Near => -r,
            Edge::Far => r,
        }
    }
}

impl Constraint {
    /// The two points a rule on "a line, or two points" works on.
    fn pair(&self, x: &Vars, doc: &Doc) -> Option<(usize, usize)> {
        match self.items.as_slice() {
            [line @ Elem::Seg { .. }] => x.seg(*line, doc),
            [p, q] => Some((x.point(*p)?, x.point(*q)?)),
            _ => None,
        }
    }

    /// The value counted from circles' centres: the edges chosen taken off.
    fn centre_value(&self, x: &Vars) -> f64 {
        let off: f64 = self
            .edges
            .iter()
            .zip(&self.items)
            .filter_map(|(edge, e)| match e {
                Elem::Centre { v } | Elem::Round { v } => x.radius.get(v).map(|r| edge.allowance(r.0)),
                _ => None,
            })
            .sum();
        self.value - off
    }

    /// Moves things towards satisfying this rule.
    pub(crate) fn project(&self, x: &mut Vars, doc: &Doc) {
        let items = &self.items;
        match self.kind {
            Kind::Keep => self.project_keep(x),
            Kind::Collinear => {
                let (Some(s1), Some(s2)) = (x.seg(items[0], doc), x.seg(items[1], doc)) else { return };
                to_line(x, s2.0, s1, 0.0);
                to_line(x, s2.1, s1, 0.0);
            }
            Kind::PointOnLine | Kind::LineDistance => {
                let (Some(p), Some(s)) = (x.point(items[0]), x.seg(items[1], doc)) else { return };
                let target = if self.kind == Kind::LineDistance { self.centre_value(x) } else { 0.0 };
                to_line(x, p, s, target);
            }
            Kind::PointOnCircle => {
                let (Some(p), Some(c), Elem::Round { v }) = (x.point(items[0]), x.point(items[1]), items[1]) else { return };
                let r = x.radius[&v].0;
                pull(x, p, c, r);
            }
            Kind::Symmetric => self.project_symmetric(x, doc),
            Kind::DistanceX | Kind::DistanceY => self.project_distance_along(x, doc),
            Kind::Radius => {
                if let Elem::Round { v } = items[0] {
                    let f = x.radius[&v].1;
                    x.radius.insert(v, (self.value, f));
                }
            }
            Kind::Coincident | Kind::Concentric => {
                if let (Some(a), Some(b)) = (x.point(items[0]), x.point(items[1])) {
                    pull(x, a, b, 0.0);
                }
            }
            Kind::Horizontal | Kind::Vertical if self.to_a_middle() => self.project_to_middle(x, doc),
            Kind::Horizontal | Kind::Vertical => self.project_aligned(x, doc),
            Kind::Parallel | Kind::Perpendicular | Kind::Angle => self.project_angle(x, doc),
            Kind::Equal => self.project_equal(x, doc),
            Kind::Tangent => self.project_tangent(x, doc),
            Kind::Midpoint => self.project_midpoint(x, doc),
            Kind::Fixed => {
                if let Some(p) = x.point(items[0]) {
                    x.pts[p] = self.at;
                }
            }
            Kind::Distance => self.project_distance(x, doc),
            Kind::Diameter => {
                if let Elem::Round { v } = items[0] {
                    let f = x.radius[&v].1;
                    x.radius.insert(v, (self.value / 2.0, f));
                }
            }
        }
    }

    /// Brings a line's two ends, or two points, to the distance wanted.
    fn project_distance(&self, x: &mut Vars, doc: &Doc) {
        match self.items.as_slice() {
            [line @ Elem::Seg { .. }] => {
                if let Some((a, b)) = x.seg(*line, doc) {
                    pull(x, a, b, self.value);
                }
            }
            [p, q] => {
                if let (Some(a), Some(b)) = (x.point(*p), x.point(*q)) {
                    pull(x, a, b, self.centre_value(x));
                }
            }
            _ => {}
        }
    }

    /// Pulls the fillet's ends to the distance wanted.
    fn project_keep(&self, x: &mut Vars) {
        let items = &self.items;
        let (Some(a), Some(b), Some(edge)) = (x.point(items[0]), x.point(items[1]), x.point(items[2])) else { return };
        let wanted = keep_target(x, a, edge, self.at);
        let e = [x.pts[b][0] - wanted[0], x.pts[b][1] - wanted[1]];
        let total = x.free[a] + x.free[b];
        if total > 0.0 {
            x.shift(a, [e[0] / total, e[1] / total]);
            x.shift(b, [-e[0] / total, -e[1] / total]);
        }
    }

    /// Mirrors two points across a line.
    fn project_symmetric(&self, x: &mut Vars, doc: &Doc) {
        let items = &self.items;
        let (Some(a), Some(b), Some(s)) = (x.point(items[0]), x.point(items[1]), x.seg(items[2], doc)) else { return };
        let total = x.free[a] + x.free[b];
        if total == 0.0 {
            return;
        }
        let mid = [(x.pts[a][0] + x.pts[b][0]) / 2.0, (x.pts[a][1] + x.pts[b][1]) / 2.0];
        let (gap, n) = line_gap(x, s, mid);
        let dir = [n[1], -n[0]];
        let along = (x.pts[b][0] - x.pts[a][0]) * dir[0] + (x.pts[b][1] - x.pts[a][1]) * dir[1];
        let (step, slide) = (gap * 2.0 / total, along / total);
        x.shift(a, [-n[0] * step + dir[0] * slide, -n[1] * step + dir[1] * slide]);
        x.shift(b, [-n[0] * step - dir[0] * slide, -n[1] * step - dir[1] * slide]);
    }

    /// The points each end of an axis distance stands for: a point alone, or both ends of a
    /// line, which then moves whole and keeps its slant. One line alone: its two ends.
    fn along_ends(&self, x: &Vars, doc: &Doc) -> Option<(Vec<usize>, Vec<usize>)> {
        let side = |e: Elem| match e {
            Elem::Seg { .. } | Elem::SheetEdge { .. } => x.seg(e, doc).map(|(a, b)| vec![a, b]),
            _ => x.point(e).map(|p| vec![p]),
        };
        match self.items.as_slice() {
            [line @ Elem::Seg { .. }] => x.seg(*line, doc).map(|(a, b)| (vec![a], vec![b])),
            [p, q] => Some((side(*p)?, side(*q)?)),
            _ => None,
        }
    }

    /// Sets the distance between two points, or the middles of two lines, along one axis.
    fn project_distance_along(&self, x: &mut Vars, doc: &Doc) {
        let Some((a, b)) = self.along_ends(x, doc) else { return };
        let axis = usize::from(self.kind == Kind::DistanceY);
        let now = mean_along(x, &b, axis) - mean_along(x, &a, axis);
        let side = if now >= 0.0 { 1.0 } else { -1.0 };
        let total = mean_free(x, &a) + mean_free(x, &b);
        if total > 0.0 {
            let err = (now - side * self.centre_value(x)) / total;
            let d = if axis == 0 { [err, 0.0] } else { [0.0, err] };
            for &i in &a {
                x.shift(i, d);
            }
            for &i in &b {
                x.shift(i, [-d[0], -d[1]]);
            }
        }
    }

    /// Whether a horizontal or vertical rule ties a point to the middle of a line.
    fn to_a_middle(&self) -> bool {
        self.items.len() == 2 && self.items.iter().any(|e| matches!(e, Elem::Seg { .. } | Elem::SheetEdge { .. }))
    }

    /// Puts a point and the middle of a line on one horizontal or vertical line: the point and
    /// the line's two ends move by the same amount, as their freedom allows.
    fn project_to_middle(&self, x: &mut Vars, doc: &Doc) {
        let Some((a, b)) = self.along_ends(x, doc) else { return };
        let axis = usize::from(self.kind == Kind::Horizontal);
        let total = mean_free(x, &a) + mean_free(x, &b);
        if total > 0.0 {
            let err = (mean_along(x, &b, axis) - mean_along(x, &a, axis)) / total;
            let d = if axis == 0 { [err, 0.0] } else { [0.0, err] };
            for &i in &a {
                x.shift(i, d);
            }
            for &i in &b {
                x.shift(i, [-d[0], -d[1]]);
            }
        }
    }

    /// Puts two points on one horizontal or vertical line.
    fn project_aligned(&self, x: &mut Vars, doc: &Doc) {
        let Some((a, b)) = self.pair(x, doc) else { return };
        // The coordinate both ends must share.
        let axis = usize::from(self.kind == Kind::Horizontal);
        let (fa, fb) = (x.free[a], x.free[b]);
        if fa + fb > 0.0 {
            let shared = if fa == 0.0 {
                x.pts[a][axis]
            } else if fb == 0.0 {
                x.pts[b][axis]
            } else {
                (x.pts[a][axis] + x.pts[b][axis]) / 2.0
            };
            x.pts[a][axis] = shared;
            x.pts[b][axis] = shared;
        }
    }

    /// Turns two lines towards the angle wanted between them.
    fn project_angle(&self, x: &mut Vars, doc: &Doc) {
        let items = &self.items;
        let (Some(s1), Some(s2)) = (x.seg(items[0], doc), x.seg(items[1], doc)) else { return };
        let wanted = match self.kind {
            Kind::Parallel => 0.0,
            Kind::Perpendicular => std::f64::consts::FRAC_PI_2,
            _ => self.value.to_radians(),
        };
        let err = wrap_half_turn(seg_angle(x, s2) - seg_angle(x, s1) - wanted);
        let m1 = x.free[s1.0] + x.free[s1.1];
        let m2 = x.free[s2.0] + x.free[s2.1];
        if m1 + m2 > 0.0 {
            rotate_seg(x, s1, err * m1 / (m1 + m2));
            rotate_seg(x, s2, -err * m2 / (m1 + m2));
        }
    }

    /// Makes two circles, or two lines, the same size.
    fn project_equal(&self, x: &mut Vars, doc: &Doc) {
        let items = &self.items;
        match (items[0], items[1]) {
            (Elem::Round { v: a }, Elem::Round { v: b }) => {
                let ((ra, fa), (rb, fb)) = (x.radius[&a], x.radius[&b]);
                let target = if fa + fb == 0.0 { return } else { (ra * fa + rb * fb) / (fa + fb) };
                let target = if fa == 0.0 {
                    ra
                } else if fb == 0.0 {
                    rb
                } else {
                    target
                };
                x.radius.insert(a, (target, fa));
                x.radius.insert(b, (target, fb));
            }
            _ => {
                let (Some(s1), Some(s2)) = (x.seg(items[0], doc), x.seg(items[1], doc)) else { return };
                let (l1, l2) = (seg_len(x, s1), seg_len(x, s2));
                let (m1, m2) = (x.free[s1.0] + x.free[s1.1], x.free[s2.0] + x.free[s2.1]);
                if m1 + m2 > 0.0 {
                    let target = (l1 * m1 + l2 * m2) / (m1 + m2);
                    let target = if m1 == 0.0 {
                        l1
                    } else if m2 == 0.0 {
                        l2
                    } else {
                        target
                    };
                    set_len(x, s1, target);
                    set_len(x, s2, target);
                }
            }
        }
    }

    /// Brings a line and a circle, or two circles, to touch.
    fn project_tangent(&self, x: &mut Vars, doc: &Doc) {
        let items = &self.items;
        match (items[0], items[1]) {
            (Elem::Round { v: a }, Elem::Round { v: b }) => {
                let (Some(i), Some(j)) = (x.point(items[0]), x.point(items[1])) else { return };
                let (ra, rb) = (x.radius[&a].0, x.radius[&b].0);
                let d = (x.pts[i][0] - x.pts[j][0]).hypot(x.pts[i][1] - x.pts[j][1]);
                let target = if d < (ra - rb).abs().max(ra.min(rb)) { (ra - rb).abs() } else { ra + rb };
                pull(x, i, j, target);
            }
            (line, Elem::Round { v }) | (Elem::Round { v }, line) => {
                let Some(s) = x.seg(line, doc) else { return };
                let Some(c) = x.point(Elem::Round { v }) else { return };
                let r = x.radius[&v].0;
                let (gap, n) = line_gap(x, s, x.pts[c]);
                let err = gap.abs() - r;
                let side = if gap >= 0.0 { 1.0 } else { -1.0 };
                let total = x.free[c] + x.free[s.0].min(x.free[s.1]);
                if total > 0.0 {
                    let d = err * side / total;
                    x.shift(c, [-n[0] * d, -n[1] * d]);
                    x.shift(s.0, [n[0] * d, n[1] * d]);
                    x.shift(s.1, [n[0] * d, n[1] * d]);
                }
            }
            _ => {}
        }
    }

    /// Brings a point to the middle of a line.
    fn project_midpoint(&self, x: &mut Vars, doc: &Doc) {
        let items = &self.items;
        let (Some(p), Some(s)) = (x.point(items[0]), x.seg(items[1], doc)) else { return };
        let mid = [(x.pts[s.0][0] + x.pts[s.1][0]) / 2.0, (x.pts[s.0][1] + x.pts[s.1][1]) / 2.0];
        let e = [x.pts[p][0] - mid[0], x.pts[p][1] - mid[1]];
        let line = (x.free[s.0] + x.free[s.1]) / 2.0;
        let total = x.free[p] + line;
        if total > 0.0 {
            x.shift(p, [-e[0] / total, -e[1] / total]);
            x.shift(s.0, [e[0] / total, e[1] / total]);
            x.shift(s.1, [e[0] / total, e[1] / total]);
        }
    }

    /// How far this rule is from holding, in job units.
    pub(crate) fn error(&self, x: &Vars, doc: &Doc) -> f64 {
        let items = &self.items;
        match self.kind {
            Kind::Keep => self.keep_error(x),
            Kind::Collinear => match (x.seg(items[0], doc), x.seg(items[1], doc)) {
                (Some(s1), Some(s2)) => line_gap(x, s1, x.pts[s2.0]).0.abs().max(line_gap(x, s1, x.pts[s2.1]).0.abs()),
                _ => 0.0,
            },
            Kind::PointOnLine | Kind::LineDistance => self.line_distance_error(x, doc),
            Kind::PointOnCircle => match (x.point(items[0]), x.point(items[1]), items[1]) {
                (Some(p), Some(c), Elem::Round { v }) => (apart(x, p, c) - x.radius[&v].0).abs(),
                _ => 0.0,
            },
            Kind::Symmetric => self.symmetric_error(x, doc),
            Kind::DistanceX | Kind::DistanceY => self.along_ends(x, doc).map_or(0.0, |(a, b)| {
                let axis = usize::from(self.kind == Kind::DistanceY);
                ((mean_along(x, &b, axis) - mean_along(x, &a, axis)).abs() - self.centre_value(x)).abs()
            }),
            Kind::Radius => match items[0] {
                Elem::Round { v } => (x.radius[&v].0 - self.value).abs(),
                _ => 0.0,
            },
            Kind::Coincident | Kind::Concentric => match (x.point(items[0]), x.point(items[1])) {
                (Some(a), Some(b)) => apart(x, a, b),
                _ => 0.0,
            },
            Kind::Horizontal | Kind::Vertical if self.to_a_middle() => self.along_ends(x, doc).map_or(0.0, |(a, b)| {
                let axis = usize::from(self.kind == Kind::Horizontal);
                (mean_along(x, &a, axis) - mean_along(x, &b, axis)).abs()
            }),
            Kind::Horizontal | Kind::Vertical => self.pair(x, doc).map_or(0.0, |(a, b)| {
                let axis = usize::from(self.kind == Kind::Horizontal);
                (x.pts[a][axis] - x.pts[b][axis]).abs()
            }),
            Kind::Parallel | Kind::Perpendicular | Kind::Angle => self.angle_error(x, doc),
            Kind::Equal => self.equal_error(x, doc),
            Kind::Tangent => self.tangent_error(x, doc),
            Kind::Midpoint => self.midpoint_error(x, doc),
            Kind::Fixed => x.point(items[0]).map_or(0.0, |p| (x.pts[p][0] - self.at[0]).hypot(x.pts[p][1] - self.at[1])),
            Kind::Distance => self.distance_error(x, doc),
            Kind::Diameter => match items[0] {
                Elem::Round { v } => (x.radius[&v].0 * 2.0 - self.value).abs(),
                _ => 0.0,
            },
        }
    }

    /// How far a fillet's far end is from where it belongs.
    fn keep_error(&self, x: &Vars) -> f64 {
        let items = &self.items;
        match (x.point(items[0]), x.point(items[1]), x.point(items[2])) {
            (Some(a), Some(b), Some(edge)) => {
                let wanted = keep_target(x, a, edge, self.at);
                (x.pts[b][0] - wanted[0]).hypot(x.pts[b][1] - wanted[1])
            }
            _ => 0.0,
        }
    }

    /// How far a point is from its line, or from the distance wanted from it.
    fn line_distance_error(&self, x: &Vars, doc: &Doc) -> f64 {
        let items = &self.items;
        match (x.point(items[0]), x.seg(items[1], doc)) {
            (Some(p), Some(s)) => {
                let target = if self.kind == Kind::LineDistance { self.centre_value(x) } else { 0.0 };
                (line_gap(x, s, x.pts[p]).0.abs() - target).abs()
            }
            _ => 0.0,
        }
    }

    /// How far two points are from mirroring each other across the line.
    fn symmetric_error(&self, x: &Vars, doc: &Doc) -> f64 {
        let items = &self.items;
        match (x.point(items[0]), x.point(items[1]), x.seg(items[2], doc)) {
            (Some(a), Some(b), Some(s)) => {
                let mid = [(x.pts[a][0] + x.pts[b][0]) / 2.0, (x.pts[a][1] + x.pts[b][1]) / 2.0];
                let (gap, n) = line_gap(x, s, mid);
                let dir = [n[1], -n[0]];
                let along = (x.pts[b][0] - x.pts[a][0]) * dir[0] + (x.pts[b][1] - x.pts[a][1]) * dir[1];
                gap.abs() + along.abs()
            }
            _ => 0.0,
        }
    }

    /// How far two lines are from the angle wanted between them, as a length at the longer one's end.
    fn angle_error(&self, x: &Vars, doc: &Doc) -> f64 {
        let items = &self.items;
        match (x.seg(items[0], doc), x.seg(items[1], doc)) {
            (Some(s1), Some(s2)) => {
                let wanted = match self.kind {
                    Kind::Parallel => 0.0,
                    Kind::Perpendicular => std::f64::consts::FRAC_PI_2,
                    _ => self.value.to_radians(),
                };
                wrap_half_turn(seg_angle(x, s2) - seg_angle(x, s1) - wanted).abs() * seg_len(x, s1).max(seg_len(x, s2))
            }
            _ => 0.0,
        }
    }

    /// How far two circles, or two lines, are from the same size.
    fn equal_error(&self, x: &Vars, doc: &Doc) -> f64 {
        let items = &self.items;
        match (items[0], items[1]) {
            (Elem::Round { v: a }, Elem::Round { v: b }) => (x.radius[&a].0 - x.radius[&b].0).abs(),
            _ => match (x.seg(items[0], doc), x.seg(items[1], doc)) {
                (Some(s1), Some(s2)) => (seg_len(x, s1) - seg_len(x, s2)).abs(),
                _ => 0.0,
            },
        }
    }

    /// How far a line and a circle, or two circles, are from touching.
    fn tangent_error(&self, x: &Vars, doc: &Doc) -> f64 {
        let items = &self.items;
        match (items[0], items[1]) {
            (Elem::Round { v: a }, Elem::Round { v: b }) => match (x.point(items[0]), x.point(items[1])) {
                (Some(i), Some(j)) => {
                    let (ra, rb) = (x.radius[&a].0, x.radius[&b].0);
                    let d = apart(x, i, j);
                    (d - (ra + rb)).abs().min((d - (ra - rb).abs()).abs())
                }
                _ => 0.0,
            },
            (line, Elem::Round { v }) | (Elem::Round { v }, line) => match (x.seg(line, doc), x.point(Elem::Round { v })) {
                (Some(s), Some(c)) => (line_gap(x, s, x.pts[c]).0.abs() - x.radius[&v].0).abs(),
                _ => 0.0,
            },
            _ => 0.0,
        }
    }

    /// How far a point is from the middle of its line.
    fn midpoint_error(&self, x: &Vars, doc: &Doc) -> f64 {
        let items = &self.items;
        match (x.point(items[0]), x.seg(items[1], doc)) {
            (Some(p), Some(s)) => {
                let mid = [(x.pts[s.0][0] + x.pts[s.1][0]) / 2.0, (x.pts[s.0][1] + x.pts[s.1][1]) / 2.0];
                (x.pts[p][0] - mid[0]).hypot(x.pts[p][1] - mid[1])
            }
            _ => 0.0,
        }
    }

    /// How far a line's length, or two points' distance, is from the value wanted.
    fn distance_error(&self, x: &Vars, doc: &Doc) -> f64 {
        match self.items.as_slice() {
            [line @ Elem::Seg { .. }] => x.seg(*line, doc).map_or(0.0, |(a, b)| (apart(x, a, b) - self.value).abs()),
            [p, q] => match (x.point(*p), x.point(*q)) {
                (Some(a), Some(b)) => (apart(x, a, b) - self.centre_value(x)).abs(),
                _ => 0.0,
            },
            _ => 0.0,
        }
    }

    pub fn valid(&self, doc: &Doc) -> bool {
        self.items.iter().all(|e| {
            match *e {
                Elem::SheetCorner { corner } => return corner < 4,
                Elem::SheetEdge { side } => return side < 4,
                _ => {}
            }
            let Some(v) = doc.vectors.iter().find(|v| v.id() == e.vector()) else { return false };
            match *e {
                Elem::Node { path, node, .. } => node_usable(v, path, node),
                Elem::Seg { path, seg, .. } => body_of(v) == Body::Nodes && v.paths.get(path).is_some_and(|p| seg < p.segments().count()),
                Elem::Centre { .. } => body_of(v) != Body::Nodes,
                Elem::Round { .. } => matches!(body_of(v), Body::Round | Body::Arc),
                Elem::SheetCorner { .. } | Elem::SheetEdge { .. } => true,
            }
        })
    }
}

/// The distance between two of the solver's points.
fn apart(x: &Vars, a: usize, b: usize) -> f64 {
    (x.pts[a][0] - x.pts[b][0]).hypot(x.pts[a][1] - x.pts[b][1])
}

fn wrap_half_turn(a: f64) -> f64 {
    let pi = std::f64::consts::PI;
    let mut x = a.rem_euclid(pi);
    if x > pi / 2.0 {
        x -= pi;
    }
    x
}

/// Where points stand on one axis, on average.
fn mean_along(x: &Vars, pts: &[usize], axis: usize) -> f64 {
    pts.iter().map(|&i| x.pts[i][axis]).sum::<f64>() / pts.len().max(1) as f64
}

/// How free points are to move, on average: a line with both ends free counts as one point.
fn mean_free(x: &Vars, pts: &[usize]) -> f64 {
    pts.iter().map(|&i| x.free[i]).sum::<f64>() / pts.len().max(1) as f64
}
