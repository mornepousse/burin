//! The handles of a 3D shape in the 3D view: pulled to change its height, its base and its angle.

use super::HEIGHT_OFF;
use crate::model3d::relief::Component;
use crate::ui::app::{App, LeftTab};
use crate::ui::model::view3d::Projection;
use crate::ui::theme;
use egui::{pos2, vec2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, Ui};

/// What a handle in the 3D view changes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Knob {
    Height,
    Base,
    /// How high its far side rises.
    Tilt,
    /// How much of its height is left at its far side.
    Fade,
    /// Which way it fades or tilts.
    Turn,
}

/// A handle being dragged: where it was taken, and the component as it was.
#[derive(Clone)]
pub(crate) struct Held {
    knob: Knob,
    from: Pos2,
    was: Component,
}

/// The handles of the chosen 3D shape.
#[derive(Default)]
pub(crate) struct ShapeHandles {
    pub held: Option<Held>,
    /// A change still going on in the form is already a step of undo.
    pub(super) kept: bool,
}

/// A handle as it's drawn: what it changes, where it stands on the job, and on the screen.
struct Spot {
    knob: Knob,
    place: [f64; 3],
    at: Pos2,
}

impl App {
    /// Where the chosen shape's handles are, in the 3D view.
    fn shape_knobs(&self, proj: &Projection) -> Vec<Spot> {
        let Some(c) = self.work.selection.component.and_then(|i| self.work.doc.components.get(i)) else { return Vec::new() };
        if self.layout.left_tab != LeftTab::Modeling
            || self.model3d.sculpt.is_some()
            || self.model3d.replace_below.is_some()
            || self.model3d.carve.sim.is_some()
            || c.whole
            || !self.work.doc.model().has(c)
        {
            return Vec::new();
        }
        let Some((lo, hi)) = crate::model3d::shaping::extent(c) else { return Vec::new() };
        let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
        let sunk = self.model_sunk();
        let mut spots = Vec::new();
        // The height's stands off its top, to be told from the base's on a low shape.
        let off = |knob| if knob == Knob::Height { vec2(0.0, -HEIGHT_OFF) } else { egui::Vec2::ZERO };
        let mut put = |knob, place: [f64; 3]| spots.push(Spot { knob, place, at: point(place, proj) + off(knob) });
        put(Knob::Base, [mid[0], mid[1], c.base - sunk]);
        put(Knob::Height, [mid[0], mid[1], c.base + c.height - sunk]);
        let Some(s) = c.shaping.as_deref() else { return spots };
        if let Some(dir) = s.tilt.map(|t| t.dir).or(s.fade.map(|f| f.dir)) {
            let d = [dir.to_radians().cos(), dir.to_radians().sin()];
            let reach = ((hi[0] - lo[0]) * d[0].abs() + (hi[1] - lo[1]) * d[1].abs()) / 2.0;
            let edge = [mid[0] + d[0] * reach, mid[1] + d[1] * reach];
            put(Knob::Turn, [edge[0] + d[0] * reach * 0.25, edge[1] + d[1] * reach * 0.25, -sunk]);
            if let Some(t) = s.tilt {
                put(Knob::Tilt, [edge[0], edge[1], c.base + 2.0 * reach * t.angle.to_radians().tan() - sunk]);
            }
            if let Some(fade) = s.fade {
                put(Knob::Fade, [edge[0], edge[1], (c.base + c.height) * fade.left - sunk]);
            }
        }
        spots
    }

    /// Drags the chosen shape's handles: whether the pointer is taken up by that.
    pub(in crate::ui::model) fn drag_shape_handles(&mut self, ui: &Ui, response: &egui::Response, proj: &Projection) -> bool {
        if !self.layout.view3d {
            return false;
        }
        let spots = self.shape_knobs(proj);
        // Seen from above a height is a point: its handle can't be told which way to go.
        let grabs = |p: Pos2| {
            let near = |s: &&Spot| (s.at - p).length() < 9.0 && (s.knob == Knob::Turn || rise(proj, s.place).length() > 1e-3);
            spots.iter().filter(near).min_by(|a, b| (a.at - p).length().total_cmp(&(b.at - p).length()))
        };
        if response.hover_pos().and_then(grabs).is_some() {
            response.ctx.set_cursor_icon(egui::CursorIcon::Grab);
        }
        if response.drag_started_by(egui::PointerButton::Primary) {
            let origin = ui.input(|i| i.pointer.press_origin());
            if let (Some(i), Some((p, spot))) = (self.work.selection.component, origin.and_then(|p| Some((p, grabs(p)?)))) {
                let held = Held { knob: spot.knob, from: p, was: self.work.doc.components[i].clone() };
                self.work.checkpoint();
                self.model3d.shape_handles.held = Some(held);
            }
        }
        let (Some(held), Some(i)) = (self.model3d.shape_handles.held.clone(), self.work.selection.component) else { return false };
        if let Some(p) = response.interact_pointer_pos().filter(|_| i < self.work.doc.components.len()) {
            let mut c = held.was.clone();
            self.pull_knob(&mut c, &held, p, proj);
            self.work.doc.components[i] = c;
            self.work.model_dirty = true;
            self.work.dirty = true;
        }
        if !response.dragged() {
            self.model3d.shape_handles.held = None;
            self.work.model_dirty = true;
        }
        true
    }

