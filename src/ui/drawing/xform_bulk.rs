//! The distort and bulk transform forms, and joining open paths back together.

use super::bulk::resize_each;
use super::constraints::RulesState;
use super::distort::envelope_check;
use super::types::EnvelopeKind;
use super::xform_forms::placing::own_box_choice;
use super::xform_forms::prefill_bulk;
use crate::geom::{Path, P};
use crate::project::shapes::{classify, Class};
use crate::ui::app::*;
use crate::ui::drawing::distort::DistortState;
use crate::ui::icons::Icon;
use crate::ui::panels::{anchor_grid, note};
use crate::ui::{card, labelled, theme};
use egui::{vec2, Sense, Ui};

impl ToolInHand {
    /// Lists the alike shapes on the sheet, and changes the selected ones together.
    pub(super) fn bulk_form(&mut self, work: &mut Work, ui: &mut Ui, f: &mut XformForm, unit: &str) {
        self.similar_shapes_card(work, ui, f, unit);
        bulk_resize_card(work, ui, f, unit);
    }

    /// The alike shapes on the sheet, one line per kind and size; a click selects a line's shapes.
    fn similar_shapes_card(&mut self, work: &mut Work, ui: &mut Ui, f: &mut XformForm, unit: &str) {
        card(ui, |ui| {
            crate::ui::icon_caps(ui, Icon::Similar, crate::i18n::tr("Shapes on the sheet"));
            note(ui, crate::i18n::tr("Click a line to select all the shapes in it."));
            let groups = work.doc.vectors.similar_groups(work.doc.sight(), f.tolerance, f.layer_only.then_some(work.doc.active_layer));
            if groups.is_empty() {
                note(ui, crate::i18n::tr("Nothing drawn yet."));
            }
            egui::ScrollArea::vertical().max_height(190.0).id_salt("similar_groups").show(ui, |ui| {
                for g in &groups {
                    let chosen = g.ids.iter().all(|id| work.selection.shapes.contains(id)) && g.ids.len() == work.selection.shapes.len();
                    let text = format!("{} ×  {}", g.ids.len(), g.class.describe(unit));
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
                        work.selection.shapes.clone_from(&g.ids);
                        f.bulk_d = 0.0;
                        f.bulk_w = 0.0;
                        f.bulk_h = 0.0;
                        prefill_bulk(work, f);
                        self.tool = Tool2::Select;
                    }
                }
            });
            ui.separator();
            labelled(ui, crate::i18n::tr("Alike within"), theme::LABEL_TOOL_ROWS, &mut f.tolerance, theme::FIELD_FORM, unit);
            f.tolerance = f.tolerance.max(0.0);
            ui.checkbox(&mut f.layer_only, crate::i18n::tr("Only the active layer"));
        });
    }
}

impl DistortState {
    /// Making the envelope: which kind, whether the selection suits it, and the button that applies it.
    /// Says whether that one was clicked.
    fn create_envelope_card(&self, work: &Work, ui: &mut Ui, f: &mut XformForm) -> bool {
        let mut apply = false;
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
            let check = envelope_check(work, f.envelope_kind);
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
                    let active = self.envelope.is_some();
                    apply = ui
                        .add_enabled(check.is_ok() && !active, egui::Button::new(crate::i18n::tr("Apply")).min_size(vec2(74.0, 20.0)))
                        .clicked();
                });
            });
        });
        apply
    }

    /// Changing the envelope once applied, and the button that keeps the distortion.
    fn edit_envelope_card(&mut self, ui: &mut Ui) {
        card(ui, |ui| {
            crate::ui::icon_caps(ui, Icon::Edit, crate::i18n::tr("Edit Envelope"));
            let active = self.envelope.is_some();
            let handles = self.envelope.as_ref().is_some_and(|e| e.has_handles());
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
}

/// The settings of Xform::Distort.
pub(super) fn xform_distort(
    board: &mut DrawingBoard,
    work: &mut Work,
    ui: &mut Ui,
    f: &mut XformForm,
    apply_label: &mut Option<&'static str>,
) {
    *apply_label = None;
    if f.envelope_kind == EnvelopeKind::BoundingBox && board.distort.envelope.is_none() {
        own_box_choice(work, ui, f);
    }
    if board.distort.create_envelope_card(work, ui, f) {
        board.distort.apply_envelope(work, &mut board.rules, f.envelope_kind, board.in_hand.form.wants_own_box());
    }
    board.distort.edit_envelope_card(ui);
}

/// The sizes to give all the selected shapes together, and the button that does it.
fn bulk_resize_card(work: &mut Work, ui: &mut Ui, f: &mut XformForm, unit: &str) {
    let selected: Vec<Class> = work.chosen_vectors().filter_map(classify).collect();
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
            resize_each(work, d, w, h, f.anchor, f.bulk_ratio);
        }
    });
}

