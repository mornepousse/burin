//! The toolpath operation form: its tabs for shapes, depths, tool and the footer, and the cards they share.

use crate::cam::toolpath::{self, Op, OpKind};
use crate::project::shapes::Class;
use crate::project::{Doc, Units};
use crate::ui::app::*;
use crate::ui::drawing::bulk;
use crate::ui::icons::Icon;
use crate::ui::panels::note;
use crate::ui::toolpaths::carve_diagrams::chamfer_diagram;
use crate::ui::toolpaths::op_cards::{
    drill_cards, engrave_cards, flute_cards, model_cards, moulding_cards, op_icon, texture_cards, thread_cards, vcarve_flat_pictures,
};
use crate::ui::toolpaths::op_forms::depths::op_depths;
use crate::ui::{card, icon_button, primary, theme, wide};
use egui::{vec2, RichText, Sense, TextEdit, Ui};

mod clearing;
mod depths;
mod tool;
pub(in crate::ui) mod zero;

/// In less room than this, in points, the line of the shapes to cut takes two.
const ONE_LINE_OF_SHAPES: f32 = 268.0;

impl Machining {
    /// The tool just picked in the tool list goes where it was asked for: the toolpath's own tool,
    /// its clearing tool, or one more smaller clearing tool.
    fn take_picked_tool(&mut self, doc: &Doc, op: &mut Op) {
        if let Some((target, mut tool)) = self.tool_list.picked.take() {
            // The tool's own rates for the material being cut, when it has some.
            if let Some(m) = doc.cut_material.as_deref().and_then(crate::cam::rates::Material::from_key) {
                crate::cam::rates::use_for(&mut tool, m, self.machine_files.machines.in_use().map(|x| x.name.as_str()));
            }
            let tool = tool.in_units(doc.job.units == Units::Mm);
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
    }

    fn op_footer(&mut self, work: &Work, ui: &mut Ui, op: &mut Op, unit: &str) {
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            if op.kind != OpKind::Moulding {
                // How many are picked is said once, in the card of the shapes to cut.
                ui.horizontal_wrapped(|ui| {
                    if crate::ui::worded_button(ui, true, Icon::Similar, crate::i18n::tr("Pick by kind..."))
                        .on_hover_text(crate::i18n::tr("Selects shapes by kind, size and layer"))
                        .clicked()
                    {
                        self.tp_list.open_selector(&work.doc, op);
                    }
                });
            } else {
                note(ui, &tn!(work.selection.shapes.len(), "{} shape picked", "{} shapes picked", work.selection.shapes.len()));
            }
            let is_3d = op.kind.uses_model();
            if !is_3d && op.kind != OpKind::Moulding && op.kind != OpKind::Engrave {
                if work.doc.components.is_empty() {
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
            let m = work.doc.machine;
            ui.add(
                egui::Label::new(
                    RichText::new(tf!(
                        "Lifts to {} {unit} between cuts; starts and ends at X{} Y{} Z{}.",
                        work.doc.job.shown(m.safe_z()),
                        work.doc.job.shown(m.home()[0]),
                        work.doc.job.shown(m.home()[1]),
                        work.doc.job.shown(m.home()[2])
                    ))
                    .size(11.0)
                    .color(theme::MUTED()),
                )
                .wrap(),
            );
        });
    }
}

impl App {
    pub(super) fn op_form(&mut self, ui: &mut Ui, mut op: Op, editing: Option<usize>, mut tab: usize, mut error: Option<String>) {
        let full = ui.available_rect_before_wrap();
        let unit = self.work.doc.job.unit();
        self.machining.take_picked_tool(&self.work.doc, &mut op);
        let mut action = 0;
        let mut closing = false;
        let bar_height = if error.is_some() { 76.0 } else { 44.0 };
        let (form, bar) = full.split_top_bottom_at_y(full.bottom() - bar_height);
        ui.scope_builder(egui::UiBuilder::new().max_rect(form), |ui| {
            // The form ends above the bar: nothing of it is drawn under Calculate and Close.
            ui.set_clip_rect(form.intersect(ui.clip_rect()));
            egui::ScrollArea::vertical().auto_shrink(false).max_height(form.height()).show(ui, |ui| {
                egui::Frame::new().inner_margin(egui::Margin { left: 14, right: 14, top: 6, bottom: 6 }).show(ui, |ui| {
                    ui.set_width(full.width() - 30.0);
                    ui.spacing_mut().item_spacing.y = 6.0;
                    closing = op_head(ui, &mut op);
                    if !matches!(op.kind, OpKind::Rough3D | OpKind::Finish3D) {
                        op_shapes(&mut self.work, ui, unit);
                    }
                    op_depths(&mut self.work, ui, &mut op, unit);
                    self.machining.op_tool(&self.work.doc, ui, &mut op, unit);
                    self.kind_cards(ui, &mut op, unit, &mut tab);
                    picked_order_card(ui, &mut op);
                    self.machining.op_footer(&self.work, ui, &mut op, unit);
                });
            });
        });
        // Always in view, however long the form above it.
        ui.scope_builder(egui::UiBuilder::new().max_rect(bar), |ui| {
            action = op_bar(ui, bar, error.as_deref());
        });
        // The cross at the form's top closes it as Close does.
        if closing && action == 0 {
            action = 2;
        }
        if matches!(self.machining.right, RightMode::Op { .. }) {
            error = if action == 0 { error } else { None };
            self.machining.right = RightMode::Op { op: Box::new(op), editing, tab, error };
        }
        match action {
            1 => {
                let made = self.machining.confirm_depth_then_calculate(&mut self.work, &mut self.model3d);
                self.show_worked_out(made);
            }
            2 => self.machining.right = RightMode::List,
            _ => {}
        }
    }

