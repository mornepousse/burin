//! The Toolpaths menu.

use super::entry;
use crate::cam::toolpath::OpKind;
use crate::i18n::tr;
use crate::ui::app::*;
use egui::Ui;

impl App {
    pub(super) fn toolpaths_menu(&mut self, ui: &mut Ui) {
        for (kind, label) in [
            (OpKind::Profile, "Profile..."),
            (OpKind::Pocket, "Pocket..."),
            (OpKind::Drill, "Drill..."),
            (OpKind::Engrave, "Quick Engrave..."),
            (OpKind::VCarve, "V-Carve..."),
            (OpKind::Rough3D, "3D Roughing..."),
            (OpKind::Finish3D, "3D Finishing..."),
            (OpKind::Prism, "Prism Carve..."),
            (OpKind::Texture, "Texture..."),
            (OpKind::Moulding, "Moulding..."),
            (OpKind::Flute, "Fluting..."),
            (OpKind::Chamfer, "Chamfer..."),
            (OpKind::Thread, "Thread Milling..."),
            (OpKind::Photo, "Photo V-Carve..."),
        ] {
            if entry(ui, label, true, None) {
                self.start_op(kind);
            }
        }
        ui.separator();
        ui.checkbox(&mut self.right_open, tr("Show Toolpaths Tab"));
        if entry(ui, "Tool Database...", true, None) {
            self.open_tool_list(None);
        }
        if entry(ui, "Recalculate All", true, None) {
            self.recalculate_all();
        }
        ui.menu_button(tr("Toolpath Drawing"), |ui| {
            ui.checkbox(&mut self.shown.toolpaths, tr("Draw 2D Previews"));
            ui.checkbox(&mut self.shown.solid_previews, tr("Make 2D Previews Solid"));
            ui.checkbox(&mut self.auto_open_3d, tr("Auto Open 3D View"));
            ui.checkbox(&mut self.shown.rapids, tr("Draw rapid moves"));
            ui.push_id(crate::cam::toolpath::DRAW_PLUNGES_COMMAND, |ui| {
                ui.checkbox(&mut self.shown.plunges, tr("Draw plunge moves"));
            });
            ui.push_id(crate::cam::toolpath::DRAW_RETRACTS_COMMAND, |ui| {
                ui.checkbox(&mut self.shown.retracts, tr("Draw retract moves"));
            });
            ui.push_id(crate::cam::toolpath::DRAW_JOINS_COMMAND, |ui| {
                ui.checkbox(&mut self.shown.joins, tr("Draw join moves"));
            });
        });
        ui.menu_button(tr("Preview Simulation Quality"), |ui| self.quality_list(ui));
        ui.separator();
        ui.menu_button(tr("Templates"), |ui| {
            let has_selected = self.selected_tp.is_some_and(|i| i < self.doc.toolpaths.len());
            if entry(ui, "Save Selected Toolpath as Template...", has_selected, None) {
                self.save_template_dialog(true);
            }
            if entry(ui, "Save All Visible Toolpaths as Template...", self.doc.toolpaths.iter().any(|t| t.visible), None) {
                self.save_template_dialog(false);
            }
            if entry(ui, "Load Template...", true, None) {
                self.load_template_dialog();
            }
        });
        if entry(ui, "Merge Visible Toolpaths", true, None) {
            self.open_merge_form();
        }
        if entry(ui, "Copy Toolpaths in a Grid", true, None) {
            self.open_array_form();
        }
        if entry(ui, "Create Job Sheet", true, None) {
            let open_after = ui.input(|i| i.modifiers.ctrl);
            self.save_job_sheet_dialog(ui.ctx(), open_after);
        }
        if entry(ui, "Check Before Cutting...", true, None) {
            self.checks.for_save = None;
            self.checks.open = true;
        }
        if entry(ui, "Start Again From a Cut...", true, None) {
            self.resume.open = true;
        }
        ui.separator();
        if entry(ui, "Install Post Processor...", true, None) {
            if let Some(files) = crate::platform::FileDialog::new().add_filter(tr("Post processor"), &["pp"]).pick_files() {
                self.report_loaded_posts(files);
            }
        }
        if entry(ui, "V-Carve Inlay...", true, None) {
            self.open_inlay();
        }
        if entry(ui, "No-Go Zones...", true, None) {
            self.no_go_open = true;
        }
        if entry(ui, "CNC Machines...", true, None) {
            self.right = RightMode::Machines;
            self.right_open = true;
        }
        if entry(ui, "Save Toolpaths...", true, None) {
            self.right = RightMode::Save;
            self.right_open = true;
        }
    }
}
