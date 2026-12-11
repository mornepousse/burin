//! The distort and bulk transform forms, and joining open paths back together.

use crate::project::shapes::{classify, Class};
use crate::ui::app::*;
use crate::ui::drawing::bulk::resize_each;
use crate::ui::drawing::types::EnvelopeKind;
use crate::ui::drawing::xform_forms::prefill_bulk;
use crate::ui::icons::Icon;
use crate::ui::panels::{anchor_grid, note};
use crate::ui::theme;
use crate::ui::{card, labelled};
use egui::{vec2, Sense, Ui};

impl App {
    /// The settings of Xform::Distort.
    pub(super) fn xform_distort(&mut self, ui: &mut Ui, f: &mut XformForm, apply_label: &mut Option<&'static str>) {
        *apply_label = None;
        if f.envelope_kind == EnvelopeKind::BoundingBox && self.drawing.envelope.is_none() {
            self.own_box_choice(ui, f);
        }
        self.create_envelope_card(ui, f);
        self.edit_envelope_card(ui);
    }

    /// Making the envelope: which kind, whether the selection suits it, and the button that applies it.
    fn create_envelope_card(&mut self, ui: &mut Ui, f: &mut XformForm) {
        card(ui, |ui| {
            crate::ui::icon_caps(ui, Icon::Distort, crate::i18n::tr("Create Envelope"));
            let wording = crate::i18n::tr(
                "Select the object to distort and (optionally) one or two open vectors to \
                define the bottom and top of the initial distortion envelope.",
            );
            ui.label(wording);
            ui.add_space(theme::GAP_GROUP);
            let kinds = [EnvelopeKind::BoundingBox, EnvelopeKind::OneCurve, EnvelopeKind::TwoCurves];
            let at = kinds.iter().position(|k| *k == f.envelope_kind).unwrap_or(0);
            if let Some(k) = crate::ui::pictured_pills(
                ui,
                &[
                    (Some(crate::ui::Pic::EnvelopeBox), crate::i18n::tr("Bounding Box")),
                    (Some(crate::ui::Pic::EnvelopeOneCurve), crate::i18n::tr("Above a Single Curve")),
                    (Some(crate::ui::Pic::EnvelopeTwoCurves), crate::i18n::tr("Between Two Curves")),
                ],
                at,
            ) {
                f.envelope_kind = kinds[k];
            }
            ui.add_space(theme::GAP_GROUP);
            let check = self.envelope_check(f.envelope_kind);
            match &check {
                Ok(()) => {
                    ui.colored_label(egui::Color32::from_rgb(120, 214, 140), crate::i18n::tr("Selected vectors are valid."));
                }
                Err(why) => {
                    ui.colored_label(theme::ERROR, why);
                }
            }
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let active = self.drawing.envelope.is_some();
                    if ui
                        .add_enabled(check.is_ok() && !active, egui::Button::new(crate::i18n::tr("Apply")).min_size(vec2(74.0, 20.0)))
                        .clicked()
                    {
                        self.apply_envelope(f.envelope_kind);
                    }
                });
            });
        });
    }

    /// Changing the envelope once applied, and the button that keeps the distortion.
    fn edit_envelope_card(&mut self, ui: &mut Ui) {
        card(ui, |ui| {
            crate::ui::icon_caps(ui, Icon::Edit, crate::i18n::tr("Edit Envelope"));
            let active = self.drawing.envelope.is_some();
            let handles = self.drawing.envelope.as_ref().is_some_and(|e| e.has_handles());
            ui.label(if handles {
                crate::i18n::tr("Drag the four corners on the sheet to reshape the object.")
            } else if active {
                crate::i18n::tr("The object follows the curves you chose.")
            } else {
                crate::i18n::tr("Apply an envelope to edit it here.")
            });
            if ui
                .add_enabled(active, egui::Button::new(crate::i18n::tr("Bake Distortion")).min_size(vec2(ui.available_width() - 2.0, 20.0)))
                .clicked()
            {
                self.bake_envelope();
            }
        });
    }

    /// Lists the alike shapes on the sheet, and changes the selected ones together.
    pub(super) fn bulk_form(&mut self, ui: &mut Ui, f: &mut XformForm, unit: &str) {
        self.similar_shapes_card(ui, f, unit);
        self.bulk_resize_card(ui, f, unit);
    }

    /// The alike shapes on the sheet, one line per kind and size; a click selects a line's shapes.
    fn similar_shapes_card(&mut self, ui: &mut Ui, f: &mut XformForm, unit: &str) {
        card(ui, |ui| {
            crate::ui::icon_caps(ui, Icon::Similar, crate::i18n::tr("Shapes on the sheet"));
            note(ui, crate::i18n::tr("Click a line to select all the shapes in it."));
            let groups = self.work.doc.vectors.similar_groups(
                self.work.doc.sight(),
                f.tolerance,
                f.layer_only.then_some(self.work.doc.active_layer),
            );
            if groups.is_empty() {
                note(ui, crate::i18n::tr("Nothing drawn yet."));
            }
            egui::ScrollArea::vertical().max_height(190.0).id_salt("similar_groups").show(ui, |ui| {
                for g in &groups {
                    let chosen =
                        g.ids.iter().all(|id| self.work.selection.shapes.contains(id)) && g.ids.len() == self.work.selection.shapes.len();
                    let text = format!("{} x  {}", g.ids.len(), g.class.describe(unit));
                    // Each line with a picture of its kind of shape.
                    let icon = match g.class {
                        Class::Circle { .. } => Icon::Circle,
                        Class::Rectangle { .. } => Icon::Rect,
                        Class::Other { .. } => Icon::Curve,
                    };
                    let picked = ui
                        .horizontal_wrapped(|ui| {
                            let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                            crate::ui::icons::paint(ui.painter(), r, icon, true);
                            ui.selectable_label(chosen, text).clicked()
                        })
                        .inner;
                    if picked {
                        self.work.selection.shapes = g.ids.clone();
                        f.bulk_d = 0.0;
                        f.bulk_w = 0.0;
                        f.bulk_h = 0.0;
                        prefill_bulk(&self.work, f);
                        self.drawing.tool = Tool2::Select;
                    }
                }
            });
            ui.separator();
            labelled(ui, crate::i18n::tr("Alike within"), theme::LABEL_TOOL_ROWS, &mut f.tolerance, theme::FIELD_FORM, unit);
            f.tolerance = f.tolerance.max(0.0);
            ui.checkbox(&mut f.layer_only, crate::i18n::tr("Only the active layer"));
        });
    }

    /// The sizes to give all the selected shapes together, and the button that does it.
    fn bulk_resize_card(&mut self, ui: &mut Ui, f: &mut XformForm, unit: &str) {
        let selected: Vec<Class> = self.work.chosen_vectors().filter_map(classify).collect();
        let circles = selected.iter().filter(|c| matches!(c, Class::Circle { .. })).count();
        let others = selected.len() - circles;
        card(ui, |ui| {
            crate::ui::icon_caps(ui, Icon::Scale, &tf!("Change the {} selected", selected.len()));
            if selected.is_empty() {
                note(ui, crate::i18n::tr("Select shapes on the sheet, or pick a line above."));
                return;
            }
            if circles > 0 {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut f.set_d, "");
                    let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                    crate::ui::draw_pic(ui.painter(), r, crate::ui::Pic::Diameter, theme::ACCENT);
                    labelled(ui, crate::i18n::tr("Diameter"), theme::LABEL_BULK_FORM, &mut f.bulk_d, theme::FIELD_FORM_WIDER, unit);
                });
            }
            if others > 0 {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut f.set_w, "");
                    labelled(ui, crate::i18n::tr("Width"), theme::LABEL_BULK_FORM, &mut f.bulk_w, theme::FIELD_FORM_WIDER, unit);
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut f.set_h, "");
                    labelled(ui, crate::i18n::tr("Height"), theme::LABEL_BULK_FORM, &mut f.bulk_h, theme::FIELD_FORM_WIDER, unit);
                });
            }
            if others > 0 && f.set_w != f.set_h {
                ui.checkbox(&mut f.bulk_ratio, crate::i18n::tr("Keep the proportions"))
                    .on_hover_text(crate::i18n::tr("The other size of each shape follows, so none is stretched."));
            }
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Keep in place"));
                ui.add_space(8.0);
                anchor_grid(ui, &mut f.anchor, crate::i18n::tr("Keep in place"));
            });
            note(ui, crate::i18n::tr("Each shape changes around its own point, so holes stay where they are."));
            ui.add_space(theme::GAP_GROUP);
            if crate::ui::worded_button(ui, true, Icon::Scale, crate::i18n::tr("Apply to All Selected")).clicked() {
                let d = (circles > 0 && f.set_d).then_some(f.bulk_d);
                let w = (others > 0 && f.set_w).then_some(f.bulk_w);
                let h = (others > 0 && f.set_h).then_some(f.bulk_h);
                resize_each(&mut self.work, d, w, h, f.anchor, f.bulk_ratio);
            }
        });
    }

    /// After trimming, connects the pieces of each shape that still touch.
    pub(crate) fn rejoin_all(&mut self, tolerance: f64) {
        self.drawing.rules.keep(&mut self.work, |work| rejoin_lines(work, tolerance));
    }
}

/// Joins the lines of each shape made of several, some of them open.
fn rejoin_lines(work: &mut Work, tolerance: f64) {
    for v in &mut work.doc.vectors {
        if v.paths.iter().any(|p| !p.closed) && v.paths.len() > 1 {
            v.paths = crate::geom::join_paths(std::mem::take(&mut v.paths), tolerance);
        }
    }
}