/// After trimming, connects the pieces that still touch: within one shape, and between the
/// shapes of one layer whose open ends meet (what is left of two overlapping shapes trimmed).
pub(in crate::ui) fn rejoin_all(work: &mut Work, rules: &mut RulesState, tolerance: f64) {
    rules.keep(work, |work| {
        rejoin_lines(work, tolerance);
        rejoin_across(work, tolerance);
    });
}

/// Joins the lines of each shape made of several, some of them open.
fn rejoin_lines(work: &mut Work, tolerance: f64) {
    for v in &mut work.doc.vectors {
        if v.paths.iter().any(|p| !p.closed) && v.paths.len() > 1 {
            v.paths = crate::geom::join_paths(std::mem::take(&mut v.paths), tolerance);
        }
    }
}

/// Joins open lines of different shapes, layer by layer, when their ends meet.
fn rejoin_across(work: &mut Work, tolerance: f64) {
    let mut layers: Vec<usize> = work.doc.vectors.iter().map(|v| v.layer).collect();
    layers.sort_unstable();
    layers.dedup();
    for layer in layers {
        let meeting = shapes_whose_ends_meet(work, layer, tolerance);
        if meeting.len() < 2 {
            continue;
        }
        let paths: Vec<Path> =
            work.doc.vectors.iter().filter(|v| meeting.contains(&v.id())).flat_map(|v| v.paths.iter().cloned()).collect();
        let made = work.doc.put_lines_instead(&meeting, crate::geom::join_paths(paths, tolerance));
        for v in work.doc.vectors.iter_mut().filter(|v| made.contains(&v.id())) {
            v.layer = layer;
        }
    }
}

/// The shapes of a layer with an open line whose end meets an open end of another shape. Shapes
/// under rules are left as they are: joined, they would be new shapes and lose their rules; their
/// trimmed ends are already held together by the rules the trim added.
fn shapes_whose_ends_meet(work: &Work, layer: usize, tolerance: f64) -> Vec<u64> {
    let ruled: std::collections::HashSet<u64> = work.doc.constraints.iter().flat_map(|c| c.items.iter().map(|e| e.vector())).collect();
    let ends: Vec<(u64, P)> = work
        .doc
        .vectors
        .iter()
        .filter(|v| v.layer == layer && work.doc.sight().can_pick(v) && !ruled.contains(&v.id()))
        .flat_map(|v| {
            v.paths
                .iter()
                .filter(|p| !p.closed && p.pts.len() >= 2)
                .flat_map(move |p| [(v.id(), p.pts[0]), (v.id(), p.pts[p.pts.len() - 1])])
        })
        .collect();
    let mut meeting: Vec<u64> = Vec::new();
    for (i, (a, pa)) in ends.iter().enumerate() {
        let touches = ends.iter().enumerate().any(|(j, (b, pb))| i != j && a != b && (pa[0] - pb[0]).hypot(pa[1] - pb[1]) <= tolerance);
        if touches && !meeting.contains(a) {
            meeting.push(*a);
        }
    }
    meeting
}
