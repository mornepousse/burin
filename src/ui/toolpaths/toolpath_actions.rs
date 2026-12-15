//! The actions on the toolpaths, under their list on the right panel.

use crate::cam::toolpath::{self, OpKind};
use crate::project::Doc;
use crate::ui::app::*;
use crate::ui::drawing::bitmap::PicturesState;
use crate::ui::icons::Icon;
use crate::ui::panels::note;
use crate::ui::toolpaths::toolpath_ops::{delete_toolpath, duplicate_toolpath};
use crate::ui::{icon_button, icon_row, label_widget, theme, wood_block};
use egui::{vec2, RichText, Sense, Ui};

impl Machining {
    /// One card for the material: the slab with its zero, then its size and the zero's place.
    fn material_summary(&mut self, doc: &Doc, ui: &mut Ui, width: f32) {
        // One card for the material: the slab with its zero, then its size and the zero's place.
        egui::Frame::new()
            .fill(theme::CARD())
            .stroke(egui::Stroke::new(1.0, theme::LINE()))
            .corner_radius(8.0)
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(width - 40.0);
                ui.horizontal(|ui| {
                    let (r, resp) = ui.allocate_exact_size(vec2(72.0, 50.0), Sense::click());
                    wood_block(ui.painter(), r);
                    let (job, zero) = (&doc.job, doc.job.origin());
                    let (u, v) = (((zero[0] / job.width()) as f32).clamp(0.0, 1.0), ((zero[1] / job.height()) as f32).clamp(0.0, 1.0));
                    crate::ui::zero_marker(ui.painter(), crate::ui::wood_top_point(r, u, v));
                    label_widget(&resp, crate::i18n::tr("X/Y zero"));
                    if resp.on_hover_text(crate::i18n::tr("Where the machine's X0 Y0 is. Click to change it.")).clicked() {
                        self.right = RightMode::Material(Box::new(doc.clone()));
                    }
                    ui.add_space(theme::GAP_SECTION);
                    ui.vertical(|ui| {
                        crate::ui::small_caps(ui, crate::i18n::tr("Material"));
                        let size = format!(
                            "{} \u{d7} {} \u{d7} {} {}",
                            toolpath::trim(job.width()),
                            toolpath::trim(job.height()),
                            toolpath::trim(job.thickness()),
                            job.unit()
                        );
                        ui.label(RichText::new(size).size(12.0).color(theme::TEXT()));
                        let text = format!("X0 Y0: {}, {}", toolpath::trim(zero[0]), toolpath::trim(zero[1]));
                        ui.label(RichText::new(text).size(11.0).color(theme::MUTED()));
                        if ui.button(crate::i18n::tr("Set ...")).clicked() {
                            self.right = RightMode::Material(Box::new(doc.clone()));
                        }
                    });
                });
            });
    }

    /// A button for each kind of toolpath to make, a colour per family.
    fn new_toolpath_icons(&mut self, work: &mut Work, pictures: &mut PicturesState, ui: &mut Ui) {
        icon_row(ui, |ui| {
            for (icon, tip, kind) in [
                (Icon::TpProfile, crate::i18n::tr("Profile toolpath"), OpKind::Profile),
                (Icon::TpPocket, crate::i18n::tr("Pocket toolpath"), OpKind::Pocket),
                (Icon::TpDrill, crate::i18n::tr("Drill toolpath"), OpKind::Drill),
                (Icon::TpEngrave, crate::i18n::tr("Quick engrave toolpath"), OpKind::Engrave),
                (Icon::TpVCarve, crate::i18n::tr("V-Carve toolpath"), OpKind::VCarve),
            ] {
                if icon_button(ui, icon, tip, true, false).clicked() {
                    self.start_op(work, pictures, kind);
                }
            }
        });
        // The 3D and textured cuts in amber, the edge cuts in violet: a colour per family.
        crate::ui::icons::set_tint(Some(theme::HUE_AMBER()));
        icon_row(ui, |ui| {
            for (icon, tip, kind) in [
                (Icon::TpPrism, crate::i18n::tr("Prism carve toolpath"), OpKind::Prism),
                (Icon::TpTexture, crate::i18n::tr("Texture toolpath"), OpKind::Texture),
                (Icon::TpMoulding, crate::i18n::tr("Moulding toolpath"), OpKind::Moulding),
                (Icon::TpRough, crate::i18n::tr("3D roughing toolpath"), OpKind::Rough3D),
                (Icon::TpFinish, crate::i18n::tr("3D finishing toolpath"), OpKind::Finish3D),
            ] {
                if icon_button(ui, icon, tip, true, false).clicked() {
                    self.start_op(work, pictures, kind);
                }
            }
        });
        crate::ui::icons::set_tint(Some(theme::HUE_VIOLET()));
        icon_row(ui, |ui| {
            for (icon, tip, kind) in [
                (Icon::TpFlute, crate::i18n::tr("Fluting toolpath"), OpKind::Flute),
                (Icon::TpChamfer, crate::i18n::tr("Chamfer toolpath"), OpKind::Chamfer),
                (Icon::TpThread, crate::i18n::tr("Thread milling toolpath"), OpKind::Thread),
                (Icon::TpPhoto, crate::i18n::tr("Photo V-carve toolpath"), OpKind::Photo),
            ] {
                if icon_button(ui, icon, tip, true, false).clicked() {
                    self.start_op(work, pictures, kind);
                }
            }
        });
    }
}

