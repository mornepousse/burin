//! The rules drawn on the sheet: their badges, the dimensions, and what is being picked.

use super::dim_parts::DimParts;
use super::{relation_icon, RulesState};
use crate::geom::{self};
use crate::project::constraints::{round_shape, Kind};
use crate::project::{Doc, Elem};
use crate::ui::drawing::canvas::Camera2d;
use crate::ui::icons::{self};
use crate::ui::theme;
use egui::{vec2, Color32, FontId, Rect, Stroke};

impl RulesState {
    /// Draws the rules' small labels, and highlights what is being picked.
    pub(in crate::ui::drawing) fn paint_constraints(&self, doc: &Doc, camera: &Camera2d, painter: &egui::Painter) {
        let accent = Stroke::new(2.5, theme::ACCENT);
        if let Some(e) = self.hover_elem {
            highlight_element(camera, doc, painter, e, accent);
        }
        for e in &self.picks {
            highlight_element(camera, doc, painter, *e, accent);
        }
        if !self.shown {
            return;
        }
        let lit_rule = self.hover.or(self.selected);
        self.paint_rule_dimensions(doc, camera, painter, lit_rule);
        // What the rule under the pointer or chosen in the list holds on to.
        if let Some(rule) = lit_rule.and_then(|i| doc.constraints.get(i)) {
            let lit = Stroke::new(2.5, theme::PICK);
            for e in &rule.items {
                highlight_element(camera, doc, painter, *e, lit);
            }
        }
        self.paint_rule_chips(doc, camera, painter, lit_rule);
        if let Some(i) = self.hover {
            let name = doc.constraints.get(i).map_or("", |c| c.kind.name());
            if let Some((_, r)) = rule_chips(camera, doc).into_iter().find(|(n, _)| *n == i) {
                let galley = painter.layout_no_wrap(name.to_string(), FontId::proportional(12.0), Color32::WHITE);
                let tip = Rect::from_min_size(r.right_top() + vec2(4.0, -2.0), galley.size() + vec2(8.0, 4.0));
                painter.rect_filled(tip, 3.0, theme::PANEL());
                painter.galley(tip.min + vec2(4.0, 2.0), galley, Color32::WHITE);
            }
        }
    }

    /// The dimensions: their lines and their value on a small ground, red when the rules disagree.
    fn paint_rule_dimensions(&self, doc: &Doc, camera: &Camera2d, painter: &egui::Painter, lit_rule: Option<usize>) {
        let dim_colour = if self.conflict { Color32::from_rgb(200, 50, 40) } else { theme::DIMENSION };
        for (i, c) in doc.constraints.iter().enumerate() {
            if c.kind.has_value() {
                if let Some(parts) = DimParts::of(camera, doc, c) {
                    let colour = if lit_rule == Some(i) { theme::PICK } else { dim_colour };
                    for (a, b) in &parts.lines {
                        painter.line_segment([*a, *b], Stroke::new(1.0, colour));
                    }
                    let galley = painter.layout_no_wrap(parts.text.clone(), FontId::proportional(12.0), colour);
                    let rect = Rect::from_center_size(parts.label, galley.size() + vec2(6.0, 2.0));
                    painter.rect_filled(rect, 2.0, theme::SHEET);
                    painter.galley(rect.min + vec2(3.0, 1.0), galley, colour);
                }
            }
        }
    }

    /// The relations' badges, each with its picture.
    fn paint_rule_chips(&self, doc: &Doc, camera: &Camera2d, painter: &egui::Painter, lit_rule: Option<usize>) {
        for (i, r) in rule_chips(camera, doc) {
            let Some(rule) = doc.constraints.get(i) else { continue };
            let on = lit_rule == Some(i);
            let fill = if self.conflict {
                Color32::from_rgb(170, 46, 38)
            } else if on {
                theme::PICK
            } else {
                theme::PANEL()
            };
            painter.rect_filled(r, 4.0, fill);
            icons::paint(painter, r.shrink(2.0), relation_icon(rule.kind), true);
        }
    }
}

