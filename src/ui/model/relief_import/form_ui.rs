//! What the form for bringing in a 3D shape shows: its preview, how the model is laid, and its choices.

use super::picture_heights::{inverted, relief_picture};
use super::relief_form::ReliefForm;
use super::MOST_PIECES;
use crate::i18n::tr;
use crate::model3d::mesh::Up;
use crate::ui::app::*;
use crate::ui::icons::Icon;
use crate::ui::{bold, card, labelled, labelled_from, pictured_pills, theme, title_card, worded_button, Pic};
use egui::{vec2, Color32, RichText, Ui};
use std::sync::Arc;

/// The longest side of the preview of what's being brought in, in screen points.
const PREVIEW_SIDE: f32 = 120.0;

type KeptPreview = Option<(usize, bool, egui::TextureHandle)>;

impl App {
    /// What's being brought in, seen from above.
    fn relief_preview(ui: &mut Ui, f: &ReliefForm) {
        let id = egui::Id::unique("relief preview");
        let key = Arc::as_ptr(&f.heights) as usize;
        let kept: KeptPreview = ui.data(|d| d.get_temp(id)).flatten().filter(|k: &(usize, bool, _)| k.0 == key && k.1 == f.invert);
        let texture = match kept {
            Some((_, _, t)) => t,
            None => {
                let heights = if f.invert { inverted(&f.heights) } else { f.heights.as_ref().clone() };
                let t = ui.ctx().load_texture("relief preview", relief_picture(f.w, f.h, &heights, 240), egui::TextureOptions::LINEAR);
                ui.data_mut(|d| d.insert_temp::<KeptPreview>(id, Some((key, f.invert, t.clone()))));
                t
            }
        };
        let [w, h] = texture.size();
        let k = PREVIEW_SIDE / w.max(h) as f32;
        ui.vertical_centered(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(w as f32 * k, h as f32 * k), egui::Sense::hover());
            let all = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            ui.painter().image(texture.id(), r, all, Color32::WHITE);
        });
    }

    /// Which side of the model is up, how it's turned, and which of its pieces are brought in.
    fn model_laying(&mut self, ui: &mut Ui, f: &mut ReliefForm) {
        let before = f.file.clone();
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            bold(ui, tr("Side facing up"));
            let sides = [
                (Some(Pic::Icon(Icon::SideTop)), tr("Top")),
                (Some(Pic::Icon(Icon::SideBottom)), tr("Bottom")),
                (Some(Pic::Icon(Icon::ViewY)), tr("Front")),
                (Some(Pic::Icon(Icon::ViewY)), tr("Back")),
                (Some(Pic::Icon(Icon::ViewX)), tr("Left")),
                (Some(Pic::Icon(Icon::ViewX)), tr("Right")),
            ];
            let at = Up::ALL.iter().position(|u| *u == f.file.up).unwrap_or(0);
            if let Some(k) = pictured_pills(ui, &sides, at) {
                f.file.up = Up::ALL[k];
            }
            ui.horizontal(|ui| {
                labelled(ui, tr("Turned by"), 44.0, &mut f.file.turn, 48.0, "°");
                if worded_button(ui, true, Icon::Rotate, "90°").clicked() {
                    f.file.turn = (f.file.turn + 90.0) % 360.0;
                }
            });
            if f.pieces.len() > 1 {
                ui.add_space(3.0);
                bold(ui, &tf!("Its {} separate pieces", f.pieces.len()));
                let now = match f.file.piece {
                    Some(k) => tf!("Piece {} only", k + 1),
                    None => tr("All of them").to_string(),
                };
                egui::ComboBox::from_id_salt("model piece").width(150.0).selected_text(now).show_ui(ui, |ui| {
                    ui.selectable_value(&mut f.file.piece, None, tr("All of them"));
                    for k in 0..f.pieces.len().min(MOST_PIECES) {
                        ui.selectable_value(&mut f.file.piece, Some(k), tf!("Piece {} only", k + 1));
                    }
                });
                if f.file.piece.is_none() {
                    ui.checkbox(&mut f.apart, tr("Each piece as a 3D shape of its own"));
                    if f.apart && f.pieces.len() > MOST_PIECES {
                        ui.label(RichText::new(tf!("Only the {} largest are brought in.", MOST_PIECES)).color(theme::MUTED()));
                    }
                } else {
                    f.apart = false;
                }
            }
        });
        if !f.file.turn.is_finite() {
            f.file.turn = before.turn;
        }
        if (f.file.up, f.file.turn, f.file.piece) != (before.up, before.turn, before.piece) {
            if let Err(why) = f.lay_again(&self.work.doc.job) {
                f.file = before;
                self.work.notices.message = Some(why);
            }
        }
    }

    pub(crate) fn relief_form_ui(&mut self, ui: &mut Ui, mut f: ReliefForm) {
        let title = if f.is_picture { tr("3D Relief from Picture") } else { tr("Import 3D Model") };
        title_card(ui, if f.is_picture { Icon::ReliefPicture } else { Icon::ImportModel }, title);
        let unit = self.work.doc.job.unit();
        let zero = self.work.doc.job.origin();
        Self::relief_preview(ui, &f);
        if f.model.is_some() {
            self.model_laying(ui, &mut f);
        }
        card(ui, |ui| relief_place_and_size(ui, &mut f, zero, unit));
        card(ui, |ui| relief_height(ui, &mut f, unit));
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            crate::ui::model::shapeform::combine_choices(ui, &mut f.combine);
        });
        if !f.is_picture {
            card(ui, |ui| {
                ui.label(
                    RichText::new(tr("The model is read from straight above: what is hidden underneath is filled in."))
                        .color(theme::MUTED()),
                );
            });
        }
        if self.form_buttons(ui, tr("Apply")) {
            self.apply_relief(&f);
        } else if matches!(self.drawing.left, LeftForm::Relief(_)) {
            self.drawing.left = LeftForm::Relief(Box::new(f));
        }
    }
}

