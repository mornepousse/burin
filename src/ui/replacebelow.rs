//! Replace below: everything in a component lower than a plane goes, or is made level, or gives its
//! place to another component. The plane is typed, dragged in the 3D view, or set by double-clicking
//! the place of the model to cut at.

use crate::app::App;
use crate::i18n::tr;
use crate::icons::Icon;
use crate::relief::{Component, Grid, HeightMap};
use crate::theme;
use crate::ui::{explain, icon_caps, pictured_pills, Pic};
use crate::view3d::Projection;
use egui::{pos2, vec2, Color32, Pos2, Shape, Stroke, Ui};
use std::sync::Arc;

/// What comes in the place of what's under the plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Under {
    Nothing,
    /// Flat, at the plane's height.
    Level,
    /// Another component, by its place in the list.
    Component(usize),
}

/// The Replace below window while it's open.
pub struct ReplaceBelow {
    comp: usize,
    /// The component as it was, put back on Cancel, and its heights.
    was: Component,
    heights: Grid,
    /// What this last put in the component: anything else there, and the window has been overtaken.
    made: Option<Arc<Vec<u16>>>,
    pub plane: f64,
    pub with: Under,
    /// The handle held: where it was taken, and the plane then.
    pub held: Option<(Pos2, f64)>,
}

impl ReplaceBelow {
    pub fn is_held(&self) -> bool {
        self.held.is_some()
    }
}

/// The heights with everything under `plane` replaced. With another component, that one shows
/// wherever the first isn't higher than the plane; otherwise only where the first stood at all.
pub fn replaced(heights: &Grid, plane: f64, level: bool, other: Option<&Grid>) -> Grid {
    let low = plane as f32;
    let new = |k: usize, h: f32| match other {
        _ if h >= low && h > 0.0 => h,
        Some(o) => o.data.get(k).copied().unwrap_or(0.0),
        None if level && h > 0.0 => low,
        None => 0.0,
    };
    Grid { data: heights.data.iter().enumerate().map(|(k, h)| new(k, *h)).collect(), ..heights.clone() }
}

impl App {
    pub fn open_replace_below(&mut self) {
        let comp = match (self.selected_comp, self.doc.components.len()) {
            (Some(i), n) if i < n => i,
            (_, 1) => 0,
            _ => {
                self.message = Some(tr("Choose a component in the Modeling tab first.").into());
                return;
            }
        };
        let heights = self.component_grid(comp);
        let top = heights.max() as f64;
        if top <= 0.0 {
            self.message = Some(tr("The chosen component has nothing in it.").into());
            return;
        }
        self.selected_comp = Some(comp);
        self.view3d = true;
        self.replace_below = Some(ReplaceBelow {
            comp,
            was: self.doc.components[comp].clone(),
            heights,
            made: None,
            plane: top * 0.1,
            with: Under::Nothing,
            held: None,
        });
        self.replace_below_now();
        self.status = tr("Drag the plane in the 3D view, or double-click the height to cut at.").into();
    }

    /// Whether the component is still the one the window works on.
    fn replace_below_holds(&self) -> bool {
        let Some(r) = &self.replace_below else { return false };
        let Some(c) = self.doc.components.get(r.comp) else { return false };
        let same = |s: &Option<HeightMap>| match (&r.made, s) {
            (Some(m), Some(s)) => Arc::ptr_eq(m, &s.data),
            _ => false,
        };
        c.name == r.was.name && (same(&c.surface) || r.made.is_none())
    }

    /// Shows the component as the window has it now.
    pub fn replace_below_now(&mut self) {
        let Some(mut r) = self.replace_below.take() else { return };
        let other = match r.with {
            Under::Component(i) if i < self.doc.components.len() => Some(self.component_grid(i)),
            _ => None,
        };
        let grid = replaced(&r.heights, r.plane, r.with == Under::Level, other.as_ref());
        let mut c = r.was.clone();
        match crate::modeltools::surface_from(&grid) {
            Some((surface, top)) => {
                r.made = Some(surface.data.clone());
                c.paths = crate::modeltools::outline_of(&grid);
                (c.surface, c.height, c.base, c.shaping) = (Some(surface), top, 0.0, None);
                c.profile = crate::relief::Profile::Flat;
                c.file = None;
            }
            None => {
                r.made = None;
                c.height = 0.0;
                c.base = 0.0;
            }
        }
        self.doc.components[r.comp] = c;
        self.model_dirty = true;
        self.carve.sim = None;
        self.replace_below = Some(r);
    }

