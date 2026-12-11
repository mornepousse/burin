//! The form of a 3D shape, and the handles that change it in the 3D view.

use crate::i18n::tr;
use crate::model3d::relief::{Component, Profile};
use crate::model3d::shaping::Curve;
use crate::ui::app::{App, LeftForm, ShapeForm, Work};
use crate::ui::Pic;
use egui::Ui;

mod form;
mod shape_handles;

pub(super) use form::combine_choices;
pub(super) use shape_handles::rise;
pub(crate) use shape_handles::ShapeHandles;

/// How far above the top of a shape its height's handle is, in points.
pub(crate) const HEIGHT_OFF: f32 = 18.0;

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
        let before = self.work.doc.components.len();
        self.drawing.in_hand.form.open_shape_form(&self.work, &mut self.layout, None);
        let LeftForm::Shape(mut f) = self.drawing.in_hand.form.clone() else { return };
        f.profile = profile;
        f.shaping.curve = curve;
        self.drawing.in_hand.form = LeftForm::None;
        self.model3d.add_component(&mut self.work, &mut self.layout, f);
        if self.work.doc.components.len() > before {
            self.drawing.in_hand.form.open_shape_form(&self.work, &mut self.layout, Some(before));
        }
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
                match drawn_curve(&self.work) {
                    Some(curve) => self.make_shape(Profile::Round, Some(curve)),
                    None => self.work.notices.status = tr("Select the closed shape, and an open line for its section.").into(),
                }
            }
        });
    }
}

/// The curve a selected open line draws.
fn drawn_curve(work: &Work) -> Option<Curve> {
    work.chosen_vectors().flat_map(|v| &v.paths).find_map(Curve::drawn)
}
