//! The forms that change shapes' edges: offset, trim, join, fillet, and the check of the drawing.

use crate::geom::FilletKind;
use crate::ui::app::*;
use crate::ui::drawing::edit::joining::join_counts;
use crate::ui::icons::Icon;
use crate::ui::panels::note;
use crate::ui::theme;
use crate::ui::{card, draw_pic, explain, icon_caps, labelled, pictured_pills, worded_button, Pic};
use egui::{vec2, RichText, Sense, Ui};

impl App {
    /// The trim form: how to trim, and whether to join what is left.
    pub(super) fn xform_trim(&mut self, ui: &mut Ui, f: &mut XformForm, apply_label: &mut Option<&'static str>) {
        *apply_label = None;
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            let wording = crate::i18n::tr(
                "To trim overlapping vectors click on sections of vectors you want to \
                delete, or hold the button and sweep across them.",
            );
            explain(ui, Pic::Icon(Icon::Trim), wording);
            explain(
                ui,
                Pic::Icon(Icon::Delete),
                crate::i18n::tr("To delete closed non-overlapping vectors hold down the Shift key when clicking."),
            );
            ui.checkbox(&mut f.rejoin, crate::i18n::tr("Join what's left when closing"));
            if !self.work.doc.constraints.is_empty() {
                let wording = crate::i18n::tr(
                    "Rules stay on the edges they were on. A dimension on a shortened line \
                    takes its new length, and rules on a removed part are removed.",
                );
                note(ui, wording);
            }
        });
    }

    /// The settings of Xform::Join.
    pub(super) fn xform_join(&mut self, ui: &mut Ui, f: &mut XformForm, unit: &'static str, apply_label: &mut Option<&'static str>) {
        *apply_label = Some(crate::i18n::tr("Join"));
        let (before, after) = join_counts(&self.work, f.distance);
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            explain(ui, Pic::JoinEnds, crate::i18n::tr("Ends closer than the gap below are joined into one line or a closed shape."));
            labelled(ui, crate::i18n::tr("Gap"), theme::LABEL_AUTO, &mut f.distance, theme::FIELD_FORM_WIDER, unit);
            icon_caps(ui, Icon::Select, crate::i18n::tr("Shapes"));
            egui::Grid::new("join_counts").num_columns(3).show(ui, |ui| {
                ui.label("");
                ui.label(RichText::new(crate::i18n::tr("now")).color(theme::MUTED()));
                ui.label(RichText::new(crate::i18n::tr("after")).color(theme::MUTED()));
                ui.end_row();
                ui.label(crate::i18n::tr("closed"));
                ui.label(before[0].to_string());
                ui.label(RichText::new(after[0].to_string()).strong());
                ui.end_row();
                ui.label(crate::i18n::tr("open"));
                ui.label(before[1].to_string());
                ui.label(RichText::new(after[1].to_string()).strong());
                ui.end_row();
            });
        });
    }

    /// The settings of Xform::Fillet.
    pub(super) fn xform_fillet(&mut self, ui: &mut Ui, f: &mut XformForm, unit: &'static str, apply_label: &mut Option<&'static str>) {
        *apply_label = None;
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            let kinds = [FilletKind::Normal, FilletKind::DogBone, FilletKind::TBone, FilletKind::Loop];
            let pics = [Pic::FilletNormal, Pic::FilletDogBone, Pic::FilletTBone, Pic::FilletLoop];
            let at = kinds.iter().position(|k| *k == f.fillet).unwrap_or(0);
            if let Some(k) = pictured_pills(
                ui,
                &[
                    (Some(pics[0]), crate::i18n::tr("Rounded")),
                    (Some(pics[1]), crate::i18n::tr("Dog-bone")),
                    (Some(pics[2]), crate::i18n::tr("T-bone")),
                    (Some(pics[3]), crate::i18n::tr("Plasma / drag knife")),
                ],
                at,
            ) {
                f.fillet = kinds[k];
            }
            explain(
                ui,
                pics[at],
                match f.fillet {
                    FilletKind::Normal => crate::i18n::tr(
                        "Click on an angled corner to change it into a circular fillet. \
                    Undo removes a fillet.",
                    ),
                    FilletKind::DogBone => crate::i18n::tr("Clears inside corners so slotted pieces fit together."),
                    FilletKind::TBone => crate::i18n::tr(
                        "The same clearance, for when the slot is the same size as the \
                    tool. It goes along the side you click nearer to: click a little on one side of the corner or \
                    the other.",
                    ),
                    FilletKind::Loop => crate::i18n::tr(
                        "A loop outside the corner, for a plasma torch or a drag knife to \
                    turn without stopping.",
                    ),
                },
            );
            labelled(ui, crate::i18n::tr("Radius or tool"), theme::LABEL_AUTO, &mut f.distance, theme::FIELD_FORM, unit);
        });
    }

    /// The settings of Xform::Validate.
    pub(super) fn xform_validate(&mut self, ui: &mut Ui, apply_label: &mut Option<&'static str>) {
        *apply_label = None;
        let zero = self.drawing.issues.iter().filter(|i| i.kind == crate::project::shapes::IssueKind::ZeroLength).count();
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            explain(
                ui,
                Pic::Icon(Icon::Validate),
                crate::i18n::tr("Looks for what would trouble a toolpath. With nothing selected, it looks at every visible shape."),
            );
            for (name, what, colour, kind, pic) in [
                (
                    crate::i18n::tr("Zero-length"),
                    crate::i18n::tr("a span with no length"),
                    theme::RAPID,
                    crate::project::shapes::IssueKind::ZeroLength,
                    Pic::IssueZero,
                ),
                (
                    crate::i18n::tr("Overlaps"),
                    crate::i18n::tr("lines lying on each other"),
                    theme::WARNING,
                    crate::project::shapes::IssueKind::Overlap,
                    Pic::IssueOverlap,
                ),
                (
                    crate::i18n::tr("Intersections"),
                    crate::i18n::tr("a shape crossing itself or another"),
                    theme::CUT,
                    crate::project::shapes::IssueKind::Intersection,
                    Pic::IssueCross,
                ),
            ] {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
                    ui.painter().rect_filled(r, 6.0, theme::CARD());
                    draw_pic(ui.painter(), r.shrink(4.0), pic, colour);
                    let n = self.drawing.issues.iter().filter(|i| i.kind == kind).count();
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(RichText::new(format!("{name}: {n}")).strong());
                        ui.label(RichText::new(what).size(11.0).color(theme::MUTED()));
                    });
                });
            }
            if worded_button(ui, true, Icon::Validate, crate::i18n::tr("Look for problems")).clicked() {
                self.drawing.validate(&mut self.work);
            }
            if worded_button(ui, zero > 0, Icon::Delete, crate::i18n::tr("Remove the spans with no length")).clicked() {
                self.drawing.fix_zero_length(&mut self.work);
            }
        });
    }
}

