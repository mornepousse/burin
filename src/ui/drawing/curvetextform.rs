//! Text on a curve: its form, the handle that slides it along, and its following the curve.

use crate::fonts::curve_text::{CurveText, Place};
use crate::geom::{self, Path};
use crate::i18n::tr;
use crate::project::{Datum, Prim, Vector};
use crate::ui::app::{App, LeftForm, Tool2, Xform, XformForm};
use crate::ui::card;
use crate::ui::drawing::missingfonts::keeps_a_missing_font;
use crate::ui::drawing::types::Drag;
use crate::ui::icons::Icon;
use crate::ui::panels::note;
use crate::ui::theme;
use crate::ui::{explain, icon_caps, labelled, pictured_pills, Pic};
use egui::{Color32, Painter, Pos2, Stroke, TextEdit, Ui};

impl App {
    /// The text on a curve with this id.
    fn curve_text(&self, id: u64) -> Option<&CurveText> {
        self.work.doc.vectors.iter().find(|v| v.id == id)?.on_curve.as_deref()
    }

    /// The only shape chosen, when it's a text on a curve.
    pub(super) fn chosen_curve_text(&self) -> Option<u64> {
        let [only] = self.work.selection.shapes.as_slice() else { return None };
        self.curve_text(*only).map(|_| *only)
    }

    /// Sets a selected text along the last selected shape, letter by letter.
    pub(super) fn set_text_on_curve(&mut self, f: &XformForm) {
        // A text already on a curve is changed as its settings are.
        if self.chosen_curve_text().is_some() {
            return;
        }
        let chosen: Vec<_> =
            self.work.selection.shapes.iter().filter_map(|id| self.work.doc.vectors.iter().find(|v| v.id == *id)).collect();
        let text = chosen.iter().find_map(|v| match (v.drawn_as(), &v.on_curve) {
            (Some((Prim::Text { at, text, height, style }, _)), _) => Some((v.id, at, text, height, style)),
            (_, Some(t)) => Some((v.id, t.home, t.text.clone(), t.height, t.style.clone())),
            _ => None,
        });
        let is_curve = |v: &&&Vector| !v.prim.is_text() && v.on_curve.is_none();
        let curve = chosen.iter().rev().find(is_curve).and_then(|v| Some((v.id, v.paths.first().cloned()?)));
        let (Some((id, home, text, height, style)), Some((curve, route))) = (text, curve) else {
            self.work.notices.status = tr("Select a line of text and the curve to wrap it onto.").into();
            return;
        };
        let place = place_of(f);
        let mut on = CurveText {
            text,
            height,
            style,
            home,
            curve,
            route,
            spacing: f.spacing,
            above: f.distance,
            turns: f.align,
            back: false,
            place,
        };
        on.set_upright();
        self.work.checkpoint();
        self.put_on_curve(id, on);
        // It can be changed from here on, live.
        self.work.selection.shapes = vec![id];
    }

    /// Draws text `id` again as `on` says.
    fn put_on_curve(&mut self, id: u64, on: CurveText) {
        let paths = on.paths();
        if let Some(v) = self.work.doc.vectors.iter_mut().find(|v| v.id == id) {
            // While its words are being typed again, nothing typed yet leaves it as it was.
            if !paths.is_empty() {
                v.paths = paths;
            }
            v.prim = Prim::Free;
            v.on_curve = Some(Box::new(on));
            self.work.dirty = true;
        }
    }

    /// Takes text `id` off its curve: a plain text again, where it was before.
    fn take_off_curve(&mut self, id: u64) {
        let Some(on) = self.curve_text(id).cloned() else { return };
        self.work.checkpoint();
        let prim = Prim::Text { at: on.home, height: on.height, text: on.text, style: on.style };
        if let Some(v) = self.work.doc.vectors.iter_mut().find(|v| v.id == id) {
            v.paths = prim.paths();
            v.prim = prim;
            v.on_curve = None;
        }
        self.work.dirty = true;
        self.work.notices.status = tr("The text is off its curve, where it was before.").into();
    }

    /// Opens the form of a text on a curve, with its settings.
    pub(super) fn open_curve_text(&mut self, id: u64) {
        self.work.selection.shapes = vec![id];
        if self.ask_for_its_font(id) {
            return;
        }
        self.drawing.start_xform(&self.work, &mut self.layout, Xform::TextOnCurve);
    }

