//! The form of a 3D shape, and the handles that change it in the 3D view.

use crate::i18n::tr;
use crate::model3d::relief::{Combine, Component, Profile};
use crate::model3d::shaping::{Curve, Fade, Tilt};
use crate::ui::app::{App, LeftForm, LeftTab, ShapeForm};
use crate::ui::icons::{self, Icon};
use crate::ui::model::view3d::Projection;
use crate::ui::panels::note;
use crate::ui::theme;
use crate::ui::{bold_sized, card, explain, icon_caps, labelled, pictured_pills, worded_button, Pic};
use egui::{pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui};

/// How far above the top of a shape its height's handle is, in points.
pub(crate) const HEIGHT_OFF: f32 = 18.0;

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
    kept: bool,
}

/// A handle as it's drawn: what it changes, where it stands on the job, and on the screen.
struct Spot {
    knob: Knob,
    place: [f64; 3],
    at: Pos2,
}

impl ShapeForm {
    /// The form of a component.
    pub(crate) fn of(c: &Component, i: usize) -> ShapeForm {
        ShapeForm {
            profile: c.profile,
            height: c.height,
            base: c.base,
            combine: c.combine,
            shaping: c.shaping.as_deref().cloned().unwrap_or_default(),
            editing: Some(i),
        }
    }

    /// Gives a component what the form says.
    pub(crate) fn give(&self, c: &mut Component) {
        (c.profile, c.height, c.base, c.combine) = (self.profile, self.height, self.base, self.combine);
        c.shaping = self.shaping.clone().boxed();
    }
}

impl App {
    /// Makes a shape with this section across, straight from the shapes selected, and opens its form.
    pub(crate) fn make_shape(&mut self, profile: Profile, curve: Option<Curve>) {
        let before = self.doc.components.len();
        self.open_shape_form(None);
        let LeftForm::Shape(mut f) = self.left.clone() else { return };
        f.profile = profile;
        f.shaping.curve = curve;
        self.left = LeftForm::None;
        self.add_component(f);
        if self.doc.components.len() > before {
            self.open_shape_form(Some(before));
        }
    }

    /// The curve a selected open line draws.
    fn drawn_curve(&self) -> Option<Curve> {
        self.chosen_vectors().flat_map(|v| &v.paths).find_map(Curve::drawn)
    }

    /// The buttons that make a 3D shape at once, each with its own section across.
    pub(crate) fn shape_tools(&mut self, ui: &mut Ui) {
        let tools = [
            (Pic::ProfileRound, tr("Round shape"), Profile::Round, None),
            (Pic::ProfileAngular, tr("Angular shape"), Profile::Angular, None),
            (Pic::ProfileSmooth, tr("Smooth shape"), Profile::Round, Some(Curve::Smooth)),
            (Pic::ProfileConcave, tr("Hollow shape"), Profile::Round, Some(Curve::Concave)),
        ];
        ui.horizontal_wrapped(|ui| {
            for (pic, label, profile, curve) in tools {
                if crate::ui::pic_button(ui, pic, label).clicked() {
                    self.make_shape(profile, curve);
                }
            }
            if crate::ui::pic_button(ui, Pic::ProfileOwn, tr("Own shape"))
                .on_hover_text(tr("Select the closed shape, and an open line for its section: from its edge on the left to its middle."))
                .clicked()
            {
                match self.drawn_curve() {
                    Some(curve) => self.make_shape(Profile::Round, Some(curve)),
                    None => self.status = tr("Select the closed shape, and an open line for its section.").into(),
                }
            }
        });
    }