/// The offset form: outward or inward, the distance, and the corners.
pub(super) fn xform_offset(ui: &mut Ui, f: &mut XformForm, unit: &'static str) {
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        if let Some(k) = pictured_pills(
            ui,
            &[(Some(Pic::OffsetOut), crate::i18n::tr("Outward")), (Some(Pic::OffsetIn), crate::i18n::tr("Inward"))],
            if f.outward { 0 } else { 1 },
        ) {
            f.outward = k == 0;
        }
        explain(
            ui,
            if f.outward { Pic::OffsetOut } else { Pic::OffsetIn },
            if f.outward {
                crate::i18n::tr("A new outline around the shape, this far out.")
            } else {
                crate::i18n::tr("A new outline inside the shape, this far in.")
            },
        );
        labelled(ui, crate::i18n::tr("Distance"), theme::LABEL_AUTO, &mut f.distance, theme::FIELD_FORM_WIDE, unit);
        icon_caps(ui, Icon::Fillet, crate::i18n::tr("Corners"));
        if let Some(k) = pictured_pills(
            ui,
            &[(Some(Pic::CornersRound), crate::i18n::tr("Round corners")), (Some(Pic::CornersSharp), crate::i18n::tr("Sharp corners"))],
            usize::from(f.sharp_corners),
        ) {
            f.sharp_corners = k == 1;
        }
    });
}