    /// The cards that belong to the kind of cut.
    fn kind_cards(&mut self, ui: &mut Ui, op: &mut Op, unit: &str, tab: &mut usize) {
        match op.kind {
            OpKind::Profile => self.machining.profile_cards(&self.work, ui, op, unit, tab),
            OpKind::Pocket => self.machining.pocket_cards(&self.work.doc, ui, op, unit),
            OpKind::Drill => drill_cards(ui, op, unit),
            OpKind::Engrave => engrave_cards(ui, op, unit),
            OpKind::VCarve => {
                self.machining.tool_list.vcarve_cards(&self.work.doc, ui, op, unit);
                vcarve_flat_pictures(ui, op, unit);
            }
            OpKind::Prism => climb_card(ui, op),
            OpKind::Texture => texture_cards(ui, op, unit),
            OpKind::Moulding => moulding_cards(ui, op, unit),
            OpKind::Flute => flute_cards(ui, op),
            OpKind::Thread => thread_cards(ui, op, unit),
            OpKind::Photo => self.drawing.pictures.photo_cards(&mut self.work, &mut self.layout, ui, op, unit),
            OpKind::Chamfer => chamfer_direction_card(ui, op, unit),
            OpKind::Rough3D => {
                // As in finishing: each only where the larger ones before it couldn't reach.
                self.machining.tool_list.clearance_card(&self.work.doc, ui, op, crate::i18n::tr("Larger tools rough first"), true);
                model_cards(ui, op, unit);
            }
            OpKind::Finish3D => {
                // Larger tools first, the toolpath's own tool only where they couldn't reach.
                self.machining.tool_list.clearance_card(&self.work.doc, ui, op, crate::i18n::tr("Larger tools finish first"), true);
                model_cards(ui, op, unit);
            }
        }
    }
}

/// The groups of shapes alike on the sheet, each a line to pick.
fn shape_group_lines(work: &mut Work, ui: &mut Ui, unit: &str) {
    note(ui, crate::i18n::tr("Click a line to pick its shapes; with Shift or Ctrl, to add or take them away."));
    let groups = work.doc.vectors.similar_groups(work.doc.sight(), work.doc.job.similar_tolerance(), None);
    if groups.is_empty() {
        note(ui, crate::i18n::tr("Nothing drawn yet."));
    }
    let adding = ui.input(|i| i.modifiers.shift || i.modifiers.command);
    egui::ScrollArea::vertical().max_height(160.0).id_salt("op_shape_groups_list").show(ui, |ui| {
        for g in &groups {
            let all = g.ids.iter().all(|id| work.selection.shapes.contains(id));
            let text = format!("{} ×  {}", g.ids.len(), g.class.describe(unit));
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
                    work.selection.shapes.clone_from(&g.ids);
                } else if all {
                    work.selection.shapes.retain(|id| !g.ids.contains(id));
                } else {
                    for id in &g.ids {
                        if !work.selection.shapes.contains(id) {
                            work.selection.shapes.push(*id);
                        }
                    }
                }
            }
        }
    });
}