/// The card of the form that says where the 3D shape goes and how wide it is; `zero` is the
/// job's origin.
fn relief_place_and_size(ui: &mut Ui, f: &mut ReliefForm, zero: [f64; 2], unit: &str) {
    ui.spacing_mut().item_spacing.y = 3.0;
    ui.add(egui::Label::new(f.name.as_str()).truncate());
    ui.add_space(2.0);
    bold(ui, tr("Position and Size"));
    ui.horizontal(|ui| {
        labelled_from(ui, "X", 10.0, &mut f.at[0], zero[0], 52.0, "");
        labelled_from(ui, "Y", 10.0, &mut f.at[1], zero[1], 52.0, "");
    });
    labelled(ui, tr("Width"), 44.0, &mut f.width, 60.0, unit);
    f.width = f.width.max(1e-3);
    ui.label(
        RichText::new(tf!("Depth (Y): {} {unit}", crate::cam::toolpath::trim(f.width * f.h as f64 / f.w as f64))).color(theme::MUTED()),
    );
}

/// The card of the form for the 3D shape's height: how high, on what base, which way a picture
/// is read, and how much it is smoothed.
fn relief_height(ui: &mut Ui, f: &mut ReliefForm, unit: &str) {
    ui.spacing_mut().item_spacing.y = 3.0;
    bold(ui, tr("Height"));
    labelled(ui, tr("Height"), 44.0, &mut f.height, 60.0, unit);
    labelled(ui, tr("Base"), 44.0, &mut f.base, 60.0, unit);
    f.height = f.height.max(0.0);
    f.base = f.base.max(0.0);
    if let Some(r) = f.true_ratio {
        let natural = r * f.width;
        ui.label(RichText::new(tf!("True proportions: {} {unit}", crate::cam::toolpath::trim(natural))).color(theme::MUTED()));
        if ui.button(tr("Use True Proportions")).clicked() {
            f.height = natural;
        }
    }
    if f.is_picture {
        ui.add_space(3.0);
        ui.radio_value(&mut f.invert, false, tr("Light is high"));
        ui.radio_value(&mut f.invert, true, tr("Dark is high (lithophane)"));
    }
    let mut smooth = f.smooth as f32;
    ui.add_space(3.0);
    ui.label(tr("Smoothing"));
    ui.spacing_mut().slider_width = 130.0;
    if ui.add(egui::Slider::new(&mut smooth, 0.0..=8.0).step_by(1.0).fixed_decimals(0)).changed() {
        f.smooth = smooth as usize;
    }
}
