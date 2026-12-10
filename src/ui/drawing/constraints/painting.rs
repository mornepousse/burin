//! The rules drawn on the sheet: their badges, the dimensions, and what is being picked.

use super::body::round_shape;
use super::kind::{relation_icon, Kind};
use crate::geom::{self};
use crate::ui::app::*;
use crate::ui::drawing::types::Elem;
use crate::ui::icons::{self};
use crate::ui::theme;
use egui::{vec2, Color32, FontId, Rect, Stroke};

impl App {
    /// Where a rule's badge goes for one of the things it holds, and which way to shift when crowded.
    fn chip_spot(&self, e: Elem) -> Option<(egui::Pos2, egui::Vec2)> {
        let v = self.doc.vectors.iter().find(|x| x.id == e.vector())?;
        match e {
            Elem::Seg { .. } => {
                let (a, b) = self.seg_points(e)?;
                let (pa, pb) = (self.to_screen(a), self.to_screen(b));
                let mid = pa + (pb - pa) * 0.5;
                let along = (pb - pa).normalized();
                let mut out = vec2(along.y, -along.x);
                // Off to the outside of the shape, away from what is drawn inside it.
                if let Some((lo, hi)) = geom::bbox(&v.paths) {
                    let centre = self.to_screen([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]);
                    if (mid - centre).dot(out) < 0.0 {
                        out = -out;
                    }
                }
                Some((mid + out * 13.0, along))
            }
            Elem::Round { .. } => {
                let (c, r) = round_shape(v)?;
                let at = self.to_screen([c[0] + r * 0.707, c[1] - r * 0.707]);
                Some((at + vec2(11.0, 11.0), vec2(1.0, 0.0)))
            }
            Elem::Node { .. } | Elem::Centre { .. } => {
                let p = self.element_point(e)?;
                Some((self.to_screen(p) + vec2(12.0, -12.0), vec2(1.0, 0.0)))
            }
        }
    }

    /// The badges on the sheet: which rule, on which thing, and where.
    pub(crate) fn rule_chips(&self) -> Vec<(usize, Rect)> {
        let size = vec2(18.0, 18.0);
        let labels: Vec<Rect> = self
            .doc
            .constraints
            .iter()
            .filter_map(|c| self.dim_parts(c))
            .map(|p| Rect::from_center_size(p.label, vec2(p.text.chars().count() as f32 * 7.0 + 12.0, 18.0)))
            .collect();
        let mut out: Vec<(usize, Rect)> = Vec::new();
        for (i, c) in self.doc.constraints.iter().enumerate() {
            if c.kind.has_value() || c.kind == Kind::Keep {
                continue;
            }
            for e in &c.items {
                let Some((spot, shift)) = self.chip_spot(*e) else { continue };
                let mut r = Rect::from_center_size(spot, size);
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

    /// Draws the rules' small labels, and highlights what is being picked.
    pub(in crate::ui::drawing) fn paint_constraints(&self, painter: &egui::Painter) {
        let accent = Stroke::new(2.5, theme::ACCENT);
        let highlight = |e: Elem| {
            match e {
                Elem::Node { .. } | Elem::Centre { .. } => {
                    if let Some(p) = self.element_point(e) {
                        painter.circle_filled(self.to_screen(p), 5.0, theme::ACCENT);
                    }
                }
                Elem::Seg { .. } => {
                    if let Some((a, b)) = self.seg_points(e) {
                        painter.line_segment([self.to_screen(a), self.to_screen(b)], accent);
                    }
                }
                Elem::Round { v } => {
                    if let Some((c, r)) = self.doc.vectors.iter().find(|x| x.id == v).and_then(round_shape) {
                        painter.circle_stroke(self.to_screen(c), r as f32 * self.view2d.scale, accent);
                    }
                }
            };
        };
        if let Some(e) = self.rules.hover_elem {
            highlight(e);
        }
        for e in &self.rules.picks {
            highlight(*e);
        }
        if !self.rules.shown {
            return;
        }
        let conflict = self.rules.conflict;
        let dim_colour = if conflict { Color32::from_rgb(200, 50, 40) } else { Color32::from_rgb(28, 92, 196) };
        let lit_rule = self.rules.hover.or(self.rules.selected);
        for (i, c) in self.doc.constraints.iter().enumerate() {
            if c.kind.has_value() {
                if let Some(parts) = self.dim_parts(c) {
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
        // What the rule under the pointer or chosen in the list holds on to.
        if let Some(rule) = lit_rule.and_then(|i| self.doc.constraints.get(i)) {
            let lit = Stroke::new(2.5, theme::PICK);
            for e in &rule.items {
                match *e {
                    Elem::Node { .. } | Elem::Centre { .. } => {
                        if let Some(p) = self.element_point(*e) {
                            painter.circle_filled(self.to_screen(p), 5.0, theme::PICK);
                        }
                    }
                    Elem::Seg { .. } => {
                        if let Some((a, b)) = self.seg_points(*e) {
                            painter.line_segment([self.to_screen(a), self.to_screen(b)], lit);
                        }
                    }
                    Elem::Round { v } => {
                        if let Some((c, r)) = self.doc.vectors.iter().find(|x| x.id == v).and_then(round_shape) {
                            painter.circle_stroke(self.to_screen(c), r as f32 * self.view2d.scale, lit);
                        }
                    }
                }
            }
        }
        for (i, r) in self.rule_chips() {
            let Some(rule) = self.doc.constraints.get(i) else { continue };
            let on = lit_rule == Some(i);
            let fill = if conflict {
                Color32::from_rgb(170, 46, 38)
            } else if on {
                theme::PICK
            } else {
                theme::PANEL()
            };
            painter.rect_filled(r, 4.0, fill);
            icons::paint(painter, r.shrink(2.0), relation_icon(rule.kind), true);
        }
        if let Some(i) = self.rules.hover {
            let name = self.doc.constraints.get(i).map_or("", |c| c.kind.name());
            if let Some((_, r)) = self.rule_chips().into_iter().find(|(n, _)| *n == i) {
                let galley = painter.layout_no_wrap(name.to_string(), FontId::proportional(12.0), Color32::WHITE);
                let tip = Rect::from_min_size(r.right_top() + vec2(4.0, -2.0), galley.size() + vec2(8.0, 4.0));
                painter.rect_filled(tip, 3.0, theme::PANEL());
                painter.galley(tip.min + vec2(4.0, 2.0), galley, Color32::WHITE);
            }
        }
    }
}
