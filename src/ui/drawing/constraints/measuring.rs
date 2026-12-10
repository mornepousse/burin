//! Reading the drawing for the rules: where an element is, what a dimension measures, the angle seen at a corner.

use super::body::round_shape;
use super::constraint::Constraint;
use super::kind::Kind;
use crate::geom::{self, P};
use crate::ui::app::*;
use crate::ui::drawing::types::Elem;

impl App {
    /// Where an angle rule's two lines meet, and each one's direction going away from there.
    pub(super) fn angle_corner(&self, c: &Constraint) -> Option<(P, f64, f64)> {
        let (a, b) = self.seg_points(*c.items.first()?)?;
        let (e, f) = self.seg_points(*c.items.get(1)?)?;
        let (dx1, dy1, dx2, dy2) = (b[0] - a[0], b[1] - a[1], f[0] - e[0], f[1] - e[1]);
        let cross = dx1 * dy2 - dy1 * dx2;
        let pivot = if cross.abs() > geom::SAME {
            let t = ((e[0] - a[0]) * dy2 - (e[1] - a[1]) * dx2) / cross;
            [a[0] + dx1 * t, a[1] + dy1 * t]
        } else {
            [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
        };
        let away = |p: P, q: P| {
            let far = if (p[0] - pivot[0]).hypot(p[1] - pivot[1]) >= (q[0] - pivot[0]).hypot(q[1] - pivot[1]) { p } else { q };
            (far[1] - pivot[1]).atan2(far[0] - pivot[0])
        };
        Some((pivot, away(a, b), away(e, f)))
    }

    /// An angle rule as it's seen: the angle between its two lines at the corner where they meet
    /// (0 to 180 degrees), and whether the rule's own value (taken along the lines as drawn) counts
    /// the same way (+1) or the other (-1).
    pub(super) fn angle_seen(&self, c: &Constraint) -> Option<(f64, f64)> {
        let (_, t1, t2) = self.angle_corner(c)?;
        let wrap = |x: f64| (x + 180.0).rem_euclid(360.0) - 180.0;
        let between = wrap((t2 - t1).to_degrees()).abs();
        let half = |x: f64| (x + 90.0).rem_euclid(180.0) - 90.0;
        let sign = if half(c.value - between).abs() <= half(c.value + between).abs() { 1.0 } else { -1.0 };
        Some((between, sign))
    }

    /// The value shown for a rule: for an angle, the angle seen at the corner.
    pub(crate) fn shown_value(&self, c: &Constraint) -> f64 {
        if c.kind == Kind::Angle {
            if let Some((between, _)) = self.angle_seen(c) {
                return between;
            }
        }
        c.value
    }

    /// The rule's own value for a value typed as it's shown (an angle at the corner).
    pub(in crate::ui::drawing) fn rule_value(&self, c: &Constraint, shown: f64) -> f64 {
        if c.kind == Kind::Angle {
            if let Some((_, sign)) = self.angle_seen(c) {
                return (sign * shown).rem_euclid(180.0);
            }
        }
        shown
    }

    pub(super) fn element_point(&self, e: Elem) -> Option<P> {
        let v = self.doc.vectors.iter().find(|v| v.id == e.vector())?;
        match e {
            Elem::Node { path, node, .. } => v.paths.get(path)?.pts.get(node).copied(),
            Elem::Centre { .. } | Elem::Round { .. } => {
                if let Some((c, _)) = round_shape(v) {
                    return Some(c);
                }
                let (lo, hi) = geom::bbox(&v.paths)?;
                Some([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0])
            }
            Elem::Seg { path, seg, .. } => {
                let (a, b) = v.paths.get(path)?.segments().nth(seg)?;
                Some([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0])
            }
        }
    }

    pub(super) fn seg_points(&self, e: Elem) -> Option<(P, P)> {
        let Elem::Seg { v, path, seg } = e else { return None };
        self.doc.vectors.iter().find(|x| x.id == v)?.paths.get(path)?.segments().nth(seg)
    }

    /// What a dimension's value is in the drawing as it stands.
    pub(super) fn measure(&self, kind: Kind, items: &[Elem]) -> f64 {
        match (kind, items) {
            (Kind::Distance, [line @ Elem::Seg { .. }]) => self.seg_points(*line).map_or(0.0, |(a, b)| (b[0] - a[0]).hypot(b[1] - a[1])),
            (Kind::Distance, [p, q]) => match (self.element_point(*p), self.element_point(*q)) {
                (Some(a), Some(b)) => (b[0] - a[0]).hypot(b[1] - a[1]),
                _ => 0.0,
            },
            (Kind::DistanceX | Kind::DistanceY, _) => {
                let ends = match items {
                    [line @ Elem::Seg { .. }] => self.seg_points(*line),
                    [p, q] => self.element_point(*p).zip(self.element_point(*q)),
                    _ => None,
                };
                let axis = usize::from(kind == Kind::DistanceY);
                ends.map_or(0.0, |(a, b)| (b[axis] - a[axis]).abs())
            }
            (Kind::LineDistance, [p, line]) => match (self.element_point(*p), self.seg_points(*line)) {
                (Some(q), Some((a, b))) => geom_line_gap(a, b, q),
                _ => 0.0,
            },
            (Kind::Radius, [Elem::Round { v }]) => {
                self.doc.vectors.iter().find(|x| x.id == *v).and_then(round_shape).map_or(0.0, |(_, r)| r)
            }
            (Kind::Diameter, [Elem::Round { v }]) => {
                self.doc.vectors.iter().find(|x| x.id == *v).and_then(round_shape).map_or(0.0, |(_, r)| r * 2.0)
            }
            (Kind::Angle, [s1, s2]) => match (self.seg_points(*s1), self.seg_points(*s2)) {
                (Some((a, b)), Some((c, d))) => {
                    let turn = (d[1] - c[1]).atan2(d[0] - c[0]) - (b[1] - a[1]).atan2(b[0] - a[0]);
                    turn.rem_euclid(std::f64::consts::PI).to_degrees()
                }
                _ => 0.0,
            },
            _ => 0.0,
        }
    }
}

pub(super) fn geom_line_gap(a: P, b: P, p: P) -> f64 {
    let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(geom::NIL);
    (((p[0] - a[0]) * -(b[1] - a[1]) + (p[1] - a[1]) * (b[0] - a[0])) / l).abs()
}