    pub(crate) fn shape_form(&mut self, ui: &mut Ui, mut f: ShapeForm) {
        // A shape already made is changed as its form is, and as its handles are dragged.
        let editing = f.editing.filter(|i| *i < self.doc.components.len());
        if let Some(i) = editing {
            f = ShapeForm::of(&self.doc.components[i], i);
        }
        let before = editing.map(|i| self.doc.components[i].clone());
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
            icons::paint(ui.painter(), r, Icon::Dome, true);
            bold_sized(ui, if editing.is_some() { tr("Changing a 3D shape") } else { tr("3D shape") }, 15.0, theme::TEXT());
        });
        let unit = self.doc.job.unit();
        section_preview(ui, &f, unit);
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::Dome, tr("Shape across"));
            self.section_choices(ui, &mut f);
            labelled(ui, tr("Height"), 0.0, &mut f.height, 54.0, unit);
            labelled(ui, tr("On a base of"), 0.0, &mut f.base, 54.0, unit);
            let mut limited = f.shaping.limit.is_some();
            if ui.checkbox(&mut limited, tr("No higher than")).changed() {
                f.shaping.limit = limited.then_some(f.height * 0.5);
            }
            if let Some(limit) = &mut f.shaping.limit {
                labelled(ui, tr("Cut off level at"), 18.0, limit, 54.0, unit);
            }
            ui.checkbox(&mut f.shaping.to_inner, tr("Rise to the outlines inside it"))
                .on_hover_text(tr("An outline inside the shape is its top, rather than a hole in it."));
        });
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::Rotate, tr("To one side"));
            let mut fades = f.shaping.fade.is_some();
            if ui.checkbox(&mut fades, tr("Fade")).changed() {
                f.shaping.fade = fades.then_some(Fade { dir: 0.0, left: 0.0 });
            }
            if let Some(fade) = &mut f.shaping.fade {
                let mut percent = fade.left * 100.0;
                if labelled(ui, tr("Height left at the far side"), 0.0, &mut percent, 48.0, "%") {
                    fade.left = (percent / 100.0).clamp(0.0, 5.0);
                }
                labelled(ui, tr("Toward"), 0.0, &mut fade.dir, 48.0, "°");
            }
            let mut tilts = f.shaping.tilt.is_some();
            if ui.checkbox(&mut tilts, tr("Tilt")).changed() {
                f.shaping.tilt = tilts.then_some(Tilt { dir: 0.0, angle: 5.0 });
            }
            if let Some(tilt) = &mut f.shaping.tilt {
                labelled(ui, tr("Rising by"), 0.0, &mut tilt.angle, 48.0, "°");
                tilt.angle = tilt.angle.clamp(-80.0, 80.0);
                labelled(ui, tr("Toward"), 0.0, &mut tilt.dir, 48.0, "°");
            }
        });
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::Layer, tr("Combine with the model"));
            combine_choices(ui, &mut f.combine);
        });
        if editing.is_some() {
            note(ui, tr("In the 3D view, drag its handles: the round one for its height, the square one for its base."));
        } else {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                icons::paint(ui.painter(), r, Icon::Select, true);
                ui.label(tf!("Selected shapes: {}", self.selected.len()));
            });
        }
        self.left = LeftForm::Shape(f.clone());
        let (Some(i), Some(before)) = (editing, before) else {
            if self.form_buttons(ui, tr("Apply")) {
                self.add_component(f);
            }
            return;
        };
        self.change_shape_live(ui, i, &before, &f);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            if crate::ui::wide(ui, tr("Close"), 74.0).clicked() {
                self.left = LeftForm::None;
            }
        });
    }

    /// What the form changes shows at once: one step of undo for each thing changed, not for each
    /// digit typed or each step of a drag.
    fn change_shape_live(&mut self, ui: &Ui, i: usize, before: &Component, f: &ShapeForm) {
        let busy = ui.ctx().input(|i| i.pointer.primary_down()) || ui.ctx().text_edit_focused();
        self.shape_handles.kept &= busy;
        let mut now = before.clone();
        f.give(&mut now);
        let same = (now.profile, now.height, now.base, now.combine, &now.shaping)
            == (before.profile, before.height, before.base, before.combine, &before.shaping);
        if same || ![now.height, now.base].iter().all(|v| v.is_finite()) {
            return;
        }
        if !self.shape_handles.kept {
            self.checkpoint();
            self.shape_handles.kept = busy;
        }
        self.doc.components[i] = now;
        self.model_dirty = true;
        self.carve.sim = None;
        self.dirty = true;
    }

    /// The section across the shape: pictures of the profiles and curves.
    fn section_choices(&mut self, ui: &mut Ui, f: &mut ShapeForm) {
        let drawn = self.drawn_curve();
        let choices = [
            (Pic::ProfileRound, tr("Round"), Profile::Round, None),
            (Pic::ProfileAngular, tr("Angular"), Profile::Angular, None),
            (Pic::ProfileFlat, tr("Flat"), Profile::Flat, None),
            (Pic::ProfileSmooth, tr("Smooth"), Profile::Round, Some(Curve::Smooth)),
            (Pic::ProfileConcave, tr("Hollow"), Profile::Round, Some(Curve::Concave)),
        ];
        let mut pills: Vec<(Option<Pic>, &'static str)> = choices.iter().map(|(pic, label, ..)| (Some(*pic), *label)).collect();
        let own = matches!(f.shaping.curve, Some(Curve::Own(_)));
        if own || drawn.is_some() {
            pills.push((Some(Pic::ProfileOwn), tr("Own")));
        }
        let at = match &f.shaping.curve {
            Some(Curve::Own(_)) => 5,
            Some(curve) => choices.iter().position(|c| c.3.as_ref() == Some(curve)).unwrap_or(0),
            None => choices.iter().position(|c| c.3.is_none() && c.2 == f.profile).unwrap_or(0),
        };
        match pictured_pills(ui, &pills, at) {
            Some(5) => f.shaping.curve = drawn.clone().or(f.shaping.curve.take()),
            Some(k) => (f.profile, f.shaping.curve) = (choices[k].2, choices[k].3.clone()),
            None => {}
        }
        if let Some(curve) = drawn.filter(|_| own) {
            if worded_button(ui, true, Icon::Curve, tr("Take the selected line as its section")).clicked() {
                f.shaping.curve = Some(curve);
            }
        }
    }

    /// Where the chosen shape's handles are, in the 3D view.
    fn shape_knobs(&self, proj: &Projection) -> Vec<Spot> {
        let Some(c) = self.selected_comp.and_then(|i| self.doc.components.get(i)) else { return Vec::new() };
        if self.left_tab != LeftTab::Modeling
            || self.sculpt.is_some()
            || self.replace_below.is_some()
            || self.carve.sim.is_some()
            || c.whole
            || !self.doc.is_in_model(c)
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
    pub(super) fn drag_shape_handles(&mut self, ui: &Ui, response: &egui::Response, proj: &Projection) -> bool {
        if !self.view3d {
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
            if let (Some(i), Some((p, spot))) = (self.selected_comp, origin.and_then(|p| Some((p, grabs(p)?)))) {
                let held = Held { knob: spot.knob, from: p, was: self.doc.components[i].clone() };
                self.checkpoint();
                self.shape_handles.held = Some(held);
            }
        }
        let (Some(held), Some(i)) = (self.shape_handles.held.clone(), self.selected_comp) else { return false };
        if let Some(p) = response.interact_pointer_pos().filter(|_| i < self.doc.components.len()) {
            let mut c = held.was.clone();
            self.pull_knob(&mut c, &held, p, proj);
            self.doc.components[i] = c;
            self.model_dirty = true;
            self.dirty = true;
        }
        if !response.dragged() {
            self.shape_handles.held = None;
            self.model_dirty = true;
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
            let step = 10f64.powf((self.doc.job.thickness.max(0.01) / 500.0).log10().floor());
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

    pub(super) fn paint_shape_handles(&self, painter: &Painter, proj: &Projection) {
        let spots = self.shape_knobs(proj);
        let find = |k: Knob| spots.iter().find(|s| s.knob == k).map(|s| s.at);
        let line = Stroke::new(1.5, theme::ACCENT);
        if let (Some(a), Some(b)) = (find(Knob::Base), find(Knob::Height)) {
            painter.line_segment([a, b], line);
        }
        if let (Some(a), Some(b)) = (find(Knob::Base), find(Knob::Turn)) {
            painter.extend(Shape::dashed_line(&[a, b], Stroke::new(1.0, theme::ACCENT), 5.0, 4.0));
        }
        let held = self.shape_handles.held.as_ref().map(|h| h.knob);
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
        let c = self.doc.components.get(self.selected_comp?)?;
        let unit = self.doc.job.unit();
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
pub(super) fn rise(proj: &Projection, at: [f64; 3]) -> egui::Vec2 {
    // Measured on a short height, for the perspective.
    let k = 0.05;
    (point([at[0], at[1], at[2] + k], proj) - point(at, proj)) / k as f32
}

/// How it goes over the rest, in pictures.
pub(super) fn combine_choices(ui: &mut Ui, combine: &mut Combine) {
    let ways = [Combine::Add, Combine::Subtract, Combine::Merge, Combine::Low];
    let pics = [Pic::CombineAdd, Pic::CombineSubtract, Pic::CombineHighest, Pic::CombineLowest];
    let labels = [tr("Add"), tr("Subtract"), tr("Keep highest"), tr("Keep lowest")];
    let at = ways.iter().position(|c| c == combine).unwrap_or(0);
    let pills: Vec<(Option<Pic>, &'static str)> = pics.iter().zip(labels).map(|(p, l)| (Some(*p), l)).collect();
    if let Some(k) = pictured_pills(ui, &pills, at) {
        *combine = ways[k];
    }
    let said = match combine {
        Combine::Add => tr("Stacks on top of what's there."),
        Combine::Subtract => tr("Digs into what's there."),
        Combine::Merge => tr("Keeps whichever is higher at each point."),
        Combine::Low => tr("Keeps whichever is lower at each point."),
    };
    explain(ui, pics[at], said);
}

fn point(p: [f64; 3], proj: &Projection) -> Pos2 {
    proj.project(p[0] as f32, p[1] as f32, p[2] as f32)
}

/// A cut through the shape, with its heights.
fn section_preview(ui: &mut Ui, f: &ShapeForm, unit: &str) {
    let (height, base) = (f.height, f.base);
    let w = ui.available_width();
    let (area, _) = ui.allocate_exact_size(vec2(w, 78.0), Sense::hover());
    let p = ui.painter_at(area);
    p.rect_filled(area, 8.0, theme::CARD());
    let total = (height + base).max(crate::geom::SAME);
    let room = area.shrink2(vec2(40.0, 12.0));
    let ground = room.bottom();
    let k = room.height() as f64 / total;
    let base_top = ground - (base * k) as f32;
    let top = ground - (total * k) as f32;
    let (l, r) = (room.left(), room.right());
    p.line_segment([pos2(area.left() + 6.0, ground), pos2(area.right() - 6.0, ground)], Stroke::new(1.0, theme::MUTED()));
    if base > 0.0 {
        p.rect_filled(Rect::from_min_max(pos2(l, base_top), pos2(r, ground)), 1.0, theme::ACCENT_SOFT());
    }
    let most = f.shaping.limit.map_or(1.0, |m| (m / height.max(crate::geom::SAME)).clamp(0.0, 1.0) as f32);
    let up = |t: f32| match (&f.shaping.curve, f.profile) {
        (Some(curve), _) => curve.share(t),
        (None, Profile::Round) => (1.0 - (1.0 - t) * (1.0 - t)).max(0.0).sqrt(),
        (None, Profile::Angular) => t,
        (None, Profile::Flat) => 1.0,
    };
    let left = f.shaping.fade.map_or(1.0, |f| f.left as f32).min(1.0);
    let mut pts: Vec<Pos2> = (0..=60)
        .map(|i| {
            let u = i as f32 / 60.0;
            let share = up(1.0 - (2.0 * u - 1.0).abs()).min(most) * (1.0 + (left - 1.0) * u);
            pos2(l + (r - l) * u, base_top - (base_top - top) * share)
        })
        .collect();
    pts.insert(0, pos2(l, base_top));
    pts.push(pos2(r, base_top));
    p.add(Shape::line(pts, Stroke::new(1.8, theme::ACCENT)));
    let tag = |y: f32, text: String| {
        p.text(pos2(area.right() - 6.0, y), Align2::RIGHT_CENTER, text, FontId::proportional(10.5), theme::MUTED());
    };
    tag(top, format!("{} {unit}", crate::cam::toolpath::trim(height + base)));
    if base > 0.0 {
        tag(base_top + 6.0, format!("{} {unit}", crate::cam::toolpath::trim(base)));
    }
}
