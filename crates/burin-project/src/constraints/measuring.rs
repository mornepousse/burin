//! Reading the drawing for the rules: what a dimension measures, and the angle seen at a corner.

use super::{round_shape, Constraint, Kind};
use crate::{Doc, Elem};
use burin_geometry::geom::{self, P};

impl Constraint {
    /// Where an angle rule's two lines meet, and each one's direction going away from there.
    pub fn angle_corner(&self, doc: &Doc) -> Option<(P, f64, f64)> {
        let (a, b) = self.items.first()?.line_in(doc)?;
        let (e, f) = self.items.get(1)?.line_in(doc)?;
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
    pub(crate) fn angle_seen(&self, doc: &Doc) -> Option<(f64, f64)> {
        let (_, t1, t2) = self.angle_corner(doc)?;
        let wrap = |x: f64| (x + 180.0).rem_euclid(360.0) - 180.0;
        let between = wrap((t2 - t1).to_degrees()).abs();
        let half = |x: f64| (x + 90.0).rem_euclid(180.0) - 90.0;
        let sign = if half(self.value - between).abs() <= half(self.value + between).abs() { 1.0 } else { -1.0 };
        Some((between, sign))
    }

    /// The value shown for a rule: for an angle, the angle seen at the corner.
    pub fn shown_value(&self, doc: &Doc) -> f64 {
        if self.kind == Kind::Angle {
            if let Some((between, _)) = self.angle_seen(doc) {
                return between;
            }
        }
        self.value
    }

    /// The rule's own value for a value typed as it's shown (an angle at the corner).
    pub fn rule_value(&self, doc: &Doc, shown: f64) -> f64 {
        if self.kind == Kind::Angle {
            if let Some((_, sign)) = self.angle_seen(doc) {
                return (sign * shown).rem_euclid(180.0);
            }
        }
        shown
    }

    /// The two points a length dimension measures between.
    pub fn ends(&self, doc: &Doc) -> Option<(P, P)> {
        Some(match (self.kind, self.items.as_slice()) {
            (Kind::LineDistance, [p, line]) => {
                let p = p.point_in(doc)?;
                let (s, e) = line.line_in(doc)?;
                let (dx, dy) = (e[0] - s[0], e[1] - s[1]);
                let t = ((p[0] - s[0]) * dx + (p[1] - s[1]) * dy) / (dx * dx + dy * dy).max(geom::NIL);
                (p, [s[0] + dx * t, s[1] + dy * t])
            }
            (_, [line @ Elem::Seg { .. }]) => line.line_in(doc)?,
            (_, [p, q]) => (p.point_in(doc)?, q.point_in(doc)?),
            _ => return None,
        })
    }

    /// What a rule ties, in words: "Rectangle 1, side 2 · Circle 1, centre".
    pub fn targets(&self, doc: &Doc) -> String {
        let part = |e: &Elem| -> String {
            let shape = doc.vectors.label(e.vector());
            match e {
                Elem::Node { node, .. } => tf!("{}, point {}", shape, node + 1),
                Elem::Seg { seg, .. } => {
                    // A line of one side is just the line.
                    let sides = doc
                        .vectors
                        .iter()
                        .find(|v| v.id() == e.vector())
                        .map_or(0, |v| v.paths.first().map_or(0, |p| p.segments().count()));
                    if sides <= 1 {
                        shape
                    } else {
                        tf!("{}, side {}", shape, seg + 1)
                    }
                }
                Elem::Centre { .. } => tf!("{}, centre", shape),
                Elem::Round { .. } => shape,
            }
        };
        self.items.iter().map(part).collect::<Vec<_>>().join(" · ")
    }
}

impl Kind {
    /// What a dimension's value is in the drawing as it stands.
    pub fn measure(self, doc: &Doc, items: &[Elem]) -> f64 {
        match (self, items) {
            (Kind::Distance, [line @ Elem::Seg { .. }]) => line.line_in(doc).map_or(0.0, |(a, b)| (b[0] - a[0]).hypot(b[1] - a[1])),
            (Kind::Distance, [p, q]) => match (p.point_in(doc), q.point_in(doc)) {
                (Some(a), Some(b)) => (b[0] - a[0]).hypot(b[1] - a[1]),
                _ => 0.0,
            },
            (Kind::DistanceX | Kind::DistanceY, _) => {
                let ends = match items {
                    [line @ Elem::Seg { .. }] => line.line_in(doc),
                    [p, q] => p.point_in(doc).zip(q.point_in(doc)),
                    _ => None,
                };
                let axis = usize::from(self == Kind::DistanceY);
                ends.map_or(0.0, |(a, b)| (b[axis] - a[axis]).abs())
            }
            (Kind::LineDistance, [p, line]) => match (p.point_in(doc), line.line_in(doc)) {
                (Some(q), Some((a, b))) => geom_line_gap(a, b, q),
                _ => 0.0,
            },
            (Kind::Radius, [Elem::Round { v }]) => doc.vectors.iter().find(|x| x.id() == *v).and_then(round_shape).map_or(0.0, |(_, r)| r),
            (Kind::Diameter, [Elem::Round { v }]) => {
                doc.vectors.iter().find(|x| x.id() == *v).and_then(round_shape).map_or(0.0, |(_, r)| r * 2.0)
            }
            (Kind::Angle, [s1, s2]) => match (s1.line_in(doc), s2.line_in(doc)) {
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

/// How far `p` is from the straight line through `a` and `b`.
pub fn geom_line_gap(a: P, b: P, p: P) -> f64 {
    let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(geom::NIL);
    (((p[0] - a[0]) * -(b[1] - a[1]) + (p[1] - a[1]) * (b[0] - a[0])) / l).abs()
}
