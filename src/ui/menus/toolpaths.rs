//! The Toolpaths menu.

use super::entry;
use crate::cam::toolpath::OpKind;
use crate::i18n::tr;
use crate::ui::app::*;
use crate::ui::toolpaths::templates::saving;
use egui::Ui;

impl App {
    pub(super) fn toolpaths_menu(&mut self, ui: &mut Ui) {
        self.toolpath_kind_items(ui);
        ui.separator();
        self.toolpath_list_items(ui);
        ui.separator();
        self.toolpath_work_items(ui);
        ui.separator();
        self.toolpath_machine_items(ui);
    }

    /// One entry per kind of toolpath.
    fn toolpath_kind_items(&mut self, ui: &mut Ui) {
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
    }

    /// The toolpath tab, the tools, recalculating, and how toolpaths are drawn.
    fn toolpath_list_items(&mut self, ui: &mut Ui) {
        ui.checkbox(&mut self.machining.right_open, tr("Show Toolpaths Tab"));
        if entry(ui, "Tool Database...", true, None) {
            self.machining.tool_list.open_tool_list(&self.work.doc, None);
        }
        if entry(ui, "Recalculate All", true, None) {
            self.recalculate_all();
        }
        ui.menu_button(tr("Toolpath Drawing"), |ui| self.toolpath_drawing_menu(ui));
        ui.menu_button(tr("Preview Simulation Quality"), |ui| self.model3d.quality_list(ui));
    }

    /// The Toolpath Drawing sub menu: which moves the views draw.
    fn toolpath_drawing_menu(&mut self, ui: &mut Ui) {
        ui.checkbox(&mut self.layout.shown.toolpaths, tr("Draw 2D Previews"));
        ui.checkbox(&mut self.layout.shown.solid_previews, tr("Make 2D Previews Solid"));
        ui.checkbox(&mut self.machining.auto_open_3d, tr("Auto Open 3D View"));
        ui.checkbox(&mut self.layout.shown.rapids, tr("Draw rapid moves"));
        ui.push_id(crate::cam::toolpath::DRAW_PLUNGES_COMMAND, |ui| {
            ui.checkbox(&mut self.layout.shown.plunges, tr("Draw plunge moves"));
        });
        ui.push_id(crate::cam::toolpath::DRAW_RETRACTS_COMMAND, |ui| {
            ui.checkbox(&mut self.layout.shown.retracts, tr("Draw retract moves"));
        });
        ui.push_id(crate::cam::toolpath::DRAW_JOINS_COMMAND, |ui| {
            ui.checkbox(&mut self.layout.shown.joins, tr("Draw join moves"));
        });
    }

    /// Templates, merging, copies, the job sheet and the checks.
    fn toolpath_work_items(&mut self, ui: &mut Ui) {
        ui.menu_button(tr("Templates"), |ui| self.toolpath_templates_menu(ui));
        if entry(ui, "Merge Visible Toolpaths", true, None) {
            self.machining.tp_tools.open_merge_form(&self.work.doc);
        }
        if entry(ui, "Copy Toolpaths in a Grid", true, None) {
            self.machining.tp_tools.open_array_form(&self.work.doc);
        }
        if entry(ui, "Create Job Sheet", true, None) {
            let open_after = ui.input(|i| i.modifiers.ctrl);
            self.machining.save_job_sheet_dialog(&mut self.work, ui.ctx(), open_after);
        }
        if entry(ui, "Check Before Cutting...", true, None) {
            self.machining.checks.for_save = None;
            self.machining.checks.open = true;
        }
        if entry(ui, "Start Again From a Cut...", true, None) {
            self.machining.resume.open = true;
        }
    }

    /// The Templates sub menu.
    fn toolpath_templates_menu(&mut self, ui: &mut Ui) {
        let has_selected = self.work.selection.toolpath.is_some_and(|i| i < self.work.doc.toolpaths.len());
        if entry(ui, "Save Selected Toolpath as Template...", has_selected, None) {
            saving::save_template_dialog(&mut self.work, true);
        }
        if entry(ui, "Save All Visible Toolpaths as Template...", self.work.doc.toolpaths.iter().any(|t| t.visible), None) {
            saving::save_template_dialog(&mut self.work, false);
        }
        if entry(ui, "Load Template...", true, None) {
            self.machining.load_template_dialog(&mut self.work);
        }
    }

    /// Post processors, inlays, no-go zones, machines and saving.
    fn toolpath_machine_items(&mut self, ui: &mut Ui) {
        if entry(ui, "Install Post Processor...", true, None) {
            if let Some(files) = crate::platform::FileDialog::new().add_filter(tr("Post processor"), &["pp"]).pick_files() {
                self.machining.report_loaded_posts(&mut self.work.notices, files);
            }
        }
        if entry(ui, "V-Carve Inlay...", true, None) {
            self.machining.tp_tools.open_inlay(&self.work.doc);
        }
        if entry(ui, "No-Go Zones...", true, None) {
            self.machining.no_go_open = true;
        }
        if entry(ui, "CNC Machines...", true, None) {
            self.machining.right = RightMode::Machines;
            self.machining.right_open = true;
        }
        if entry(ui, "Save Toolpaths...", true, None) {
            self.machining.right = RightMode::Save;
            self.machining.right_open = true;
        }
    }
}