    /// Closes the window, keeping the change as one step of undo, or putting the component back.
    pub fn end_replace_below(&mut self, keep: bool) {
        let holds = self.replace_below_holds();
        let Some(r) = self.replace_below.take().filter(|_| holds) else { return };
        let new = std::mem::replace(&mut self.doc.components[r.comp], r.was);
        self.model_dirty = true;
        if !keep {
            return;
        }
        self.checkpoint();
        self.doc.components[r.comp] = new;
        // The other's shape is in this one now: shown as well, it would count twice.
        if let Under::Component(i) = r.with {
            if let Some(o) = self.doc.components.get_mut(i) {
                o.visible = false;
                self.status = tf!("{} is now part of it, and hidden on its own.", o.name);
            }
        }
        self.dirty = true;
    }
}

/// Where the plane's outline and handle are on the screen.
struct PlaneSpots {
    corners: [Pos2; 4],
    handle: Pos2,
    /// The middle of the plane on the job.
    mid: [f64; 3],
}

impl App {
    fn plane_spots(&self, proj: &Projection) -> Option<PlaneSpots> {
        let r = self.replace_below.as_ref()?;
        let (lo, hi) = crate::shaping::extent(&r.was)?;
        let z = r.plane - self.model_sunk();
        let corners =
            [[lo[0], lo[1]], [hi[0], lo[1]], [hi[0], hi[1]], [lo[0], hi[1]]].map(|p| proj.project(p[0] as f32, p[1] as f32, z as f32));
        let handle = corners.iter().copied().max_by(|a, b| a.x.total_cmp(&b.x))?;
        Some(PlaneSpots { corners, handle, mid: [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, z] })
    }

    /// How far under the material's top the model's base is.
    pub(crate) fn model_sunk(&self) -> f64 {
        let highest = self.model.as_ref().map_or(0.0, |g| g.max() as f64);
        self.doc.machine.model_top(self.doc.job.thickness, highest)
    }

