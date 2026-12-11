//! The form of a 3D shape: its section, its heights and how it joins the others.

use crate::i18n::tr;
use crate::model3d::relief::{Combine, Component, Profile};
use crate::model3d::shaping::{Curve, Fade, Tilt};
use crate::ui::app::{App, LeftForm, ShapeForm};
use crate::ui::icons::{self, Icon};
use crate::ui::panels::note;
use crate::ui::{bold_sized, card, explain, icon_caps, labelled, pictured_pills, theme, worded_button, Pic};
use egui::{pos2, vec2, Align2, FontId, Pos2, Rect, Sense, Shape, Stroke, Ui};

impl App {
    pub(crate) fn shape_form(&mut self, ui: &mut Ui, mut f: ShapeForm) {
        // A shape already made is changed as its form is, and as its handles are dragged.
        let editing = f.editing.filter(|i| *i < self.work.doc.components.len());
        if let Some(i) = editing {
            f = ShapeForm::of(&self.work.doc.components[i], i);
        }
        let before = editing.map(|i| self.work.doc.components[i].clone());
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
            icons::paint(ui.painter(), r, Icon::Dome, true);
            bold_sized(ui, if editing.is_some() { tr("Changing a 3D shape") } else { tr("3D shape") }, 15.0, theme::TEXT());
        });
        let unit = self.work.doc.job.unit();
        section_preview(ui, &f, unit);
        card(ui, |ui| self.shape_across(ui, &mut f, unit));
        card(ui, |ui| fade_and_tilt(ui, &mut f));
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
                ui.label(tf!("Selected shapes: {}", self.work.selection.shapes.len()));
            });
        }
        self.drawing.left = LeftForm::Shape(f.clone());
        let (Some(i), Some(before)) = (editing, before) else {
            if self.form_buttons(ui, tr("Apply")) {
                self.add_component(f);
            }
            return;
        };
        self.change_shape_live(ui, i, &before, &f);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            if crate::ui::wide(ui, tr("Close"), 74.0).clicked() {
                self.drawing.left = LeftForm::None;
            }
        });
    }

    /// The card of the form for the shape across: its section, its height and base, and where it
    /// stops rising.
    fn shape_across(&mut self, ui: &mut Ui, f: &mut ShapeForm, unit: &str) {
        ui.spacing_mut().item_spacing.y = 4.0;
        icon_caps(ui, Icon::Dome, tr("Shape across"));
        self.section_choices(ui, f);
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
    }

    /// What the form changes shows at once: one step of undo for each thing changed, not for each
    /// digit typed or each step of a drag.
    fn change_shape_live(&mut self, ui: &Ui, i: usize, before: &Component, f: &ShapeForm) {
        let busy = ui.ctx().input(|i| i.pointer.primary_down()) || ui.ctx().text_edit_focused();
        self.model3d.shape_handles.kept &= busy;
        let mut now = before.clone();
        f.give(&mut now);
        let same = (now.profile, now.height, now.base, now.combine, &now.shaping)
            == (before.profile, before.height, before.base, before.combine, &before.shaping);
        if same || ![now.height, now.base].iter().all(|v| v.is_finite()) {
            return;
        }
        if !self.model3d.shape_handles.kept {
            self.work.checkpoint();
            self.model3d.shape_handles.kept = busy;
        }
        self.work.doc.components[i] = now;
        self.work.model_dirty = true;
        self.model3d.carve.sim = None;
        self.work.dirty = true;
    }

    /// The section across the shape: pictures of the profiles and curves.
    fn section_choices(&mut self, ui: &mut Ui, f: &mut ShapeForm) {
        let drawn = self.drawn_curve();
        let choices = [
            (Pic::ProfileRound, tr("Round"), Profile::Round, None),
            (Pic::ProfileAngular, tr("Angular"), Profile::Angular, None),
            (Pic::ProfileFlat, tr("Flat"), Profile::Flat, None),
            (Pic::ProfileSmooth, crate::i18n::tr_in("profile of a 3D shape", "Smooth"), Profile::Round, Some(Curve::Smooth)),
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
}

/// The card of the form for what changes toward one side: fading and tilting.
fn fade_and_tilt(ui: &mut Ui, f: &mut ShapeForm) {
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
}

/// How it goes over the rest, in pictures.
pub(in crate::ui::model) fn combine_choices(ui: &mut Ui, combine: &mut Combine) {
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