/// The head of the form: the kind of cut and the toolpath's name. Whether its cross was clicked.
fn op_head(ui: &mut Ui, op: &mut Op) -> bool {
    // Burin's own head: what kind of cut, small, then its name as the title.
    crate::ui::head_with_close(ui, |ui| {
        let (r, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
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
    })
}

/// Which way round the cutter goes, as two plain choices.
fn climb_card(ui: &mut Ui, op: &mut Op) {
    card(ui, |ui| {
        crate::ui::small_caps(ui, crate::i18n::tr_in("what the tool does", "Cut"));
        crate::ui::direction_pills(ui, &mut op.climb);
    });
}

/// Which way round a chamfer goes, once chosen.
fn chamfer_direction_card(ui: &mut Ui, op: &mut Op, unit: &str) {
    card(ui, |ui| {
        // The bevel the width and the tool make, always in view.
        crate::ui::framed_group(ui, |ui| chamfer_diagram(ui, op, unit));
        crate::ui::icon_caps(ui, Icon::Rotate, crate::i18n::tr("Direction"));
        if crate::ui::direction_pills(ui, &mut op.climb) {
            op.chamfer_direction = true;
        }
        if !op.chamfer_direction {
            ui.label(
                RichText::new(crate::i18n::tr("For now it goes the way each line was drawn, as in the job file it came from."))
                    .size(11.5)
                    .color(theme::MUTED()),
            );
        }
    });
}

/// Whether the shapes are cut in the order they were picked.
fn picked_order_card(ui: &mut Ui, op: &mut Op) {
    if matches!(op.kind, OpKind::Pocket | OpKind::Drill | OpKind::VCarve | OpKind::Prism) {
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            let mut by_selection = op.order == toolpath::Order::AsDrawn;
            if ui.checkbox(&mut by_selection, crate::i18n::tr("Cut in the order the shapes were picked")).changed() {
                op.order = if by_selection { toolpath::Order::AsDrawn } else { toolpath::Order::Nearest };
            }
            // Drawn either way: ticked, the numbers follow the picking; unticked, the nearest next.
            crate::ui::toolpaths::picked_order_diagram::picked_order_diagram(ui, op);
        });
    }
}

/// The bar under the form, always in view: what went wrong, Calculate and Close. Says which
/// was clicked: 1 for Calculate, 2 for Close.
fn op_bar(ui: &mut Ui, bar: egui::Rect, error: Option<&str>) -> i32 {
    let mut action = 0;
    ui.painter().hline(bar.x_range(), bar.top(), egui::Stroke::new(1.0, theme::LINE()));
    egui::Frame::new().inner_margin(egui::Margin { left: 14, right: 14, top: 8, bottom: 8 }).show(ui, |ui| {
        ui.set_width(bar.width() - 30.0);
        if let Some(e) = error {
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
    action
}

/// The shapes the toolpath will cut, picked without leaving it: in the Machining workspace the
/// drawing tab, with its "select similar" and "several shapes" tools, is out of sight. How
/// many are picked; one button takes the look-alikes of those picked; and the groups of
/// shapes alike on the sheet, each a line to pick (Shift or Ctrl adds or takes it away).
fn op_shapes(work: &mut Work, ui: &mut Ui, unit: &str) {
    let open_id = egui::Id::unique("op_shape_groups_open");
    let mut open = ui.ctx().data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    card(ui, |ui| {
        // One line: how many are picked, the look-alikes, and the groups of shapes alike. Two in a narrow panel.
        let narrow = ui.available_width() < ONE_LINE_OF_SHAPES;
        if narrow {
            crate::ui::icon_caps(ui, Icon::Select, crate::i18n::tr("Shapes to cut"));
        }
        ui.horizontal(|ui| {
            if !narrow {
                crate::ui::icon_caps(ui, Icon::Select, crate::i18n::tr("Shapes to cut"));
            }
            ui.label(
                RichText::new(tn!(work.selection.shapes.len(), "{} shape picked", "{} shapes picked", work.selection.shapes.len()))
                    .color(theme::MUTED()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let some = !work.selection.shapes.is_empty();
                if icon_button(ui, Icon::Bulk, crate::i18n::tr("Pick by groups of shapes alike"), true, open).clicked() {
                    open = !open;
                }
                if icon_button(ui, Icon::Similar, crate::i18n::tr("Select similar shapes"), some, false).clicked() {
                    let tol = work.doc.job.similar_tolerance();
                    bulk::select_similar(work, tol);
                }
            });
        });
        if !open {
            return;
        }
        shape_group_lines(work, ui, unit);
    });
    ui.ctx().data_mut(|d| d.insert_temp(open_id, open));
}
