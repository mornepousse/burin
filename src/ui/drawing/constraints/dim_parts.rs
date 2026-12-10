//! Where a dimension's lines and label are drawn on the sheet.

use super::body::round_shape;
use super::constraint::Constraint;
use super::kind::Kind;
use crate::geom::{self, P};
use crate::ui::app::*;
use crate::ui::drawing::types::Elem;
use egui::{vec2, Rect};

/// The lines and label of a dimension as drawn on the sheet.
pub(crate) struct DimParts {
    pub lines: Vec<(egui::Pos2, egui::Pos2)>,
    pub label: egui::Pos2,
    pub text: String,
}

impl App {
    /// A dimension's lines and label, in screen positions.
    /// Where a dimension is drawn and what its label says: its value, after the variable or sum it
    /// was typed as ("len*2 = 8"), braces left out.
    pub(crate) fn dim_parts(&self, c: &Constraint) -> Option<DimParts> {
        let mut parts = self.dim_parts_of_value(c)?;
        if !c.formula.trim().is_empty() {
            let sum: String = c.formula.trim().chars().filter(|ch| *ch != '{' && *ch != '}').collect();
            parts.text = format!("{} ({sum})", parts.text);
        }
        Some(parts)
    }

    fn dim_parts_of_value(&self, c: &Constraint) -> Option<DimParts> {
        let unit_value = crate::cam::toolpath::trim((c.value * 10_000.0).round() / 10_000.0);
        let place = vec2(c.place[0] as f32, -c.place[1] as f32) * self.view2d.scale;
        match c.kind {
            Kind::Distance | Kind::DistanceX | Kind::DistanceY | Kind::LineDistance => self.length_dim_parts(c, place, unit_value),
            Kind::Diameter | Kind::Radius => self.round_dim_parts(c, place, unit_value),
            Kind::Angle => self.angle_dim_parts(c, place),
            _ => None,
        }
    }

    /// The two points a length dimension measures between.
    fn dim_ends(&self, c: &Constraint) -> Option<(P, P)> {
        Some(match (c.kind, c.items.as_slice()) {
            (Kind::LineDistance, [p, line]) => {
                let p = self.element_point(*p)?;
                let (s, e) = self.seg_points(*line)?;
                let (dx, dy) = (e[0] - s[0], e[1] - s[1]);
                let t = ((p[0] - s[0]) * dx + (p[1] - s[1]) * dy) / (dx * dx + dy * dy).max(geom::NIL);
                (p, [s[0] + dx * t, s[1] + dy * t])
            }
            (_, [line @ Elem::Seg { .. }]) => self.seg_points(*line)?,
            (_, [p, q]) => (self.element_point(*p)?, self.element_point(*q)?),
            _ => return None,
        })
    }

    /// A length: its two witness lines, the line between them with its arrows, and the label on it.
    fn length_dim_parts(&self, c: &Constraint, place: egui::Vec2, unit_value: String) -> Option<DimParts> {
        let (a, b) = self.dim_ends(c)?;
        let (p, q) = match c.kind {
            Kind::DistanceX => (a, [b[0], a[1]]),
            Kind::DistanceY => (a, [a[0], b[1]]),
            _ => (a, b),
        };
        let (sp, sq, real_b) = (self.to_screen(p), self.to_screen(q), self.to_screen(b));
        let d = sq - sp;
        let len = d.length();
        let dir = if len > 1e-3 { d / len } else { vec2(1.0, 0.0) };
        let mut n = vec2(dir.y, -dir.x);
        if n.y > 0.0 {
            n = -n;
        }
        // The side of a shape gets its dimension outside the shape.
        if let [Elem::Seg { v, .. }] = c.items.as_slice() {
            if let Some((lo, hi)) = self.doc.vectors.iter().find(|x| x.id == *v).and_then(|x| geom::bbox(&x.paths)) {
                let middle = self.to_screen([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]);
                if (sp + d * 0.5 - middle).dot(n) < -1.0 {
                    n = -n;
                }
            }
        }
        let lift = 22.0 + place.dot(n);
        let (lp, lq) = (sp + n * lift, sq + n * lift);
        let label = lp + d * 0.5 + dir * place.dot(dir);
        let mut lines = vec![(sp, lp), (real_b, lq), (lp, lq)];
        for (end, way) in [(lp, dir), (lq, -dir)] {
            let side = vec2(-way.y, way.x);
            lines.push((end, end + way * 7.0 + side * 2.5));
            lines.push((end, end + way * 7.0 - side * 2.5));
        }
        Some(DimParts { lines, label, text: unit_value })
    }

    /// A diameter or a radius: a leader from the circle's edge, with its arrow, to the label.
    fn round_dim_parts(&self, c: &Constraint, place: egui::Vec2, unit_value: String) -> Option<DimParts> {
        let Elem::Round { v } = c.items[0] else { return None };
        let (centre, r) = round_shape(self.doc.vectors.iter().find(|x| x.id == v)?)?;
        let s = self.to_screen(centre);
        let way = vec2(std::f32::consts::FRAC_1_SQRT_2, -std::f32::consts::FRAC_1_SQRT_2);
        let edge = s + way * (r as f32 * self.view2d.scale);
        let label = edge + way * 22.0 + place;
        let text = if c.kind == Kind::Radius { format!("R {unit_value}") } else { format!("\u{00D8} {unit_value}") };
        let mut lines = vec![(edge, label)];
        if c.kind == Kind::Radius {
            lines.push((s, edge));
        }
        let side = vec2(-way.y, way.x);
        lines.push((edge, edge + way * 7.0 + side * 2.5));
        lines.push((edge, edge + way * 7.0 - side * 2.5));
        Some(DimParts { lines, label, text })
    }

    /// An angle: the arc between the two lines, going away from where they meet (the angle seen).
    fn angle_dim_parts(&self, c: &Constraint, place: egui::Vec2) -> Option<DimParts> {
        let (pivot, t1, t2) = self.angle_corner(c)?;
        let s = self.to_screen(pivot);
        let wrap = |x: f64| (x + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
        let start = t1 as f32;
        let sweep = wrap(t2 - t1) as f32;
        let radius = 34.0;
        let at = |t: f32| s + vec2(t.cos(), -t.sin()) * radius;
        let mut lines = Vec::new();
        for i in 0..16 {
            let (t0, t1) = (start + sweep * i as f32 / 16.0, start + sweep * (i + 1) as f32 / 16.0);
            lines.push((at(t0), at(t1)));
        }
        let middle = start + sweep / 2.0;
        let label = s + vec2(middle.cos(), -middle.sin()) * (radius + 16.0) + place;
        Some(DimParts { lines, label, text: format!("{:.2}\u{00B0}", self.shown_value(c)) })
    }

    /// The dimension whose label is under a screen position.
    pub(crate) fn dim_at(&self, at: egui::Pos2) -> Option<usize> {
        if !self.rules.shown {
            return None;
        }
        self.doc.constraints.iter().enumerate().find_map(|(i, c)| {
            let parts = self.dim_parts(c)?;
            let size = vec2(parts.text.chars().count() as f32 * 7.0 + 10.0, 18.0);
            Rect::from_center_size(parts.label, size).contains(at).then_some(i)
        })
    }
}
