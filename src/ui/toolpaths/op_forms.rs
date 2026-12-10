//! The toolpath operation form: its tabs for shapes, depths, tool and the footer, and the cards they share.

use crate::cam::toolpath::{self, Op, OpKind, ProfilePass, Tool};
use crate::model3d::relief::ToolKind;
use crate::ui::app::*;
use crate::ui::drawing::types::Class;
use crate::ui::icons::Icon;
use crate::ui::panels::note;
use crate::ui::theme;
use crate::ui::toolpaths::allowance::allowance_box;
use crate::ui::toolpaths::op_cards::{
    drill_cards, engrave_cards, flute_cards, model_cards, moulding_cards, op_icon, rate_fields, texture_cards, thread_cards,
};
use crate::ui::{bold, card, icon_button, labelled, labelled_formula, primary, wide};
use egui::{vec2, RichText, Sense, TextEdit, Ui};

impl App {
    /// The shapes the toolpath will cut, picked without leaving it: in the Machining workspace the
    /// drawing tab, with its "select similar" and "several shapes" tools, is out of sight. How
    /// many are picked; one button takes the look-alikes of those picked; and the groups of
    /// shapes alike on the sheet, each a line to pick (Shift or Ctrl adds or takes it away).
    fn op_shapes(&mut self, ui: &mut Ui, unit: &str) {
        let open_id = egui::Id::unique("op_shape_groups_open");
        let mut open = ui.ctx().data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
        card(ui, |ui| {
            // One line: how many are picked, the look-alikes, and the groups of shapes alike.
            ui.horizontal(|ui| {
                crate::ui::icon_caps(ui, Icon::Select, crate::i18n::tr("Shapes to cut"));
                ui.label(RichText::new(tf!("{} shapes picked", self.selected.len())).color(theme::MUTED()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let some = !self.selected.is_empty();
                    if icon_button(ui, Icon::Bulk, crate::i18n::tr("Pick by groups of shapes alike"), true, open).clicked() {
                        open = !open;
                    }
                    if icon_button(ui, Icon::Similar, crate::i18n::tr("Select similar shapes"), some, false).clicked() {
                        let tol = self.default_similar_tolerance();
                        self.select_similar(tol);
                    }
                });
            });
            if !open {
                return;
            }
            note(ui, crate::i18n::tr("Click a line to pick its shapes; with Shift or Ctrl, to add or take them away."));
            let groups = self.similar_groups(self.default_similar_tolerance(), false);
            if groups.is_empty() {
                note(ui, crate::i18n::tr("Nothing drawn yet."));
            }
            let adding = ui.input(|i| i.modifiers.shift || i.modifiers.command);
            egui::ScrollArea::vertical().max_height(160.0).id_salt("op_shape_groups_list").show(ui, |ui| {
                for g in &groups {
                    let all = g.ids.iter().all(|id| self.selected.contains(id));
                    let text = format!("{} x  {}", g.ids.len(), g.class.describe(unit));
                    let icon = match g.class {
                        Class::Circle { .. } => Icon::Circle,
                        Class::Rectangle { .. } => Icon::Rect,
                        Class::Other { .. } => Icon::Curve,
                    };
                    let picked = ui
                        .horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                            crate::ui::icons::paint(ui.painter(), r, icon, true);
                            ui.selectable_label(all, text).clicked()
                        })
                        .inner;
                    if picked {
                        if !adding {
                            self.selected = g.ids.clone();
                        } else if all {
                            self.selected.retain(|id| !g.ids.contains(id));
                        } else {
                            for id in &g.ids {
                                if !self.selected.contains(id) {
                                    self.selected.push(*id);
                                }
                            }
                        }
                    }
                }
            });
        });
        ui.ctx().data_mut(|d| d.insert_temp(open_id, open));
    }

    pub(super) fn op_form(&mut self, ui: &mut Ui, mut op: Op, editing: Option<usize>, mut tab: usize, mut error: Option<String>) {
        let full = ui.available_rect_before_wrap();
        let unit = self.doc.job.unit();
        if let Some((target, mut tool)) = self.tool_list.picked.take() {
            // The tool's own rates for the material being cut, when it has some.
            if let Some(m) = self.doc.cut_material.as_deref().and_then(crate::cam::rates::Material::from_key) {
                crate::cam::rates::use_for(&mut tool, m, self.machine_in_use().map(|x| x.name.as_str()));
            }
            let tool = tool.in_units(self.doc.job.units == Units::Mm);
            if target == 0 {
                if op.stepover > 0.0 {
                    op.stepover = (tool.dia * tool.stepover).max(1e-4);
                }
                op.tool = tool;
            } else if target == 2 {
                // Another, smaller clearing tool: the list stays largest first.
                op.more_clearance.push(tool);
                op.more_clearance.sort_by(|a, b| b.dia.total_cmp(&a.dia));
            } else {
                op.clearance_tool = Some(tool);
            }
        }
        let mut action = 0;
        let bar_height = if error.is_some() { 76.0 } else { 44.0 };
        let (form, bar) = full.split_top_bottom_at_y(full.bottom() - bar_height);
        ui.scope_builder(egui::UiBuilder::new().max_rect(form), |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                egui::Frame::new().inner_margin(egui::Margin { left: 14, right: 14, top: 6, bottom: 6 }).show(ui, |ui| {
                    ui.set_width(full.width() - 30.0);
                    ui.spacing_mut().item_spacing.y = 6.0;
                    // Burin's own head: what kind of cut, small, then its name as the title.
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(34.0, 34.0), egui::Sense::hover());
                        crate::ui::icons::paint(ui.painter(), r, op_icon(op.kind), true);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            crate::ui::small_caps(ui, op.kind.title());
                            ui.add(
                                TextEdit::singleline(&mut op.name)
                                    .font(egui::FontId::proportional(15.0))
                                    .desired_width(f32::INFINITY)
                                    .hint_text(crate::i18n::tr("Name")),
                            );
                        });
                    });
                    if !matches!(op.kind, OpKind::Rough3D | OpKind::Finish3D) {
                        self.op_shapes(ui, unit);
                    }
                    self.op_depths(ui, &mut op, unit);
                    self.op_tool(ui, &mut op, unit);
                    match op.kind {
                        OpKind::Profile => self.profile_cards(ui, &mut op, unit, &mut tab),
                        OpKind::Pocket => self.pocket_cards(ui, &mut op, unit),
                        OpKind::Drill => drill_cards(ui, &mut op, unit),
                        OpKind::Engrave => engrave_cards(ui, &mut op, unit),
                        OpKind::VCarve => self.vcarve_cards(ui, &mut op, unit),
                        OpKind::Prism => {
                            card(ui, |ui| {
                                ui.horizontal(|ui| {
                                    bold(ui, crate::i18n::tr("Cut"));
                                    ui.radio_value(&mut op.climb, true, crate::i18n::tr("Climb"));
                                    ui.radio_value(&mut op.climb, false, crate::i18n::tr("Conventional"));
                                });
                            });
                        }
                        OpKind::Texture => texture_cards(ui, &mut op, unit),
                        OpKind::Moulding => moulding_cards(ui, &mut op, unit),
                        OpKind::Flute => flute_cards(ui, &mut op),
                        OpKind::Thread => thread_cards(ui, &mut op, unit),
                        OpKind::Photo => self.photo_cards(ui, &mut op, unit),
                        OpKind::Chamfer => {
                            card(ui, |ui| {
                                crate::ui::icon_caps(ui, Icon::Rotate, crate::i18n::tr("Direction"));
                                if let Some(k) = crate::ui::pictured_pills(
                                    ui,
                                    &[
                                        (Some(crate::ui::Pic::Climb), crate::i18n::tr("Climb")),
                                        (Some(crate::ui::Pic::Conventional), crate::i18n::tr("Conventional")),
                                    ],
                                    if op.climb { 0 } else { 1 },
                                ) {
                                    op.climb = k == 0;
                                    op.chamfer_direction = true;
                                }
                                crate::ui::explain_direction(ui, op.climb);
                                if !op.chamfer_direction {
                                    ui.label(
                                        RichText::new(crate::i18n::tr(
                                            "For now it goes the way each line was drawn, as in the job file it came from.",
                                        ))
                                        .size(11.5)
                                        .color(theme::MUTED()),
                                    );
                                }
                            });
                        }
                        OpKind::Rough3D => {
                            // As in finishing: each only where the larger ones before it couldn't reach.
                            self.clearance_card(ui, &mut op, crate::i18n::tr("Larger tools rough first"), true);
                            model_cards(ui, &mut op, unit);
                        }
                        OpKind::Finish3D => {
                            // Larger tools first, the toolpath's own tool only where they couldn't reach.
                            self.clearance_card(ui, &mut op, crate::i18n::tr("Larger tools finish first"), true);
                            model_cards(ui, &mut op, unit);
                        }
                    }
                    if matches!(op.kind, OpKind::Pocket | OpKind::Drill | OpKind::VCarve | OpKind::Prism) {
                        card(ui, |ui| {
                            let mut by_selection = op.order == toolpath::Order::AsDrawn;
                            if ui.checkbox(&mut by_selection, crate::i18n::tr("Cut in the order the shapes were picked")).changed() {
                                op.order = if by_selection { toolpath::Order::AsDrawn } else { toolpath::Order::Nearest };
                            }
                        });
                    }
                    self.op_footer(ui, &mut op, unit);
                });
            });
        });
        // Always in view, however long the form above it.
        ui.scope_builder(egui::UiBuilder::new().max_rect(bar), |ui| {
            ui.painter().hline(bar.x_range(), bar.top(), egui::Stroke::new(1.0, theme::LINE()));
            egui::Frame::new().inner_margin(egui::Margin { left: 14, right: 14, top: 8, bottom: 8 }).show(ui, |ui| {
                ui.set_width(bar.width() - 30.0);
                if let Some(e) = &error {
                    ui.colored_label(theme::ERROR, e);
                }
                ui.horizontal(|ui| {
                    if primary(ui, crate::i18n::tr("Calculate"), 92.0).clicked() {
                        action = 1;
                    }
                    ui.add_space((ui.available_width() - 80.0).max(0.0));
                    if wide(ui, crate::i18n::tr("Close"), 74.0).clicked() {
                        action = 2;
                    }
                });
            });
        });
        if matches!(self.right, RightMode::Op { .. }) {
            error = if action == 0 { error } else { None };
            self.right = RightMode::Op { op: Box::new(op), editing, tab, error };
        }
        match action {
            1 => self.confirm_depth_then_calculate(),
            2 => self.right = RightMode::List,
            _ => {}
        }
    }

    fn op_depths(&mut self, ui: &mut Ui, op: &mut Op, unit: &str) {
        match op.kind {
            OpKind::Profile | OpKind::Pocket | OpKind::Drill | OpKind::Thread | OpKind::Photo => {
                // From where to where, on one line.
                card(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    crate::ui::icon_caps(ui, Icon::Measure, crate::i18n::tr("Depth"));
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.label(crate::i18n::tr("from"));
                        crate::ui::number_formula(ui, &mut op.start_depth, &mut op.formulas.start_depth, 46.0);
                        ui.label(crate::i18n::tr("down to"));
                        crate::ui::number_formula(ui, &mut op.cut_depth, &mut op.formulas.cut_depth, 46.0);
                        ui.label(unit);
                    });
                });
            }
            OpKind::VCarve => {
                card(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    crate::ui::icon_caps(ui, Icon::Measure, crate::i18n::tr("Depth"));
                    labelled_formula(
                        ui,
                        crate::i18n::tr("Start depth"),
                        theme::LABEL_DEPTH_ROWS,
                        &mut op.start_depth,
                        &mut op.formulas.start_depth,
                        theme::FIELD_TOOLPATH,
                        unit,
                    );
                    let mut flat = op.flat_depth > 0.0;
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut flat, crate::i18n::tr("Flat depth")).changed() {
                            op.flat_depth = if flat { self.doc.job.thickness * 0.2 } else { 0.0 };
                            op.formulas.flat_depth.clear();
                            if !flat {
                                op.clearance_tool = None;
                            }
                        }
                        ui.add_space(theme::GAP_GROUP);
                        ui.add_enabled_ui(flat, |ui| {
                            if flat {
                                crate::ui::number_formula(ui, &mut op.flat_depth, &mut op.formulas.flat_depth, 50.0);
                            } else {
                                ui.label(RichText::new(crate::i18n::tr("None")).color(theme::FAINT()));
                            }
                            ui.label(unit);
                        });
                    });
                });
            }
            OpKind::Prism => {
                card(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    crate::ui::icon_caps(ui, Icon::Measure, crate::i18n::tr("Depth"));
                    labelled_formula(
                        ui,
                        crate::i18n::tr("Start depth"),
                        theme::LABEL_DEPTH_ROWS,
                        &mut op.start_depth,
                        &mut op.formulas.start_depth,
                        theme::FIELD_TOOLPATH,
                        unit,
                    );
                    labelled_formula(
                        ui,
                        crate::i18n::tr("Prism Depth"),
                        theme::LABEL_DEPTH_ROWS,
                        &mut op.cut_depth,
                        &mut op.formulas.cut_depth,
                        theme::FIELD_TOOLPATH,
                        unit,
                    );
                    ui.vertical_centered(|ui| {
                        if wide(ui, crate::i18n::tr("Set Depth for Full Prism"), 170.0).clicked() {
                            let half = (op.tool.angle.to_radians() / 2.0).tan().max(1e-3);
                            let widest = toolpath::widest_inside(&self.selected_paths());
                            if widest > 0.0 {
                                op.cut_depth = widest / half;
                            } else {
                                self.status = crate::i18n::tr("Select the closed shapes first.").into();
                            }
                        }
                    });
                });
            }
            OpKind::Texture => {
                card(ui, |ui| {
                    labelled_formula(
                        ui,
                        crate::i18n::tr("Start Depth"),
                        theme::LABEL_TEXTURE_ROWS,
                        &mut op.start_depth,
                        &mut op.formulas.start_depth,
                        theme::FIELD_FORM_WIDE,
                        unit,
                    );
                });
            }
            OpKind::Flute => {
                card(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    crate::ui::icon_caps(ui, Icon::Measure, crate::i18n::tr("Depth"));
                    labelled_formula(
                        ui,
                        crate::i18n::tr("Start depth"),
                        theme::LABEL_DEPTH_ROWS,
                        &mut op.start_depth,
                        &mut op.formulas.start_depth,
                        theme::FIELD_TOOLPATH,
                        unit,
                    );
                    labelled_formula(
                        ui,
                        crate::i18n::tr("Flute depth"),
                        theme::LABEL_DEPTH_ROWS,
                        &mut op.cut_depth,
                        &mut op.formulas.cut_depth,
                        theme::FIELD_TOOLPATH,
                        unit,
                    );
                });
            }
            OpKind::Chamfer => {
                card(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    bold(ui, crate::i18n::tr("Chamfer"));
                    labelled_formula(
                        ui,
                        crate::i18n::tr("Start depth"),
                        theme::LABEL_DEPTH_ROWS,
                        &mut op.start_depth,
                        &mut op.formulas.start_depth,
                        theme::FIELD_TOOLPATH,
                        unit,
                    );
                    labelled(
                        ui,
                        crate::i18n::tr("Chamfer width"),
                        theme::LABEL_DEPTH_ROWS,
                        &mut op.chamfer_width,
                        theme::FIELD_TOOLPATH,
                        unit,
                    );
                    note(ui, &tf!("Cut depth: {} {unit}", toolpath::trim(toolpath::chamfer_depth(op))));
                    note(ui, crate::i18n::tr("The tip of the V-bit follows the line."));
                });
            }
            _ => {}
        }
    }

    fn op_tool(&mut self, ui: &mut Ui, op: &mut Op, unit: &str) {
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            let (select, edit) = tool_card(ui, &op.tool);
            // The machine in use says when this tool's rates are past it, as the checks will.
            if let Some(m) = self.machine_in_use() {
                for said in crate::ui::toolpaths::machines::tool_fits(m, &op.tool) {
                    ui.label(RichText::new(said).size(11.5).color(theme::WARNING));
                }
            }
            if select {
                self.open_tool_list(Some(0));
            }
            if edit {
                self.tp_list.edit_passes = !self.tp_list.edit_passes;
            }
            if matches!(op.kind, OpKind::Profile | OpKind::Pocket | OpKind::Rough3D) {
                let passes = toolpath::pass_list(op).len();
                ui.horizontal_wrapped(|ui| {
                    let said = if op.kind == OpKind::Rough3D {
                        crate::i18n::tr("Passes chosen as it goes").to_string()
                    } else if passes == 1 {
                        crate::i18n::tr("In one pass").to_string()
                    } else {
                        tf!("In {passes} passes")
                    };
                    ui.label(RichText::new(said).color(theme::MUTED()));
                    if crate::ui::worded_button(ui, true, Icon::TpRough, crate::i18n::tr("Change passes...")).clicked() {
                        self.open_passes(op);
                    }
                });
            }
            if self.tp_list.edit_passes {
                ui.separator();
                labelled(ui, crate::i18n::tr("Pass depth"), theme::LABEL_TOOL_ROWS, &mut op.tool.pass_depth, theme::FIELD_TOOLPATH, unit);
                labelled(ui, crate::i18n::tr("Diameter"), theme::LABEL_TOOL_ROWS, &mut op.tool.dia, theme::FIELD_TOOLPATH, unit);
                if matches!(op.tool.kind, ToolKind::VBit | ToolKind::Engraving) {
                    labelled(
                        ui,
                        crate::i18n::tr("Angle"),
                        theme::LABEL_TOOL_ROWS,
                        &mut op.tool.angle,
                        theme::FIELD_TOOLPATH,
                        crate::i18n::tr("degrees"),
                    );
                }
                let mut percent = op.tool.stepover * 100.0;
                if labelled(ui, crate::i18n::tr("Stepover"), theme::LABEL_TOOL_ROWS, &mut percent, theme::FIELD_TOOLPATH, "%") {
                    op.tool.stepover = (percent / 100.0).clamp(0.01, 1.0);
                }
                rate_fields(ui, &mut op.tool, unit, theme::LABEL_TOOL_ROWS, theme::FIELD_TOOLPATH);
                labelled(
                    ui,
                    crate::i18n::tr("Spindle"),
                    theme::LABEL_TOOL_ROWS,
                    &mut op.tool.rpm,
                    theme::FIELD_TOOLPATH,
                    crate::i18n::tr("rpm"),
                );
            }
            if op.kind == OpKind::Engrave {
                ui.separator();
                labelled_formula(
                    ui,
                    crate::i18n::tr("Depth / Pressure"),
                    theme::LABEL_DEPTH_PRESSURE,
                    &mut op.cut_depth,
                    &mut op.formulas.cut_depth,
                    theme::FIELD_TOOLPATH,
                    unit,
                );
            }
        });
    }

    /// The larger tool used to clear a pocket or the flats of a V-carve.
    fn clearance_card(&mut self, ui: &mut Ui, op: &mut Op, title: &str, enabled: bool) {
        card(ui, |ui| {
            ui.add_enabled_ui(enabled, |ui| {
                let mut on = op.clearance_tool.is_some();
                if ui.checkbox(&mut on, title).changed() {
                    if on {
                        self.open_tool_list(Some(1));
                    } else {
                        op.clearance_tool = None;
                    }
                }
                let Some(first) = op.clearance_tool.clone() else { return };
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(first.label()).strong());
                    if ui.small_button(crate::i18n::tr("Change...")).clicked() {
                        self.open_tool_list(Some(1));
                    }
                });
                // Smaller ones after it, each only where the one before couldn't reach.
                let chain = op.clearing_chain();
                let mut gone = None;
                for (k, t) in op.more_clearance.iter().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(tf!("then {}", t.label())).strong());
                        if crate::ui::icon_button_saying(
                            ui,
                            Icon::Trash,
                            crate::i18n::tr("Take this tool out"),
                            crate::i18n::tr("Take this tool out"),
                            true,
                            false,
                        )
                        .clicked()
                        {
                            gone = Some(k);
                        }
                    });
                    if !chain.iter().any(|c| c.same_cutter(t)) {
                        let wording = crate::i18n::tr(
                            "Not used: it has to be smaller than the one before and bigger \
                            than the toolpath's own tool.",
                        );
                        ui.label(RichText::new(wording).size(11.5).color(theme::WARNING));
                    }
                }
                if let Some(k) = gone {
                    op.more_clearance.remove(k);
                }
                let tooltip = crate::i18n::tr(
                    "Each smaller tool clears only where the one before it couldn't reach: \
                    corners and narrow parts. The toolpath's own tool comes last.",
                );
                if crate::ui::worded_button(ui, true, Icon::Tools, crate::i18n::tr("Add a smaller one...")).on_hover_text(tooltip).clicked()
                {
                    self.open_tool_list(Some(2));
                }
            });
        });
    }

    fn pocket_cards(&mut self, ui: &mut Ui, op: &mut Op, unit: &str) {
        if self.show_advanced {
            self.clearance_card(ui, op, crate::i18n::tr("A bigger cutter clears first"), true);
        }
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            crate::ui::icon_caps(ui, Icon::TpPocket, crate::i18n::tr("Clearing"));
            let way = if op.adaptive {
                2
            } else if op.raster {
                1
            } else {
                0
            };
            if let Some(k) = crate::ui::pictured_pills(
                ui,
                &[
                    (Some(crate::ui::Pic::ClearOffset), crate::i18n::tr("Offset")),
                    (Some(crate::ui::Pic::ClearRaster), crate::i18n::tr("Raster")),
                    (Some(crate::ui::Pic::ClearAdaptive), crate::i18n::tr("Adaptive")),
                ],
                way,
            ) {
                op.raster = k == 1;
                op.adaptive = k == 2;
            }
            crate::ui::explain(
                ui,
                [crate::ui::Pic::ClearOffset, crate::ui::Pic::ClearRaster, crate::ui::Pic::ClearAdaptive][if op.adaptive {
                    2
                } else if op.raster {
                    1
                } else {
                    0
                }],
                if op.adaptive {
                    crate::i18n::tr(
                        "The cutter never bites more than its stepover: gentler on small cutters. Taken from other CAM programs.",
                    )
                } else if op.raster {
                    crate::i18n::tr("Back and forth in straight rows.")
                } else {
                    crate::i18n::tr("Rings that follow the shape, from the middle out.")
                },
            );
            crate::ui::icon_caps(ui, Icon::Rotate, crate::i18n::tr("Direction"));
            if let Some(k) = crate::ui::pictured_pills(
                ui,
                &[
                    (Some(crate::ui::Pic::Climb), crate::i18n::tr("Climb")),
                    (Some(crate::ui::Pic::Conventional), crate::i18n::tr("Conventional")),
                ],
                if op.climb { 0 } else { 1 },
            ) {
                op.climb = k == 0;
            }
            crate::ui::explain_direction(ui, op.climb);
            if op.raster {
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Rows at"));
                    crate::ui::number(ui, &mut op.raster_angle, 44.0);
                    ui.label("°");
                });
                ui.checkbox(&mut op.raster_second, crate::i18n::tr("Second raster at 90°"));
                ui.label(RichText::new(crate::i18n::tr("Round the wall")).size(12.0).color(theme::MUTED()));
                let pass = match op.profile_pass {
                    ProfilePass::First => 0,
                    ProfilePass::Last => 1,
                    ProfilePass::None => 2,
                };
                if let Some(k) = crate::ui::pictured_pills(
                    ui,
                    &[
                        (Some(crate::ui::Pic::WallFirst), crate::i18n::tr("before")),
                        (Some(crate::ui::Pic::WallLast), crate::i18n::tr("after")),
                        (Some(crate::ui::Pic::WallNever), crate::i18n::tr("never")),
                    ],
                    pass,
                ) {
                    op.profile_pass = [ProfilePass::First, ProfilePass::Last, ProfilePass::None][k];
                }
                if op.profile_pass != ProfilePass::None {
                    labelled(
                        ui,
                        crate::i18n::tr("Rows stop short by"),
                        theme::LABEL_AUTO,
                        &mut op.raster_allowance,
                        theme::FIELD_OPTION,
                        unit,
                    );
                }
            }
            allowance_box(ui, &mut op.allowance, &mut op.formulas.allowance, crate::ui::AllowanceOn::Pocket, unit);
            ui.checkbox(&mut op.ramp, crate::i18n::tr("Ramp down instead of plunging"));
            let tooltip = crate::i18n::tr(
                "When the way to the next depth's start runs through what was just cleared, \
                the tool goes across at that depth and down, instead of lifting: fewer lifts, a shorter time.",
            );
            ui.checkbox(&mut op.fewer_lifts, crate::i18n::tr("Stay down from one depth to the next")).on_hover_text(tooltip);
            if op.ramp {
                labelled(ui, crate::i18n::tr("over"), theme::LABEL_AUTO, &mut op.ramp_distance, theme::FIELD_OPTION, unit);
            }
        });
    }

    fn vcarve_cards(&mut self, ui: &mut Ui, op: &mut Op, unit: &str) {
        let flat = op.flat_depth > 0.0;
        self.clearance_card(ui, op, crate::i18n::tr("A flat cutter clears the flat bottoms"), flat);
        if flat && op.clearance_tool.is_some() {
            card(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                crate::ui::icon_caps(ui, Icon::TpVCarve, crate::i18n::tr("Clearing the flats"));
                if let Some(k) = crate::ui::pictured_pills(
                    ui,
                    &[
                        (Some(crate::ui::Pic::ClearOffset), crate::i18n::tr("Offset")),
                        (Some(crate::ui::Pic::ClearRaster), crate::i18n::tr("Raster")),
                    ],
                    usize::from(op.raster),
                ) {
                    op.raster = k == 1;
                }
                if op.raster {
                    ui.horizontal(|ui| {
                        ui.label(crate::i18n::tr("Rows at"));
                        crate::ui::number(ui, &mut op.raster_angle, 44.0);
                        ui.label("°");
                    });
                }
                // Every clearing tool, largest to smallest, comes down this way.
                ui.checkbox(&mut op.ramp, crate::i18n::tr("Ramp down instead of plunging"));
                if op.ramp {
                    labelled(ui, crate::i18n::tr("over"), theme::LABEL_AUTO, &mut op.ramp_distance, theme::FIELD_OPTION, unit);
                }
            });
        }
        if flat && op.clearance_tool.is_none() && op.tool.angle < toolpath::FLAT_TOOL_ANGLE {
            card(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                crate::ui::icon_caps(ui, Icon::TpVCarve, crate::i18n::tr("Clearing the flats"));
                let tooltip = crate::i18n::tr(
                    "Usually only one ring a radius inside is cut; F-Engrave clears the \
                    flat bottom too. Here a ring every stepover, until nothing is left. Burin's own extra.",
                );
                ui.checkbox(&mut op.clear_flat, crate::i18n::tr("Clear the whole flat with this end mill")).on_hover_text(tooltip);
            });
        }
    }

    fn op_footer(&mut self, ui: &mut Ui, op: &mut Op, unit: &str) {
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            if op.kind != OpKind::Moulding {
                ui.horizontal_wrapped(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), egui::Sense::hover());
                    crate::ui::icons::paint(ui.painter(), r, Icon::Select, true);
                    ui.label(tf!("Shapes: {} selected", self.selected.len()));
                    if crate::ui::worded_button(ui, true, Icon::Similar, crate::i18n::tr("Pick by kind..."))
                        .on_hover_text(crate::i18n::tr("Selects shapes by kind, size and layer"))
                        .clicked()
                    {
                        self.open_selector(op);
                    }
                });
            } else {
                note(ui, &tf!("Selected vectors: {}", self.selected.len()));
            }
            let is_3d = op.kind.uses_model();
            if !is_3d && op.kind != OpKind::Moulding && op.kind != OpKind::Engrave {
                if self.doc.components.is_empty() {
                    ui.add_enabled(false, egui::Checkbox::new(&mut op.project, crate::i18n::tr("Follow the 3D model's surface")))
                        .on_disabled_hover_text(crate::i18n::tr("Create a 3D shape first"));
                } else {
                    ui.checkbox(&mut op.project, crate::i18n::tr("Follow the 3D model's surface"));
                }
            }
            egui::CollapsingHeader::new(crate::i18n::tr("Notes")).id_salt("toolpath-notes").default_open(!op.notes.is_empty()).show(
                ui,
                |ui| {
                    ui.add(TextEdit::multiline(&mut op.notes).desired_width(f32::INFINITY).desired_rows(2));
                },
            );
            if matches!(op.kind, OpKind::Profile | OpKind::Pocket) {
                ui.checkbox(&mut self.show_advanced, crate::i18n::tr("Show every option"));
            }
            let m = self.doc.machine;
            ui.add(
                egui::Label::new(
                    RichText::new(tf!(
                        "Lifts to {} {unit} between cuts; starts and ends at X{:.2} Y{:.2} Z{:.2}.",
                        toolpath::trim(m.safe_z),
                        m.home[0],
                        m.home[1],
                        m.home[2]
                    ))
                    .size(11.0)
                    .color(theme::MUTED()),
                )
                .wrap(),
            );
        });
    }

    // ----- Tool list -----
}

