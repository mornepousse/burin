//! Where a dimension's lines and label are drawn on the sheet.

use super::RulesState;
use crate::geom::{self};
use crate::project::constraints::{round_shape, Constraint, Kind};
use crate::project::{Doc, Elem};
use crate::ui::drawing::canvas::Camera2d;
use egui::{vec2, Rect};

/// The lines and label of a dimension as drawn on the sheet.
pub(crate) struct DimParts {
    pub lines: Vec<(egui::Pos2, egui::Pos2)>,
    pub label: egui::Pos2,
    pub text: String,
}

impl DimParts {
    /// A dimension's lines and label, in screen positions.
    /// Where a dimension is drawn and what its label says: its value, after the variable or sum it
    /// was typed as ("len*2 = 8"), braces left out.
    pub(in crate::ui) fn of(camera: &Camera2d, doc: &Doc, c: &Constraint) -> Option<DimParts> {
        let mut parts = Self::of_value(camera, doc, c)?;
        if !c.formula.trim().is_empty() {
            let sum: String = c.formula.trim().chars().filter(|ch| *ch != '{' && *ch != '}').collect();
            parts.text = format!("{} ({sum})", parts.text);
        }
        Some(parts)
    }

    fn of_value(camera: &Camera2d, doc: &Doc, c: &Constraint) -> Option<DimParts> {
        let unit_value = crate::cam::toolpath::trim((c.value * 10_000.0).round() / 10_000.0);
        // A reference dimension, set by the other rules, is shown in brackets.
        let unit_value = if c.driven { format!("({unit_value})") } else { unit_value };
        let place = vec2(c.place[0] as f32, -c.place[1] as f32) * camera.scale;
        match c.kind {
            Kind::Distance | Kind::DistanceX | Kind::DistanceY | Kind::LineDistance => {
                Self::length_parts(camera, doc, c, place, unit_value)
            }
            Kind::Diameter | Kind::Radius => Self::round_parts(camera, doc, c, place, &unit_value),
            Kind::Angle => Self::angle_parts(camera, doc, c, place),
            _ => None,
        }
    }

    /// A length: its two witness lines, the line between them with its arrows, and the label on it.
    fn length_parts(camera: &Camera2d, doc: &Doc, c: &Constraint, place: egui::Vec2, unit_value: String) -> Option<DimParts> {
        let (a, b) = c.ends(doc)?;
        let (p, q) = match c.kind {
            Kind::DistanceX => (a, [b[0], a[1]]),
            Kind::DistanceY => (a, [a[0], b[1]]),
            _ => (a, b),
        };
        let (sp, sq, real_b) = (camera.to_screen(p), camera.to_screen(q), camera.to_screen(b));
        let d = sq - sp;
        let len = d.length();
        let dir = if len > 1e-3 { d / len } else { vec2(1.0, 0.0) };
        let mut n = vec2(dir.y, -dir.x);
        if n.y > 0.0 {
            n = -n;
        }
        // The side of a shape gets its dimension outside the shape.
        if let [Elem::Seg { v, .. }] = c.items.as_slice() {
            if let Some((lo, hi)) = doc.vectors.iter().find(|x| x.id() == *v).and_then(|x| geom::bbox(&x.paths)) {
                let middle = camera.to_screen([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]);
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
    fn round_parts(camera: &Camera2d, doc: &Doc, c: &Constraint, place: egui::Vec2, unit_value: &str) -> Option<DimParts> {
        let Elem::Round { v } = c.items[0] else { return None };
        let (centre, r) = round_shape(doc.vectors.iter().find(|x| x.id() == v)?)?;
        let s = camera.to_screen(centre);
        let way = vec2(std::f32::consts::FRAC_1_SQRT_2, -std::f32::consts::FRAC_1_SQRT_2);
        let edge = s + way * (r as f32 * camera.scale);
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
    fn angle_parts(camera: &Camera2d, doc: &Doc, c: &Constraint, place: egui::Vec2) -> Option<DimParts> {
        let (pivot, t1, t2) = c.angle_corner(doc)?;
        let s = camera.to_screen(pivot);
        let wrap = |x: f64| (x + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
        let start = t1 as f32;
        let sweep = wrap(t2 - t1) as f32;
        // The arc goes where its text was put: as far from the corner, at least a little way out.
        let middle = start + sweep / 2.0;
        let label = s + vec2(middle.cos(), -middle.sin()) * 50.0 + place;
        let radius = ((label - s).length() - 16.0).max(14.0);
        let at = |t: f32| s + vec2(t.cos(), -t.sin()) * radius;
        let mut lines = Vec::new();
        for i in 0..16 {
            let (t0, t1) = (start + sweep * i as f32 / 16.0, start + sweep * (i + 1) as f32 / 16.0);
            lines.push((at(t0), at(t1)));
        }
        let text = format!("{:.2}\u{00B0}", c.shown_value(doc));
        Some(DimParts { lines, label, text: if c.driven { format!("({text})") } else { text } })
    }
}

impl RulesState {
    /// The dimension whose label is under a screen position.
    /// The dimension text or relation badge under a screen position, to be moved aside.
    pub(in crate::ui) fn label_or_badge_at(&self, doc: &Doc, camera: &Camera2d, at: egui::Pos2) -> Option<usize> {
        if !self.shown {
            return None;
        }
        self.dim_at(doc, camera, at).or_else(|| super::rule_chips(camera, doc).into_iter().find(|(_, r)| r.contains(at)).map(|(i, _)| i))
    }

    pub(in crate::ui) fn dim_at(&self, doc: &Doc, camera: &Camera2d, at: egui::Pos2) -> Option<usize> {
        if !self.shown {
            return None;
        }
        doc.constraints.iter().enumerate().find_map(|(i, c)| {
            let parts = DimParts::of(camera, doc, c)?;
            let size = vec2(parts.text.chars().count() as f32 * 7.0 + 10.0, 18.0);
            Rect::from_center_size(parts.label, size).contains(at).then_some(i)
        })
    }
}