    /// The form shows the settings of the text on a curve that's chosen.
    fn show_curve_text(on: &CurveText, f: &mut XformForm) {
        (f.spacing, f.distance, f.align) = (on.spacing, on.above, on.turns);
        (f.anchor, f.curve_share) = match on.place {
            Place::Start => (Datum::BottomLeft, None),
            Place::Middle => (Datum::Centre, None),
            Place::End => (Datum::BottomRight, None),
            Place::At(share) => (f.anchor, Some(share)),
        };
    }

    /// The settings of Xform::TextOnCurve.
    pub(super) fn xform_text_on_curve(
        &mut self,
        ui: &mut Ui,
        f: &mut XformForm,
        unit: &'static str,
        apply_label: &mut Option<&'static str>,
    ) {
        let editing = self.chosen_curve_text().and_then(|id| Some((id, self.curve_text(id)?.clone())));
        if let Some((_, on)) = &editing {
            Self::show_curve_text(on, f);
        }
        let mut on = editing.clone().map(|(_, on)| on);
        let (over, off) = curve_text_card(ui, f, &mut on, unit);
        let (Some((id, before)), Some(mut on)) = (editing, on) else { return };
        // What's changed shows at once; there's nothing to apply.
        *apply_label = None;
        if off {
            self.take_off_curve(id);
            return;
        }
        (on.spacing, on.above, on.turns, on.place) = (f.spacing, f.distance, f.align, place_of(f));
        if over {
            on.turn_back();
        }
        // One step of undo for each thing changed, not for each letter typed or each step of a slider.
        let busy = ui.ctx().input(|i| i.pointer.primary_down()) || ui.ctx().text_edit_focused();
        self.shape_forms.curve_text_kept = self.shape_forms.curve_text_kept.filter(|kept| busy && *kept == id);
        if on == before || !(on.height.is_finite() && on.height > 0.0) {
            return;
        }
        if self.shape_forms.curve_text_kept.is_none() {
            self.work.checkpoint();
            self.shape_forms.curve_text_kept = busy.then_some(id);
        }
        self.put_on_curve(id, on);
    }

    /// The handle of the chosen text on a curve: the point of the curve under its middle.
    pub(crate) fn curve_text_handle(&self) -> Option<(u64, Pos2)> {
        let ready = match &self.drawing.left {
            LeftForm::None => self.work.selection.handles_on.as_deref() != Some(self.work.selection.shapes.as_slice()),
            LeftForm::Xform(f) => f.kind == Xform::TextOnCurve,
            _ => false,
        };
        if self.drawing.tool != Tool2::Select || !ready {
            return None;
        }
        let id = self.chosen_curve_text()?;
        Some((id, self.drawing.view2d.to_screen(self.curve_text(id)?.anchor())))
    }

    /// Slides a text along its curve by its handle: whether the pointer was taken up by that.
    pub(super) fn drag_curve_text(&mut self, response: &egui::Response, pointer: Option<Pos2>, press: Option<Pos2>) -> bool {
        let handle = self.curve_text_handle();
        let near = |at: Pos2| handle.filter(|(_, h)| (*h - at).length() < 8.0);
        if response.hover_pos().and_then(near).is_some() {
            response.ctx.set_cursor_icon(egui::CursorIcon::Grab);
        }
        if let Some((id, _)) = press.and_then(near) {
            self.work.checkpoint();
            self.drawing.view2d.drag = Drag::CurveText(id);
        }
        let Drag::CurveText(id) = self.drawing.view2d.drag else { return false };
        if let (Some(p), Some(mut on)) = (pointer, self.curve_text(id).cloned()) {
            let share = on.share_at(self.drawing.view2d.to_world(p));
            on.place = Place::At(share);
            self.put_on_curve(id, on);
            if let LeftForm::Xform(f) = &mut self.drawing.left {
                f.curve_share = Some(share);
            }
        }
        if response.drag_stopped() {
            self.drawing.view2d.drag = Drag::None;
        }
        true
    }

    pub(super) fn paint_curve_text_handle(&self, painter: &Painter) {
        if let Some((_, at)) = self.curve_text_handle() {
            painter.circle(at, 5.0, Color32::WHITE, Stroke::new(1.5, theme::ACCENT));
        }
    }