    /// What dragging a handle to `p` makes of the component.
    fn pull_knob(&self, c: &mut Component, held: &Held, p: Pos2, proj: &Projection) {
        let Some((lo, hi)) = crate::model3d::shaping::extent(c) else { return };
        let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
        // How far up the drag goes, in the job's unit.
        let up = rise(proj, [mid[0], mid[1], 0.0]);
        let lifted = ((p - held.from).dot(up) / up.length_sq().max(1e-6)) as f64;
        // To a thousandth of the job: no endless decimals.
        let neat = |v: f64| {
            let step = 10f64.powf((self.work.doc.job.thickness.max(0.01) / 500.0).log10().floor());
            (v / step).round() * step
        };
        let mut s = c.shaping.as_deref().cloned().unwrap_or_default();
        let across = |dir: f64| ((hi[0] - lo[0]) * dir.to_radians().cos().abs() + (hi[1] - lo[1]) * dir.to_radians().sin().abs()).max(1e-9);
        match held.knob {
            Knob::Height => c.height = neat(c.height + lifted).max(0.0),
            Knob::Base => c.base = neat(c.base + lifted),
            Knob::Tilt => {
                if let Some(t) = &mut s.tilt {
                    let wide = across(t.dir);
                    let risen = t.angle.to_radians().tan() * wide + lifted;
                    t.angle = ((risen / wide).atan().to_degrees().clamp(-80.0, 80.0) * 10.0).round() / 10.0;
                }
            }
            Knob::Fade => {
                if let Some(f) = &mut s.fade {
                    let whole = (c.base + c.height).abs().max(1e-9);
                    f.left = ((f.left + lifted / whole).clamp(0.0, 5.0) * 100.0).round() / 100.0;
                }
            }
            Knob::Turn => {
                let at = proj.unproject(p);
                let dir = (at[1] - mid[1]).atan2(at[0] - mid[0]).to_degrees().round();
                if let Some(t) = &mut s.tilt {
                    t.dir = dir;
                }
                if let Some(f) = &mut s.fade {
                    f.dir = dir;
                }
            }
        }
        c.shaping = s.boxed();
    }

    pub(in crate::ui::model) fn paint_shape_handles(&self, painter: &Painter, proj: &Projection) {
        let spots = self.shape_knobs(proj);
        let find = |k: Knob| spots.iter().find(|s| s.knob == k).map(|s| s.at);
        let line = Stroke::new(1.5, theme::ACCENT);
        if let (Some(a), Some(b)) = (find(Knob::Base), find(Knob::Height)) {
            painter.line_segment([a, b], line);
        }
        if let (Some(a), Some(b)) = (find(Knob::Base), find(Knob::Turn)) {
            painter.extend(Shape::dashed_line(&[a, b], Stroke::new(1.0, theme::ACCENT), 5.0, 4.0));
        }
        let held = self.model3d.shape_handles.held.as_ref().map(|h| h.knob);
        for s in &spots {
            let fill = if held == Some(s.knob) { theme::ACCENT } else { Color32::WHITE };
            match s.knob {
                Knob::Base => {
                    let r = Rect::from_center_size(s.at, vec2(9.0, 9.0));
                    painter.rect(r, 1.0, fill, line, egui::StrokeKind::Middle);
                }
                Knob::Height | Knob::Turn => {
                    painter.circle(s.at, 5.5, fill, line);
                }
                Knob::Tilt | Knob::Fade => {
                    let d = 6.0;
                    let diamond = [(0.0, -d), (d, 0.0), (0.0, d), (-d, 0.0)].map(|(x, y)| s.at + vec2(x, y));
                    painter.add(Shape::convex_polygon(diamond.to_vec(), fill, line));
                }
            }
            if held == Some(s.knob) {
                if let Some(text) = self.knob_text(s.knob) {
                    let at = s.at + vec2(14.0, -8.0);
                    let words = painter.layout_no_wrap(text, FontId::proportional(13.0), theme::TEXT());
                    let r = Rect::from_min_size(pos2(at.x, at.y - words.size().y / 2.0), words.size());
                    painter.rect_filled(r.expand(4.0), 4.0, theme::CARD());
                    painter.galley(r.min, words, theme::TEXT());
                }
            }
        }
    }

    /// What a handle's value is now, in words.
    fn knob_text(&self, knob: Knob) -> Option<String> {
        let c = self.work.doc.components.get(self.work.selection.component?)?;
        let unit = self.work.doc.job.unit();
        let s = c.shaping.as_deref();
        let number = crate::cam::toolpath::trim;
        Some(match knob {
            Knob::Height => tf!("Height: {}", format!("{} {unit}", number(c.height))),
            Knob::Base => tf!("Base: {}", format!("{} {unit}", number(c.base))),
            Knob::Tilt => format!("{}°", number(s?.tilt?.angle)),
            Knob::Fade => format!("{} %", number(s?.fade?.left * 100.0)),
            Knob::Turn => format!("{}°", number(s?.tilt.map(|t| t.dir).or(s?.fade.map(|f| f.dir))?)),
        })
    }
}

/// Which way on the screen, and how far, a unit of height goes at a place.
pub(in crate::ui::model) fn rise(proj: &Projection, at: [f64; 3]) -> egui::Vec2 {
    // Measured on a short height, for the perspective.
    let k = 0.05;
    (point([at[0], at[1], at[2] + k], proj) - point(at, proj)) / k as f32
}

pub(super) fn point(p: [f64; 3], proj: &Projection) -> Pos2 {
    proj.project(p[0] as f32, p[1] as f32, p[2] as f32)
}
