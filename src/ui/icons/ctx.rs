//! What every icon is drawn with: the pen that places, tints and fades its lines.

use super::{BLACK, INK, PAPER, SLATE, SLATE_EDGE, TEAL, WOOD, WOOD_DARK};
use egui::{vec2, Align2, Color32, FontId, Painter, Rect, Shape, Stroke, StrokeKind};

/// What every icon's drawing shares: the painter, where the icon's middle is, how big a unit is,
/// and how a colour is turned into the one actually used (section tint, light look, disabled).
pub(super) struct Ctx<'a> {
    pub(super) p: &'a Painter,
    pub(super) c: egui::Pos2,
    pub(super) s: f32,
    pub(super) tint: Option<Color32>,
    pub(super) enabled: bool,
}

impl Ctx<'_> {
    pub(super) fn tone(&self, col: Color32) -> Color32 {
        let tint = self.tint;
        // The section's colour for the teal, and a pale version of it for the light lines.
        let pale = |t: Color32| {
            Color32::from_rgb(
                ((t.r() as u16 + 2 * 236) / 3) as u8,
                ((t.g() as u16 + 2 * 238) / 3) as u8,
                ((t.b() as u16 + 2 * 241) / 3) as u8,
            )
        };
        // On the light look, the light lines are ink.
        let col = if crate::ui::theme::light() && col == BLACK { Color32::from_rgb(52, 48, 44) } else { col };
        let col = if crate::ui::theme::light() && col == TEAL { Color32::from_rgb(214, 88, 0) } else { col };
        // And the slate plates are light paper.
        let col = if crate::ui::theme::light() && col == SLATE { Color32::from_rgb(228, 222, 211) } else { col };
        let col = match tint {
            Some(t) if col == TEAL || col == Color32::from_rgb(214, 88, 0) => t,
            Some(t) if col == BLACK => pale(t),
            Some(t) if col == Color32::from_rgb(52, 48, 44) => t,
            // The slate of boxes and outlines, leaning towards it.
            Some(t) if col == PAPER || col == SLATE_EDGE => Color32::from_rgb(
                ((t.r() as u16 + col.r() as u16) / 2) as u8,
                ((t.g() as u16 + col.g() as u16) / 2) as u8,
                ((t.b() as u16 + col.b() as u16) / 2) as u8,
            ),
            _ => col,
        };
        if self.enabled {
            col
        } else {
            faded(col)
        }
    }

    pub(super) fn at(&self, x: f32, y: f32) -> egui::Pos2 {
        self.c + vec2(x, y) * self.s
    }

    pub(super) fn stroke(&self, col: Color32, w: f32) -> Stroke {
        Stroke::new(w * self.s.max(0.8), self.tone(col))
    }

    pub(super) fn line(&self, pts: &[(f32, f32)], col: Color32, w: f32) {
        self.p.add(Shape::line(pts.iter().map(|q| self.at(q.0, q.1)).collect(), self.stroke(col, w)));
    }

    pub(super) fn closed(&self, pts: &[(f32, f32)], col: Color32, w: f32) {
        self.p.add(Shape::closed_line(pts.iter().map(|q| self.at(q.0, q.1)).collect(), self.stroke(col, w)));
    }

    pub(super) fn fill(&self, pts: &[(f32, f32)], col: Color32) {
        self.p.add(Shape::convex_polygon(pts.iter().map(|q| self.at(q.0, q.1)).collect(), self.tone(col), Stroke::NONE));
    }

    pub(super) fn rect_at(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
        Rect::from_min_max(self.at(x0, y0), self.at(x1, y1))
    }

    pub(super) fn boxed(&self, x0: f32, y0: f32, x1: f32, y1: f32, col: Color32, w: f32) {
        self.p.rect_stroke(self.rect_at(x0, y0, x1, y1), 1.0, self.stroke(col, w), StrokeKind::Inside);
    }

    pub(super) fn filled(&self, x0: f32, y0: f32, x1: f32, y1: f32, col: Color32) {
        self.p.rect_filled(self.rect_at(x0, y0, x1, y1), 0.5, self.tone(col));
    }

    pub(super) fn dot(&self, x: f32, y: f32, col: Color32) {
        self.p.circle_filled(self.at(x, y), 1.6 * self.s, self.tone(col));
    }

    // The drawing tools' own look: a soft filled shape with a light outline, and small square
    // handles where it can be grabbed.
    pub(super) fn wash(&self, col: Color32) -> Color32 {
        let t = self.tone(col);
        Color32::from_rgba_unmultiplied(t.r(), t.g(), t.b(), 70)
    }

    pub(super) fn soft(&self, pts: &[(f32, f32)], col: Color32) {
        // A plain mesh fanned from the middle: shapes that aren't convex fill too, and without
        // the smoothed edges a flat sliver of a triangle would stretch far out of the icon.
        let mid = pts.iter().fold((0.0, 0.0), |a, q| (a.0 + q.0 / pts.len() as f32, a.1 + q.1 / pts.len() as f32));
        let colour = self.wash(col);
        let mut mesh = egui::epaint::Mesh::default();
        mesh.colored_vertex(self.at(mid.0, mid.1), colour);
        for q in pts {
            mesh.colored_vertex(self.at(q.0, q.1), colour);
        }
        let n = pts.len() as u32;
        for i in 0..n {
            mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
        }
        self.p.add(Shape::mesh(std::sync::Arc::new(mesh)));
    }

    pub(super) fn handle(&self, x: f32, y: f32) {
        let r = Rect::from_center_size(self.at(x, y), vec2(3.2 * self.s, 3.2 * self.s));
        self.p.rect_filled(r, 0.0, self.tone(BLACK));
        self.p.rect_stroke(r, 0.0, Stroke::new(0.8 * self.s.max(0.8), self.tone(INK)), StrokeKind::Inside);
    }

    // The toolpath icons' base: a slate plate, with the cut drawn on it in teal.
    pub(super) fn plate(&self) {
        self.p.rect_filled(self.rect_at(-10.5, -9.5, 10.5, 9.5), 3.0 * self.s, self.tone(SLATE));
        self.p.rect_stroke(self.rect_at(-10.5, -9.5, 10.5, 9.5), 3.0 * self.s, self.stroke(SLATE_EDGE, 1.0), StrokeKind::Inside);
    }

    pub(super) fn ring(&self, x: f32, y: f32, r: f32, col: Color32, w: f32) {
        self.p.circle_stroke(self.at(x, y), r * self.s, self.stroke(col, w));
    }

    pub(super) fn word(&self, t: &str, size: f32, col: Color32) {
        self.p.text(self.c, Align2::CENTER_CENTER, t, FontId::proportional(size * self.s), self.tone(col));
    }

    // A wooden tile: the shared base of the toolpath icons.
    pub(super) fn tile(&self) {
        self.fill(&[(-10.0, -4.0), (5.0, -8.0), (10.0, 4.0), (-5.0, 8.0)], WOOD);
        self.closed(&[(-10.0, -4.0), (5.0, -8.0), (10.0, 4.0), (-5.0, 8.0)], WOOD_DARK, 1.2);
    }
}

fn faded(c: Color32) -> Color32 {
    // Blended towards the panel grey, still tinted so it reads as a dimmed icon.
    let mix = |v: u8, panel: f32| (v as f32 * 0.3 + panel * 0.7) as u8;
    Color32::from_rgb(mix(c.r(), 54.0), mix(c.g(), 58.0), mix(c.b(), 66.0))
}
