//! The transform forms that make copies (block, circular, along a path) and the nesting form.

use crate::cam::toolpath;
use crate::project::nesting::OnSheet;
use crate::project::Datum;
use crate::ui::app::*;
use crate::ui::icons::Icon;
use crate::ui::panels::{anchor_grid_with, copies_grid_preview, copies_round_preview, note};
use crate::ui::theme;
use crate::ui::{card, count_box, explain, icon_caps, labelled, pictured_pills, Pic};
use egui::{vec2, RichText, Sense, Ui};

impl App {
    /// The settings of Xform::BlockCopy.
    pub(super) fn xform_block_copy(&mut self, ui: &mut Ui, f: &mut XformForm, unit: &'static str, apply_label: &mut Option<&'static str>) {
        *apply_label = Some(crate::i18n::tr("Copy"));
        let size = self.work.selected_bbox().map_or([0.0, 0.0], |(lo, hi)| [hi[0] - lo[0], hi[1] - lo[1]]);
        copies_grid_preview(ui, f.rows.max(1), f.cols.max(1), f.shift);
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            note(ui, &tf!("Each one is {} × {} {unit}.", toolpath::trim(size[0]), toolpath::trim(size[1])));
            icon_caps(ui, Icon::BlockCopy, crate::i18n::tr("How many"));
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Rows (Y)"));
                count_box(ui, &mut f.rows, 44.0);
                ui.label(crate::i18n::tr("Columns"));
                count_box(ui, &mut f.cols, 44.0);
            });
            icon_caps(ui, Icon::Move, crate::i18n::tr("Which way"));
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Columns"));
                if let Some(k) = pictured_pills(
                    ui,
                    &[(None, crate::i18n::tr("To the right")), (None, crate::i18n::tr("To the left"))],
                    usize::from(f.copy_left),
                ) {
                    f.copy_left = k == 1;
                }
            });
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Rows"));
                if let Some(k) = pictured_pills(
                    ui,
                    &[(None, crate::i18n::tr("Upwards")), (None, crate::i18n::tr("Downwards"))],
                    usize::from(f.copy_down),
                ) {
                    f.copy_down = k == 1;
                }
            });
            icon_caps(ui, Icon::Measure, crate::i18n::tr("Spacing"));
            if let Some(k) = pictured_pills(
                ui,
                &[(Some(Pic::GridGap), crate::i18n::tr("Gap")), (Some(Pic::GridOffset), crate::i18n::tr("Offset"))],
                usize::from(f.use_offset),
            ) {
                f.use_offset = k == 1;
            }
            grid_spacing_fields(ui, f.use_offset, &mut f.dx, &mut f.dy, &mut f.shift, unit);
            ui.checkbox(&mut f.group, crate::i18n::tr("Group Copies"));
        });
    }

    /// The settings of Xform::CircularCopy.
    pub(super) fn xform_circular_copy(
        &mut self,
        ui: &mut Ui,
        f: &mut XformForm,
        unit: &'static str,
        apply_label: &mut Option<&'static str>,
    ) {
        *apply_label = Some(crate::i18n::tr("Copy"));
        copies_round_preview(ui, f.count.max(1), f.rotate_copies);
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::CircularCopy, crate::i18n::tr("Round the point at"));
            ui.horizontal(|ui| {
                labelled(ui, "X", theme::LABEL_AXIS, &mut f.dx, theme::FIELD_FORM, "");
                labelled(ui, "Y", theme::LABEL_AXIS, &mut f.dy, theme::FIELD_FORM, unit);
            });
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Number of items"));
                count_box(ui, &mut f.count, 44.0);
            });
            ui.checkbox(&mut f.rotate_copies, crate::i18n::tr("Rotate Copies"));
            icon_caps(ui, Icon::Rotate, crate::i18n::tr("Angle"));
            let before = f.total_angle;
            if let Some(k) = pictured_pills(
                ui,
                &[(Some(Pic::TotalAngle), crate::i18n::tr("Total Angle")), (Some(Pic::StepAngle), crate::i18n::tr("Step Angle"))],
                if f.total_angle { 0 } else { 1 },
            ) {
                f.total_angle = k == 0;
            }
            if before != f.total_angle {
                let n = f.count.max(1) as f64;
                f.angle = if f.total_angle { f.angle * n } else { f.angle / n };
            }
            explain(
                ui,
                if f.total_angle { Pic::TotalAngle } else { Pic::StepAngle },
                if f.total_angle {
                    crate::i18n::tr("The copies share this angle between them.")
                } else {
                    crate::i18n::tr("Each copy turns this much from the one before.")
                },
            );
            ui.horizontal(|ui| {
                crate::ui::number(ui, &mut f.angle, 60.0);
                ui.label("°");
            });
            ui.checkbox(&mut f.group, crate::i18n::tr("Group Copies"));
        });
    }

    /// The settings of Xform::CopyAlong.
    pub(super) fn xform_copy_along(&mut self, ui: &mut Ui, f: &mut XformForm, unit: &'static str, apply_label: &mut Option<&'static str>) {
        *apply_label = Some(crate::i18n::tr("Copy"));
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::CopyAlong, crate::i18n::tr("What goes along the line"));
            if let Some(k) = pictured_pills(
                ui,
                &[(Some(Pic::AlongObjects), crate::i18n::tr("The shape picked")), (Some(Pic::AlongCircles), crate::i18n::tr("Circles"))],
                usize::from(f.copy_circles),
            ) {
                f.copy_circles = k == 1;
            }
            if f.copy_circles {
                labelled(ui, crate::i18n::tr("Diameter"), theme::LABEL_AUTO, &mut f.size, theme::FIELD_FORM, unit);
            } else {
                explain(ui, Pic::AlongObjects, crate::i18n::tr("Select the object to copy, then one vector to copy it along."));
            }
            icon_caps(ui, Icon::Measure, crate::i18n::tr("How they're spaced"));
            if let Some(k) = pictured_pills(
                ui,
                &[(Some(Pic::ByDistance), crate::i18n::tr("A set distance apart")), (Some(Pic::ByCount), crate::i18n::tr("A set number"))],
                usize::from(f.by_number),
            ) {
                f.by_number = k == 1;
            }
            if f.by_number {
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Number of copies"));
                    count_box(ui, &mut f.count, 44.0);
                });
            } else {
                labelled(ui, crate::i18n::tr("Distance between copies"), theme::LABEL_AUTO, &mut f.distance, theme::FIELD_FORM, unit);
                ui.checkbox(&mut f.even, crate::i18n::tr("Force even spacing"));
            }
            ui.checkbox(&mut f.align, crate::i18n::tr("Turn them to follow the line"));
            ui.checkbox(&mut f.new_layer, crate::i18n::tr("Create copies on new layer"));
            ui.checkbox(&mut f.reverse, crate::i18n::tr("Start from the other end"));
        });
    }

    /// Which sheet nesting fills.
    fn nest_where(&mut self, ui: &mut Ui, f: &mut XformForm) {
        ui.horizontal_wrapped(|ui| {
            ui.label(crate::i18n::tr("Nest on"));
            let before = f.nest.sheet;
            let says = |app: &App, s: OnSheet| match s {
                OnSheet::Number(k) if k < app.work.doc.sheets().count() && k != app.work.doc.active_sheet as usize => {
                    app.work.doc.sheets().name(k)
                }
                OnSheet::New => crate::i18n::tr("A new sheet").to_string(),
                _ => crate::i18n::tr("This sheet").to_string(),
            };
            egui::ComboBox::from_id_salt("nest-sheet").selected_text(says(self, f.nest.sheet)).width(130.0).show_ui(ui, |ui| {
                ui.selectable_value(&mut f.nest.sheet, OnSheet::Shown, says(self, OnSheet::Shown));
                for k in (0..self.work.doc.sheets().count()).filter(|k| *k != self.work.doc.active_sheet as usize) {
                    ui.selectable_value(&mut f.nest.sheet, OnSheet::Number(k), says(self, OnSheet::Number(k)));
                }
                ui.selectable_value(&mut f.nest.sheet, OnSheet::New, says(self, OnSheet::New));
            });
            // Another sheet may well hold something.
            if f.nest.sheet != before && matches!(f.nest.sheet, OnSheet::Number(_)) {
                f.nest.around = true;
            }
        });
        ui.checkbox(&mut f.nest.around, crate::i18n::tr("Keep clear of what is on it already"));
    }

    /// The settings of Xform::Nest.
    pub(super) fn xform_nest(&mut self, ui: &mut Ui, f: &mut XformForm, unit: &'static str, apply_label: &mut Option<&'static str>) {
        *apply_label = Some(crate::i18n::tr("Nest"));
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::Tools, crate::i18n::tr("Gaps around the parts"));
            labelled(ui, crate::i18n::tr("Tool Dia. (D)"), theme::LABEL_NEST_ROWS, &mut f.tool_dia, theme::FIELD_FORM, unit);
            labelled(ui, crate::i18n::tr("Clearance"), theme::LABEL_NEST_ROWS, &mut f.clearance, theme::FIELD_FORM, unit);
            labelled(ui, crate::i18n::tr("Border Gap"), theme::LABEL_NEST_ROWS, &mut f.border, theme::FIELD_FORM, unit);
            self.nest_on_sheet_fields(ui, f);
            icon_caps(ui, Icon::Nest, crate::i18n::tr("Packing"));
            self.nest_copies_box(ui);
            self.nest_fill_tick(ui);
            self.nest_packing_ticks(ui, f);
            self.nest_found_legend(ui);
            // None of these goes below 0.
            for v in [&mut f.tool_dia, &mut f.clearance, &mut f.border, &mut f.nest_step] {
                *v = crate::ui::drawing::nesting::nest_value(*v);
            }
        });
    }

    /// Where on the sheet nesting goes: which sheet, from which corner, along which side, and whether parts may turn.
    fn nest_on_sheet_fields(&mut self, ui: &mut Ui, f: &mut XformForm) {
        icon_caps(ui, Icon::JobSetup, crate::i18n::tr("On the sheet"));
        ui.add_enabled_ui(!f.into_boundary, |ui| self.nest_where(ui, f));
        ui.horizontal(|ui| {
            ui.label(crate::i18n::tr("Nest from"));
            ui.add_space(14.0);
            anchor_grid_with(ui, &mut f.anchor, crate::i18n::tr("Nest from"), false);
            if f.anchor == Datum::Centre {
                f.anchor = Datum::BottomLeft;
            }
        });
        if let Some(k) = pictured_pills(
            ui,
            &[(Some(Pic::NestAlongX), crate::i18n::tr("Along X")), (Some(Pic::NestAlongY), crate::i18n::tr("Along Y"))],
            if f.along_x { 0 } else { 1 },
        ) {
            f.along_x = k == 0;
        }
        ui.checkbox(&mut f.nest_turn, crate::i18n::tr("Allow rotation"));
        ui.add_enabled_ui(f.nest_turn, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(20.0);
                ui.label(crate::i18n::tr("Angle step"));
                crate::ui::number(ui, &mut f.nest_step, 44.0);
                ui.label("°");
            });
        });
    }

    /// How many copies of the selected parts nesting makes.
    fn nest_copies_box(&mut self, ui: &mut Ui) {
        // Copies of the chosen parts, kept with each shape.
        // The box shows each chosen shape's count, 1 when it
        // has none; the box shows it when they all agree and stays empty when they don't.
        let first = self.work.selection.shapes.first().copied();
        let counts: Vec<u16> =
            self.work.selection.shapes.iter().map(|id| self.work.doc.nest_copies.get(id).copied().unwrap_or(1)).collect();
        let agreed = counts.windows(2).all(|w| w[0] == w[1]);
        let shown = counts.first().copied().unwrap_or(1);
        let mut text = if agreed { shown.to_string() } else { String::new() };
        let before = text.clone();
        ui.add_enabled_ui(first.is_some(), |ui| {
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Copies of the selected parts"));
                ui.add(egui::TextEdit::singleline(&mut text).desired_width(44.0).hint_text(if agreed { "" } else { "–" }));
            });
        });
        let wanted = if text != before { crate::ui::typed_value(&text).map(|v| v.round().clamp(1.0, 999.0) as u16) } else { None };
        if let (Some(copies), Some(_)) = (wanted, first) {
            for id in self.work.selection.shapes.clone() {
                if copies > 1 {
                    self.work.doc.nest_copies.insert(id, copies);
                } else {
                    self.work.doc.nest_copies.remove(&id);
                }
            }
            self.work.dirty = true;
        }
    }

    /// Whether the selected parts fill the room left on the sheet.
    fn nest_fill_tick(&mut self, ui: &mut Ui) {
        let first = self.work.selection.shapes.first().copied();
        // Ticked when every chosen shape fills the room left.
        let mut fills = first.is_some() && self.work.selection.shapes.iter().all(|id| self.work.doc.nest_fill.contains(id));
        let tick = ui
            .add_enabled(first.is_some(), egui::Checkbox::new(&mut fills, crate::i18n::tr("Fill the room left with the selected parts")))
            .on_hover_text(crate::i18n::tr(
                "Choose the parts to copy and tick this, then choose them all and nest: the others are laid out first. Asked for once.",
            ));
        if tick.changed() {
            for id in &self.work.selection.shapes {
                if fills {
                    self.work.doc.nest_fill.insert(*id);
                } else {
                    self.work.doc.nest_fill.remove(id);
                }
            }
            self.work.dirty = true;
        }
    }

    /// How the parts are packed: what goes along, part in part, by true shape, in an outline.
    fn nest_packing_ticks(&mut self, ui: &mut Ui, f: &mut XformForm) {
        if self.work.doc.job.two_sided || !self.work.doc.components.is_empty() {
            ui.checkbox(&mut f.nest.along, crate::i18n::tr("3D shapes and the other face go along"))
                .on_hover_text(crate::i18n::tr("The 3D shapes over a part, and what is drawn on its other face, move with it."));
        }
        ui.checkbox(&mut f.part_in_part, crate::i18n::tr("Part in part"))
            .on_hover_text(crate::i18n::tr("Small parts go in the holes of bigger ones."));
        ui.checkbox(&mut f.by_shape, crate::i18n::tr("Nest by true shape"))
            .on_hover_text(crate::i18n::tr("Parts fit together by their real outline, not their box. Slower."));
        ui.add_enabled_ui(f.by_shape, |ui| {
            ui.checkbox(&mut f.nest_mirror, crate::i18n::tr("Mirror parts to find best fit"));
        });
        ui.checkbox(&mut f.into_boundary, crate::i18n::tr("Last vector is nest boundary"))
            .on_hover_text(crate::i18n::tr("Select the parts, then the closed outline to nest them in, last."));
        note(ui, crate::i18n::tr("Parts are packed in rows by their outer box. Those that don't fit go on new sheets."));
    }

    /// How many parts and holes nesting would lay out, and how many shapes it leaves where they are.
    fn nest_found_legend(&mut self, ui: &mut Ui) {
        let found = self.nest_parts();
        ui.horizontal_wrapped(|ui| {
            let dot = |ui: &mut Ui, colour: egui::Color32| {
                let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                ui.painter().circle_stroke(r.center(), 4.0, egui::Stroke::new(2.0, colour));
            };
            dot(ui, theme::ACCENT);
            ui.label(tf!("Parts: {}", found.parts));
            dot(ui, theme::NEST_HOLE);
            ui.label(tf!("Holes: {}", found.holes.len()));
        });
        if found.left_out > 0 {
            note(ui, &tf!("Left where they are, having no closed outline: {}", found.left_out));
        }
    }
}