impl App {
    /// The panel's material summary and toolpath tools.
    pub(super) fn toolpath_ops(&mut self, ui: &mut Ui) {
        let width = ui.available_width();
        egui::Frame::new().inner_margin(egui::Margin { left: 14, right: 8, top: 10, bottom: 8 }).show(ui, |ui| {
            ui.set_width(width - 22.0);
            ui.spacing_mut().item_spacing.y = 4.0;
            self.machining.material_summary(&self.work.doc, ui, width);
            ui.add_space(2.0);
            heights_note(&self.work.doc, ui);
            ui.add_space(theme::GAP_SECTION);
            if self.layout.section_open(ui, crate::i18n::tr("New Toolpath")) {
                self.machining.new_toolpath_icons(&mut self.work, &mut self.drawing.pictures, ui);
            }
            // The tools for toolpaths already made, in blue.
            crate::ui::icons::set_tint(Some(theme::HUE_BLUE()));
            self.toolpath_tool_icons(ui);
        });
    }

    /// The tools for toolpaths already made.
    fn toolpath_tool_icons(&mut self, ui: &mut Ui) {
        let some = self.work.selection.toolpath.is_some();
        let any = !self.work.doc.toolpaths.is_empty();
        icon_row(ui, |ui| {
            if icon_button(ui, Icon::Tools, crate::i18n::tr("Tool list"), true, false).clicked() {
                self.machining.tool_list.open_tool_list(&self.work.doc, None);
            }
            if icon_button(ui, Icon::Edit, crate::i18n::tr("Edit toolpath"), some, false).clicked() {
                self.machining.edit_toolpath(&mut self.work);
            }
            if icon_button(ui, Icon::Duplicate, crate::i18n::tr("Copy toolpath"), some, false).clicked() {
                duplicate_toolpath(&mut self.work);
            }
            if icon_button(ui, Icon::BlockCopy, crate::i18n::tr("Copy Toolpaths in a Grid"), any, self.machining.tp_tools.array.is_some())
                .clicked()
            {
                self.machining.tp_tools.open_array_form(&self.work.doc);
            }
            if icon_button(ui, Icon::Trash, crate::i18n::tr("Delete toolpath"), some, false).clicked() {
                delete_toolpath(&mut self.work);
            }
            if icon_button(ui, Icon::Clock, crate::i18n::tr("Machining time"), any, false).clicked() {
                self.machining.time_open = true;
            }
        });
        icon_row(ui, |ui| {
            if icon_button(ui, Icon::Preview, crate::i18n::tr("Preview toolpaths"), true, false).clicked() {
                self.machining.right = RightMode::Preview;
                self.layout.view3d = true;
            }
            if icon_button(ui, Icon::Recalc, crate::i18n::tr("Recalculate all toolpaths"), any, false).clicked() {
                self.machining.recalculate_all(&mut self.work, &mut self.model3d);
            }
            if icon_button(ui, Icon::SaveTp, crate::i18n::tr("Save toolpaths"), true, false).clicked() {
                self.machining.right = RightMode::Save;
            }
        });
    }
}

/// The height fast moves travel at and where the tool starts, on one line.
fn heights_note(doc: &Doc, ui: &mut Ui) {
    let (safe, home) = (doc.machine.safe_z(), doc.machine.home());
    note(
        ui,
        &tf!(
            "Safe Z: {}   Home: X{} Y{} Z{}",
            toolpath::trim(safe),
            toolpath::trim(home[0]),
            toolpath::trim(home[1]),
            toolpath::trim(home[2])
        ),
    );
}