    /// The plane dragged by its handle or set by a double-click: whether the pointer is taken up by that.
    pub(crate) fn drag_plane(&mut self, ui: &Ui, response: &egui::Response, proj: &Projection) -> bool {
        let Some(spots) = self.plane_spots(proj) else { return false };
        let near = |p: Pos2| (p - spots.handle).length() < 12.0;
        if response.hover_pos().is_some_and(near) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
        }
        if response.double_clicked() {
            let at = response.interact_pointer_pos().and_then(|p| proj.meets(p, self.model.as_ref()?, self.model_sunk()));
            if let (Some(p), Some(r)) = (at, self.replace_below.as_mut()) {
                r.plane = r.heights.sample(p[0], p[1]) as f64;
                self.replace_below_now();
            }
            return true;
        }
        let origin = ui.input(|i| i.pointer.press_origin());
        let Some(r) = self.replace_below.as_mut() else { return false };
        if response.drag_started_by(egui::PointerButton::Primary) {
            r.held = origin.filter(|p| near(*p)).map(|p| (p, r.plane));
        }
        let Some((from, was)) = r.held else { return false };
        if let Some(p) = response.interact_pointer_pos() {
            let up = crate::shapeform::rise(proj, spots.mid);
            let lifted = ((p - from).dot(up) / up.length_sq().max(1e-6)) as f64;
            let top = r.heights.max() as f64;
            let plane = if up.length() > 1e-3 { (was + lifted).clamp(0.0, top) } else { r.plane };
            if plane != r.plane {
                r.plane = plane;
                self.replace_below_now();
            }
        }
        if !response.dragged() {
            if let Some(r) = self.replace_below.as_mut() {
                r.held = None;
            }
        }
        true
    }

    pub(crate) fn paint_plane(&self, painter: &egui::Painter, proj: &Projection) {
        let Some(s) = self.plane_spots(proj) else { return };
        let line = Stroke::new(1.5, theme::ACCENT);
        painter.add(Shape::convex_polygon(s.corners.to_vec(), theme::ACCENT.gamma_multiply(0.12), line));
        painter.circle(s.handle, 6.5, Color32::WHITE, line);
        // Two points, up and down: which way it goes.
        for k in [-1.0, 1.0] {
            let tip = s.handle + vec2(0.0, 14.0 * k);
            let foot = tip - vec2(0.0, 5.0 * k);
            painter.add(Shape::convex_polygon(vec![tip, foot - vec2(4.0, 0.0), foot + vec2(4.0, 0.0)], theme::ACCENT, Stroke::NONE));
        }
    }

    pub(crate) fn replace_below_window(&mut self, ctx: &egui::Context) {
        if self.replace_below.is_some() && !self.replace_below_holds() {
            self.replace_below = None;
        }
        let Some(r) = &self.replace_below else { return };
        let (mut plane, mut with) = (r.plane, r.with);
        let top = r.heights.max() as f64;
        let others: Vec<(usize, String)> =
            self.doc.components.iter().enumerate().filter(|(i, _)| *i != r.comp).map(|(i, c)| (i, c.name.clone())).collect();
        let unit = self.doc.job.unit();
        let mut open = true;
        let (mut keep, mut cancel) = (false, false);
        egui::Window::new(tr("Replace Below"))
            .id(egui::Id::unique("replace below"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_pos(pos2(ctx.content_rect().right() - 320.0, 90.0))
            .show(ctx, |ui| {
                ui.set_max_width(280.0);
                icon_caps(ui, Icon::ZeroPlane, tr("Below this height"));
                ui.horizontal(|ui| {
                    ui.spacing_mut().slider_width = 130.0;
                    ui.add(egui::Slider::new(&mut plane, 0.0..=top).show_value(false));
                    crate::ui::number(ui, &mut plane, 60.0);
                    ui.label(unit);
                });
                ui.label(
                    egui::RichText::new(tr("Drag the plane in the 3D view, or double-click the height to cut at."))
                        .size(11.0)
                        .color(theme::MUTED()),
                );
                icon_caps(ui, Icon::Layer, tr("Put in its place"));
                let mut options =
                    vec![(Some(Pic::Icon(Icon::Trash)), tr("Nothing")), (Some(Pic::Icon(Icon::ZeroPlane)), tr("A flat level"))];
                if !others.is_empty() {
                    options.push((Some(Pic::Icon(Icon::Dome)), tr("Another component")));
                }
                let at = match with {
                    Under::Nothing => 0,
                    Under::Level => 1,
                    Under::Component(_) => 2,
                };
                match pictured_pills(ui, &options, at) {
                    Some(0) => with = Under::Nothing,
                    Some(1) => with = Under::Level,
                    Some(_) if at != 2 => with = Under::Component(others[0].0),
                    _ => {}
                }
                if let Under::Component(i) = &mut with {
                    let name = others.iter().find(|o| o.0 == *i).map_or("", |o| o.1.as_str());
                    egui::ComboBox::from_id_salt("under").width(200.0).selected_text(name).show_ui(ui, |ui| {
                        for (k, name) in &others {
                            ui.selectable_value(i, *k, name);
                        }
                    });
                }
                explain(
                    ui,
                    options[at.min(options.len() - 1)].0.unwrap_or(Pic::Icon(Icon::Dome)),
                    match with {
                        Under::Nothing => tr("What's lower than the plane goes: the background of a scan, for one."),
                        Under::Level => tr("What's lower than the plane is raised to it, as a flat ground."),
                        Under::Component(_) => tr("The other component shows wherever this one is lower than the plane."),
                    },
                );
                ui.horizontal(|ui| {
                    keep = ui.button(tr("OK")).clicked();
                    cancel = ui.button(tr("Cancel")).clicked();
                });
            });
        if keep || cancel || !open {
            self.end_replace_below(keep);
            return;
        }
        let Some(r) = self.replace_below.as_mut() else { return };
        let plane = if plane.is_finite() { plane.clamp(0.0, top) } else { r.plane };
        if plane != r.plane || with != r.with {
            (r.plane, r.with) = (plane, with);
            self.replace_below_now();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_under_the_plane_is_replaced() {
        let g = Grid { nx: 4, ny: 1, cell: 1.0, data: vec![0.0, 0.2, 0.5, 1.0] };
        assert_eq!(replaced(&g, 0.4, false, None).data, [0.0, 0.0, 0.5, 1.0]);
        assert_eq!(replaced(&g, 0.4, true, None).data, [0.0, 0.4, 0.5, 1.0]);
        let other = Grid { data: vec![0.3; 4], ..g.clone() };
        assert_eq!(replaced(&g, 0.4, false, Some(&other)).data, [0.3, 0.3, 0.5, 1.0]);
    }
}