/// The spacing of copies in a grid, the same in Copies in a grid and Copy with variables: the space
/// (or the step) between copies across and up, then, apart, the optional stagger, each row moved
/// across and each column moved up, each field saying what it does.
pub(crate) fn grid_spacing_fields(ui: &mut Ui, use_offset: bool, dx: &mut f64, dy: &mut f64, shift: &mut [f64; 2], unit: &str) {
    ui.label(
        RichText::new(if use_offset { crate::i18n::tr("From one copy to the next") } else { crate::i18n::tr("Space between two copies") })
            .size(12.0)
            .color(theme::MUTED()),
    );
    labelled(ui, crate::i18n::tr("Across (X)"), theme::LABEL_COPY_SHIFT, dx, theme::FIELD_FORM, unit);
    labelled(ui, crate::i18n::tr("Up (Y)"), theme::LABEL_COPY_SHIFT, dy, theme::FIELD_FORM, unit);
    ui.label(RichText::new(crate::i18n::tr("Staggered, if wanted")).size(12.0).color(theme::MUTED()));
    labelled(ui, crate::i18n::tr("Each row, across (X)"), theme::LABEL_COPY_SHIFT, &mut shift[0], theme::FIELD_FORM, unit);
    labelled(ui, crate::i18n::tr("Each column, up (Y)"), theme::LABEL_COPY_SHIFT, &mut shift[1], theme::FIELD_FORM, unit);
}