/// Where a rule's badge goes for one of the things it holds, and which way to shift when crowded.
fn chip_spot(camera: &Camera2d, doc: &Doc, e: Elem) -> Option<(egui::Pos2, egui::Vec2)> {
    let v = doc.vectors.iter().find(|x| x.id() == e.vector())?;
    match e {
        Elem::Seg { .. } => {
            let (a, b) = e.line_in(doc)?;
            let (pa, pb) = (camera.to_screen(a), camera.to_screen(b));
            let mid = pa + (pb - pa) * 0.5;
            let along = (pb - pa).normalized();
            let mut out = vec2(along.y, -along.x);
            // Off to the outside of the shape, away from what is drawn inside it.
            if let Some((lo, hi)) = geom::bbox(&v.paths) {
                let centre = camera.to_screen([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]);
                if (mid - centre).dot(out) < 0.0 {
                    out = -out;
                }
            }
            Some((mid + out * 13.0, along))
        }
        Elem::Round { .. } => {
            let (c, r) = round_shape(v)?;
            let at = camera.to_screen([c[0] + r * 0.707, c[1] - r * 0.707]);
            Some((at + vec2(11.0, 11.0), vec2(1.0, 0.0)))
        }
        Elem::Node { .. } | Elem::Centre { .. } => {
            let p = e.point_in(doc)?;
            Some((camera.to_screen(p) + vec2(12.0, -12.0), vec2(1.0, 0.0)))
        }
        Elem::SheetCorner { .. } | Elem::SheetEdge { .. } => None,
    }
}

/// The badges on the sheet: which rule, on which thing, and where.
pub(in crate::ui) fn rule_chips(camera: &Camera2d, doc: &Doc) -> Vec<(usize, Rect)> {
    let size = vec2(18.0, 18.0);
    let labels: Vec<Rect> = doc
        .constraints
        .iter()
        .filter_map(|c| DimParts::of(camera, doc, c))
        .map(|p| Rect::from_center_size(p.label, vec2(p.text.chars().count() as f32 * 7.0 + 12.0, 18.0)))
        .collect();
    let mut out: Vec<(usize, Rect)> = Vec::new();
    for (i, c) in doc.constraints.iter().enumerate() {
        if c.kind.has_value() || c.kind == Kind::Keep {
            continue;
        }
        // A badge moved aside by hand stays where it was put, beside what it holds.
        let moved = vec2(c.place[0] as f32, -c.place[1] as f32) * camera.scale;
        let by_hand = c.place != [0.0, 0.0];
        for e in &c.items {
            let Some((spot, shift)) = chip_spot(camera, doc, *e) else { continue };
            let mut r = Rect::from_center_size(spot + moved, size);
            if by_hand {
                out.push((i, r));
                continue;
            }
            // Side by side rather than on top of a dimension or of each other.
            for _ in 0..12 {
                let taken = labels.iter().any(|l| l.intersects(r)) || out.iter().any(|(_, o)| o.expand(1.0).intersects(r));
                if !taken {
                    break;
                }
                r = r.translate(shift * 20.0);
            }
            out.push((i, r));
        }
    }
    out
}

/// Lights one thing a rule holds: a point as a dot, a line or a circle drawn over in `stroke`.
fn highlight_element(camera: &Camera2d, doc: &Doc, painter: &egui::Painter, e: Elem, stroke: Stroke) {
    match e {
        Elem::Node { .. } | Elem::Centre { .. } | Elem::SheetCorner { .. } => {
            if let Some(p) = e.point_in(doc) {
                painter.circle_filled(camera.to_screen(p), 5.0, stroke.color);
            }
        }
        Elem::Seg { .. } | Elem::SheetEdge { .. } => {
            if let Some((a, b)) = e.line_in(doc) {
                painter.line_segment([camera.to_screen(a), camera.to_screen(b)], stroke);
            }
        }
        Elem::Round { v } => {
            if let Some((c, r)) = doc.vectors.iter().find(|x| x.id() == v).and_then(round_shape) {
                painter.circle_stroke(camera.to_screen(c), r as f32 * camera.scale, stroke);
            }
        }
    }
}