    /// Texts follow the curve they're on as it's moved or reshaped. One whose letters were changed
    /// some other way is let go of, as it is.
    pub(crate) fn follow_curves(&mut self) {
        if !matches!(self.drawing.view2d.drag, Drag::None) {
            return;
        }
        let late: Vec<(u64, CurveText)> = self
            .work
            .doc
            .vectors
            .iter()
            .filter_map(|v| {
                let on = v.on_curve.as_deref().filter(|on| crate::fonts::has_font(&on.style.font) || !keeps_a_missing_font(v))?;
                let now = self.work.doc.vectors.iter().find(|c| c.id == on.curve)?.paths.first()?;
                let same = now.closed == on.route.closed && now.pts == on.route.pts;
                (!same && now.pts.len() > 1 && geom::sane(&now.pts)).then(|| (v.id, CurveText { route: now.clone(), ..on.clone() }))
            })
            .collect();
        for (id, on) in late {
            let Some(v) = self.work.doc.vectors.iter_mut().find(|v| v.id == id) else { continue };
            let as_set = v.on_curve.as_deref().is_some_and(|old| alike(&old.paths(), &v.paths));
            // Moved along with its curve, it's already where it would be set.
            if as_set || alike(&on.paths(), &v.paths) {
                self.put_on_curve(id, on);
            } else {
                v.on_curve = None;
            }
        }
    }
}

/// The card of the text on a curve form: the text and its height, its spacing, where it sits along and
/// off the curve, and how its letters stand. Says whether to put it on the other side, and whether to take it off.
fn curve_text_card(ui: &mut Ui, f: &mut XformForm, on: &mut Option<CurveText>, unit: &str) -> (bool, bool) {
    let (mut over, mut off) = (false, false);
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        match &mut *on {
            Some(on) => {
                explain(ui, Pic::TextFollows, tr("Drag its round handle to slide the text along the curve."));
                icon_caps(ui, Icon::Text, tr("Text"));
                ui.add(TextEdit::singleline(&mut on.text).desired_width(ui.available_width() - 12.0));
                labelled(ui, tr("Height"), 0.0, &mut on.height, 50.0, unit);
            }
            None => explain(ui, Pic::TextFollows, tr("Select a SINGLE LINE of text and the curve to wrap it onto.")),
        }
        icon_caps(ui, Icon::Text, tr("Text Spacing"));
        ui.add(egui::Slider::new(&mut f.spacing, 0.5..=3.0).show_value(true));
        icon_caps(ui, Icon::Move, tr("Text Position"));
        labelled(ui, tr("Offset Distance"), 0.0, &mut f.distance, 50.0, unit);
        note(ui, tr("A positive offset sits above the curve, a negative one below."));
        let spots = [Datum::BottomLeft, Datum::Centre, Datum::BottomRight];
        let at = if f.curve_share.is_some() { usize::MAX } else { spots.iter().position(|d| *d == f.anchor).unwrap_or(0) };
        if let Some(k) = pictured_pills(
            ui,
            &[(Some(Pic::AlignLeft), tr("Left")), (Some(Pic::AlignCentreX), tr("Middle")), (Some(Pic::AlignRight), tr("Right"))],
            at,
        ) {
            (f.anchor, f.curve_share) = (spots[k], None);
        }
        icon_caps(ui, Icon::Rotate, tr("Letters"));
        if let Some(k) = pictured_pills(
            ui,
            &[(Some(Pic::TextFollows), tr("Align to Curve")), (Some(Pic::TextUpright), tr("Keep Vertical"))],
            if f.align { 0 } else { 1 },
        ) {
            f.align = k == 0;
        }
        if on.is_some() {
            ui.add_space(4.0);
            over = crate::ui::worded_button(ui, true, Icon::Mirror, tr("Put it on the curve's other side")).clicked();
            off = crate::ui::worded_button(ui, true, Icon::Text, tr("Take the text off the curve")).clicked();
        }
    });
    (over, off)
}

/// Where along the curve the form asks for.
fn place_of(f: &XformForm) -> Place {
    match (f.curve_share, f.anchor) {
        (Some(share), _) => Place::At(share),
        (None, Datum::BottomLeft | Datum::TopLeft | Datum::Left) => Place::Start,
        (None, Datum::BottomRight | Datum::TopRight | Datum::Right) => Place::End,
        (None, Datum::Centre | Datum::Top | Datum::Bottom) => Place::Middle,
    }
}

/// The same lines, point for point.
fn alike(a: &[Path], b: &[Path]) -> bool {
    let near = |(p, q): (&geom::P, &geom::P)| (p[0] - q[0]).hypot(p[1] - q[1]) < geom::NEAR;
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.pts.len() == b.pts.len() && a.pts.iter().zip(&b.pts).all(near))
}
