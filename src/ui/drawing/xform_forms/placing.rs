//! The forms that put shapes elsewhere: move, the machine's zero, size, rotate, mirror and line up.

use crate::ui::app::*;
use crate::ui::drawing::edit::arranging::{align_to_last_center, align_to_last_edge, mirror, mirror_in_box, space_selection};
use crate::ui::drawing::edit::box_for;
use crate::ui::drawing::selection_edit::align_selected;
use crate::ui::drawing::turnedbox::{box_turned, straighten_box};
use crate::ui::drawing::types::Edge;
use crate::ui::icons::Icon;
use crate::ui::panels::{anchor_grid, note};
use crate::ui::theme;
use crate::ui::{
    card, explain, icon_caps, label_widget, labelled, labelled_from, number, pic_button, pictured_pills, pills, worded_button, Pic,
};
use egui::{RichText, Ui};

impl App {
    /// The machine's zero, on its own: what it is, where it is, and where to put it.
    pub(super) fn xform_zero_only(&mut self, ui: &mut Ui, f: &mut XformForm, unit: &'static str, apply_label: &mut Option<&'static str>) {
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            let wording = crate::i18n::tr(
                "The X/Y zero is the point the machine takes as X0 Y0: every position in \
                the toolpaths' files is counted from it. Put it where you will set the machine's zero on the board: \
                a corner, the middle, or a point of the selected shapes.",
            );
            note(ui, wording);
            ui.horizontal(|ui| {
                icon_caps(ui, Icon::Select, crate::i18n::tr("Point of the selection"));
                ui.add_space(12.0);
                anchor_grid(ui, &mut f.anchor, crate::i18n::tr("Anchor"));
            });
        });
        self.zero_card(ui, f.anchor, unit);
        *apply_label = None;
    }

    /// The settings of Xform::Move.
    pub(super) fn xform_move(&mut self, ui: &mut Ui, f: &mut XformForm, unit: &'static str) {
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.horizontal(|ui| {
                icon_caps(ui, Icon::Select, crate::i18n::tr("Held by"));
                ui.add_space(12.0);
                anchor_grid(ui, &mut f.anchor, crate::i18n::tr("Anchor"));
            });
            let before = f.absolute;
            if let Some(k) = pictured_pills(
                ui,
                &[(Some(Pic::MoveTo), crate::i18n::tr("To a place")), (Some(Pic::MoveBy), crate::i18n::tr("By a distance"))],
                if f.absolute { 0 } else { 1 },
            ) {
                f.absolute = k == 0;
            }
            if before != f.absolute {
                if f.absolute {
                    if let Some((lo, hi)) = self.work.selected_bbox() {
                        let at = f.anchor.of_box(lo, hi);
                        (f.dx, f.dy) = (at[0], at[1]);
                    }
                } else {
                    (f.dx, f.dy) = (0.0, 0.0);
                }
            }
            explain(
                ui,
                if f.absolute { Pic::MoveTo } else { Pic::MoveBy },
                if f.absolute {
                    crate::i18n::tr("The point it's held by goes to X, Y, counted from the job's zero.")
                } else {
                    crate::i18n::tr("Everything moves X across and Y up from where it is.")
                },
            );
            // An absolute position counts from the job's origin; a relative one is only a distance.
            let zero = if f.absolute { self.work.doc.job.origin() } else { [0.0, 0.0] };
            ui.horizontal(|ui| {
                labelled_from(ui, "X", theme::LABEL_AXIS, &mut f.dx, zero[0], theme::FIELD_FORM_WIDER, "");
                labelled_from(ui, "Y", theme::LABEL_AXIS, &mut f.dy, zero[1], theme::FIELD_FORM_WIDER, unit);
            });
        });
    }

    /// With turned shapes chosen: whether the form follows their own box, or the sheet.
    pub(in crate::ui::drawing) fn own_box_choice(&mut self, ui: &mut Ui, f: &mut XformForm) {
        let Some(b) = box_turned(&self.work) else { return };
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::Rotate, crate::i18n::tr("Turned shape"));
            let turn = crate::cam::toolpath::trim((b.angle * 10.0).round() / 10.0);
            ui.checkbox(&mut f.own_box, tf!("Follow its turn ({turn}°)"));
            if worded_button(ui, true, Icon::Rect, crate::i18n::tr("Straighten its box"))
                .on_hover_text(crate::i18n::tr("The shape stays as it is; its handles are straight on the sheet again."))
                .clicked()
            {
                straighten_box(&mut self.work);
            }
        });
    }

    /// The settings of Xform::Scale.
    pub(super) fn xform_scale(&mut self, ui: &mut Ui, f: &mut XformForm, unit: &'static str) {
        self.own_box_choice(ui, f);
        let size = box_for(&self.work, f).map_or([0.0, 0.0], |b| [b.hi[0] - b.lo[0], b.hi[1] - b.lo[1]]);
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.horizontal(|ui| {
                icon_caps(ui, Icon::Select, crate::i18n::tr("Grows from"));
                ui.add_space(12.0);
                anchor_grid(ui, &mut f.anchor, crate::i18n::tr("Anchor"));
            });
            icon_caps(ui, Icon::Measure, crate::i18n::tr("Size"));
            // Two boxes side by side: both smaller in a narrow panel.
            let tight = if ui.available_width() < 236.0 { 10.0 } else { 0.0 };
            let (field, percent) = (theme::FIELD_FORM_WIDE - tight, theme::FIELD_PERCENT - tight);
            let mut w = size[0] * f.sx / 100.0;
            ui.horizontal(|ui| {
                if labelled(ui, crate::i18n::tr("Width"), theme::LABEL_SIZE_FORM, &mut w, field, unit) && size[0] > 0.0 {
                    f.sx = w / size[0] * 100.0;
                }
                labelled(ui, "", theme::LABEL_INDENT_2, &mut f.sx, percent, "%");
            });
            if f.keep_ratio {
                f.sy = f.sx;
            }
            let mut h = size[1] * f.sy / 100.0;
            ui.horizontal(|ui| {
                if labelled(ui, crate::i18n::tr("Height"), theme::LABEL_SIZE_FORM, &mut h, field, unit) && size[1] > 0.0 {
                    f.sy = h / size[1] * 100.0;
                    if f.keep_ratio {
                        f.sx = f.sy;
                    }
                }
                labelled(ui, "", theme::LABEL_INDENT_2, &mut f.sy, percent, "%");
            });
            ui.checkbox(&mut f.keep_ratio, crate::i18n::tr("Keep the proportions"));
            ui.checkbox(&mut f.each, crate::i18n::tr("Each shape on its own"));
        });
    }

    /// The settings of Xform::Rotate.
    pub(super) fn xform_rotate(&mut self, ui: &mut Ui, f: &mut XformForm) {
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::Select, crate::i18n::tr("Turns around"));
            ui.horizontal(|ui| {
                let before = f.anchor;
                ui.vertical(|ui| anchor_grid(ui, &mut f.anchor, crate::i18n::tr("Pivot")));
                if f.anchor != before {
                    if let Some((lo, hi)) = self.work.moving_bbox() {
                        f.pivot = f.anchor.of_box(lo, hi);
                    }
                }
                ui.vertical(|ui| {
                    let zero = self.work.doc.job.origin();
                    labelled_from(ui, "X", theme::LABEL_AXIS, &mut f.pivot[0], zero[0], theme::FIELD_PIVOT, "");
                    labelled_from(ui, "Y", theme::LABEL_AXIS, &mut f.pivot[1], zero[1], theme::FIELD_PIVOT, "");
                });
            });
            icon_caps(ui, Icon::Rotate, crate::i18n::tr("By"));
            ui.horizontal(|ui| {
                number(ui, &mut f.angle, 56.0);
                ui.label("°");
                let quick = [-90.0, 90.0, 180.0];
                let at = quick.iter().position(|a| (f.angle - *a).abs() < crate::geom::SAME).unwrap_or(9);
                if let Some(k) = pills(ui, &["-90°", "90°", "180°"], at) {
                    f.angle = quick[k];
                }
            });
            ui.checkbox(&mut f.each, crate::i18n::tr("Each shape on its own, around the anchor"));
        });
    }

    /// The settings of Xform::Mirror.
    pub(super) fn xform_mirror(&mut self, ui: &mut Ui, f: &mut XformForm, apply_label: &mut Option<&'static str>) {
        *apply_label = None;
        let mut go: Option<(bool, Option<Edge>, bool)> = None;
        self.own_box_choice(ui, f);
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::Mirror, crate::i18n::tr("Flip in place"));
            ui.horizontal_wrapped(|ui| {
                if pic_button(ui, Pic::FlipLeftRight, crate::i18n::tr("Left to right")).clicked() {
                    go = Some((true, None, f.about_job));
                }
                if pic_button(ui, Pic::FlipTopBottom, crate::i18n::tr("Top to bottom")).clicked() {
                    go = Some((false, None, f.about_job));
                }
            });
            ui.checkbox(&mut f.about_job, crate::i18n::tr("Around the middle of the job"));
            icon_caps(ui, Icon::Mirror, crate::i18n::tr("Flip over an edge"));
            ui.horizontal_wrapped(|ui| {
                for (pic, name, h, edge) in [
                    (Pic::FlipEdgeLeft, crate::i18n::tr("Left"), true, Edge::Left),
                    (Pic::FlipEdgeRight, crate::i18n::tr("Right"), true, Edge::Right),
                    (Pic::FlipEdgeTop, crate::i18n::tr("Top"), false, Edge::Top),
                    (Pic::FlipEdgeBottom, crate::i18n::tr("Bottom"), false, Edge::Bottom),
                ] {
                    if pic_button(ui, pic, name).clicked() {
                        go = Some((h, Some(edge), false));
                    }
                }
            });
            ui.checkbox(&mut f.copy, crate::i18n::tr("Keep the original and flip a copy"));
        });
        if let Some((h, edge, job)) = go {
            match box_turned(&self.work).filter(|_| f.own_box && !job) {
                Some(b) => mirror_in_box(&mut self.work, b, h, edge, f.copy),
                None => mirror(&mut self.work, h, edge, job, f.copy),
            }
        }
    }

    /// The settings of Xform::Align.
    pub(super) fn xform_align(&mut self, ui: &mut Ui, apply_label: &mut Option<&'static str>) {
        *apply_label = None;
        self.align_on_board_card(ui);
        self.align_on_last_shape_card(ui);
        self.even_gaps_card(ui);
    }

    /// Lining the selection up on the board: its sides, its middles, its centre.
    fn align_on_board_card(&mut self, ui: &mut Ui) {
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::JobSetup, crate::i18n::tr("On the board"));
            ui.horizontal_wrapped(|ui| {
                for (pic, label, x, y) in [
                    (Pic::AlignLeft, crate::i18n::tr("Left"), Some(-1), None),
                    (Pic::AlignCentreX, crate::i18n::tr("Center X"), Some(0), None),
                    (Pic::AlignRight, crate::i18n::tr("Right"), Some(1), None),
                    (Pic::AlignTop, crate::i18n::tr("Top"), None, Some(1)),
                    (Pic::AlignCentreY, crate::i18n::tr("Center Y"), None, Some(0)),
                    (Pic::AlignBottom, crate::i18n::tr("Bottom"), None, Some(-1)),
                    (Pic::AlignCentre, crate::i18n::tr("Center"), Some(0), Some(0)),
                ] {
                    if pic_button(ui, pic, label).clicked() {
                        align_selected(&mut self.work, x, y);
                    }
                }
            });
        });
    }

    /// Lining the selection up on the last shape picked: its centre, or its edges from inside or outside.
    fn align_on_last_shape_card(&mut self, ui: &mut Ui) {
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::Select, crate::i18n::tr("On the last shape picked"));
            ui.horizontal_wrapped(|ui| {
                if pic_button(ui, Pic::AlignCentreX, "X").clicked() {
                    align_to_last_center(&mut self.work, true, false);
                }
                if pic_button(ui, Pic::AlignCentre, crate::i18n::tr("Both")).clicked() {
                    align_to_last_center(&mut self.work, true, true);
                }
                if pic_button(ui, Pic::AlignCentreY, "Y").clicked() {
                    align_to_last_center(&mut self.work, false, true);
                }
            });
            for (label, inside) in [(crate::i18n::tr("Inside Edge"), true), (crate::i18n::tr("Outside Edge"), false)] {
                ui.label(RichText::new(label).size(12.0).color(theme::MUTED()));
                ui.horizontal_wrapped(|ui| {
                    for (pic, name, edge) in [
                        (Pic::AlignLeft, crate::i18n::tr("Left"), Edge::Left),
                        (Pic::AlignRight, crate::i18n::tr("Right"), Edge::Right),
                        (Pic::AlignTop, crate::i18n::tr("Top"), Edge::Top),
                        (Pic::AlignBottom, crate::i18n::tr("Bottom"), Edge::Bottom),
                    ] {
                        let response = pic_button(ui, pic, name);
                        label_widget(&response, &format!("{label} {name}"));
                        if response.clicked() {
                            align_to_last_edge(&mut self.work, edge, inside);
                        }
                    }
                });
            }
        });
    }

    /// Spreading the selection out with even gaps, across or up and down.
    fn even_gaps_card(&mut self, ui: &mut Ui) {
        card(ui, |ui| {
            icon_caps(ui, Icon::BlockCopy, crate::i18n::tr("Even gaps between them"));
            ui.horizontal_wrapped(|ui| {
                if pic_button(ui, Pic::SpaceAcross, crate::i18n::tr("Across")).clicked() {
                    space_selection(&mut self.work, true);
                }
                if pic_button(ui, Pic::SpaceUpDown, crate::i18n::tr("Up and Down")).clicked() {
                    space_selection(&mut self.work, false);
                }
            });
        });
    }
}