impl App {
    /// Where the machine's X0 Y0 is on the job, and the ways of moving it.
    pub(crate) fn zero_card(&mut self, ui: &mut Ui, anchor: Datum, unit: &str) {
        card(ui, |ui| {
            bold(ui, crate::i18n::tr("X/Y Zero"));
            ui.spacing_mut().item_spacing.y = 3.0;
            note(ui, crate::i18n::tr("The machine's X0 Y0, measured from the job's bottom left corner."));
            let mut at = self.doc.job.origin();
            let changed = labelled(ui, crate::i18n::tr("Zero X"), theme::LABEL_TOOL_ROWS, &mut at[0], theme::FIELD_FORM_WIDER, unit)
                | labelled(ui, crate::i18n::tr("Zero Y"), theme::LABEL_TOOL_ROWS, &mut at[1], theme::FIELD_FORM_WIDER, unit);
            if changed {
                self.checkpoint();
                self.doc.job.set_origin(at);
            }
            ui.horizontal(|ui| {
                let spot = self.selected_bbox().map(|(lo, hi)| crate::ui::drawing::edit::anchor_point(lo, hi, anchor));
                if ui
                    .add_enabled(spot.is_some(), egui::Button::new(crate::i18n::tr("Zero to Anchor")))
                    .on_hover_text(crate::i18n::tr("Puts the zero on the selection's anchor point"))
                    .clicked()
                {
                    if let Some(spot) = spot {
                        self.checkpoint();
                        self.doc.job.set_origin(spot);
                        self.status = crate::i18n::tr("Moved the X/Y zero to the selection's anchor.").into();
                    }
                }
                if ui.button(crate::i18n::tr("Back to Corner")).clicked() {
                    self.checkpoint();
                    self.doc.job.datum = Datum::BottomLeft;
                    self.doc.job.use_offset = false;
                    self.doc.job.offset = [0.0, 0.0];
                }
            });
        });
    }
}

/// The tool in a small rounded box of its own, with buttons to change it or adjust it there.
fn tool_card(ui: &mut Ui, tool: &Tool) -> (bool, bool) {
    let mut result = (false, false);
    crate::ui::icon_caps(ui, crate::ui::icons::Icon::Tools, crate::i18n::tr("Tool"));
    egui::Frame::new().fill(theme::INPUT()).corner_radius(8).inner_margin(egui::Margin::symmetric(8, 5)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add(egui::Label::new(RichText::new(tool.label()).strong()).truncate());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            result.0 = crate::ui::worded_button(ui, true, crate::ui::icons::Icon::Tools, crate::i18n::tr("Change...")).clicked();
            result.1 = crate::ui::worded_button(ui, true, crate::ui::icons::Icon::Edit, crate::i18n::tr("Adjust")).clicked();
        });
    });
    result
}
