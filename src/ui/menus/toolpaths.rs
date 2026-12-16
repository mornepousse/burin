//! The Toolpaths menu.

use super::entry;
use super::scrolling_menu;
use crate::cam::toolpath::{OpKind, DRAW_JOINS_COMMAND, DRAW_PLUNGES_COMMAND, DRAW_RETRACTS_COMMAND};
use crate::i18n::tr;
use crate::ui::app::*;
use crate::ui::drawing::bitmap::PicturesState;
use crate::ui::model::viewprefs::ShownState;
use crate::ui::toolpaths::templates::saving;
use egui::Ui;

impl Machining {
    /// One entry per kind of toolpath.
    fn toolpath_kind_items(&mut self, work: &mut Work, pictures: &mut PicturesState, ui: &mut Ui) {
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
                self.start_op(work, pictures, kind);
            }
        }
    }
}

impl App {
    pub(super) fn toolpaths_menu(&mut self, ui: &mut Ui) {
        self.machining.toolpath_kind_items(&mut self.work, &mut self.drawing.pictures, ui);
        ui.separator();
        self.toolpath_list_items(ui);
        ui.separator();
        toolpath_work_items(&mut self.machining, &mut self.work, ui);
        ui.separator();
        toolpath_machine_items(&mut self.machining, &mut self.work, ui);
    }

    /// The toolpath tab, the tools, recalculating, and how toolpaths are drawn.
    fn toolpath_list_items(&mut self, ui: &mut Ui) {
        ui.checkbox(&mut self.machining.right_open, tr("Show Toolpaths Tab"));
        if ui.checkbox(&mut self.machining.auto_open_3d, tr("Open 3D View After Calculating")).changed() {
            let kept = if self.machining.auto_open_3d { "yes" } else { "no" };
            crate::ui::settings::write(OPEN_3D_AFTER_CALCULATING, kept);
        }
        if entry(ui, "Tool Database...", true, None) {
            self.machining.tool_list.open_tool_list(&self.work.doc, None);
        }
        if entry(ui, "Recalculate All", true, None) {
            self.machining.recalculate_all(&mut self.work, &mut self.model3d);
        }
        scrolling_menu(ui, tr("Toolpath Drawing"), |ui| toolpath_drawing_menu(&mut self.layout.shown, ui));
        scrolling_menu(ui, tr("Preview Simulation Quality"), |ui| self.model3d.view.quality_list(ui));
    }
}

/// The Toolpath Drawing sub menu: which moves the views draw.
fn toolpath_drawing_menu(shown: &mut ShownState, ui: &mut Ui) {
    ui.checkbox(&mut shown.toolpaths, tr("Draw 2D Previews"));
    ui.checkbox(&mut shown.solid_previews, tr("Make 2D Previews Solid"));
    ui.checkbox(&mut shown.rapids, tr("Draw rapid moves"));
    ui.push_id(DRAW_PLUNGES_COMMAND, |ui| {
        ui.checkbox(&mut shown.plunges, tr("Draw plunge moves"));
    });
    ui.push_id(DRAW_RETRACTS_COMMAND, |ui| {
        ui.checkbox(&mut shown.retracts, tr("Draw retract moves"));
    });
    ui.push_id(DRAW_JOINS_COMMAND, |ui| {
        ui.checkbox(&mut shown.joins, tr("Draw join moves"));
    });
}

/// Templates, merging, copies, the job sheet and the checks.
fn toolpath_work_items(machining: &mut Machining, work: &mut Work, ui: &mut Ui) {
    scrolling_menu(ui, tr("Templates"), |ui| toolpath_templates_menu(machining, work, ui));
    if entry(ui, "Merge Visible Toolpaths", true, None) {
        machining.tp_tools.open_merge_form(&work.doc);
    }
    if entry(ui, "Copy Toolpaths in a Grid", true, None) {
        machining.tp_tools.open_array_form(&work.doc);
    }
    if entry(ui, "Create Job Sheet", true, None) {
        let open_after = ui.input(|i| i.modifiers.ctrl);
        machining.machine_files.save_job_sheet_dialog(work, ui.ctx(), open_after);
    }
    if entry(ui, "Check Before Cutting...", true, None) {
        machining.checks.for_save = None;
        machining.checks.open = true;
    }
    if entry(ui, "Start Again From a Cut...", true, None) {
        machining.machine_files.resume.open = true;
    }
}

/// The Templates sub menu.
fn toolpath_templates_menu(machining: &mut Machining, work: &mut Work, ui: &mut Ui) {
    let has_selected = work.selection.toolpath.is_some_and(|i| i < work.doc.toolpaths.len());
    if entry(ui, "Save Selected Toolpath as Template...", has_selected, None) {
        saving::save_template_dialog(work, true);
    }
    if entry(ui, "Save All Visible Toolpaths as Template...", work.doc.toolpaths.iter().any(|t| t.visible), None) {
        saving::save_template_dialog(work, false);
    }
    if entry(ui, "Load Template...", true, None) {
        machining.load_template_dialog(work);
    }
}

/// Post processors, inlays, no-go zones, machines and saving.
fn toolpath_machine_items(machining: &mut Machining, work: &mut Work, ui: &mut Ui) {
    if entry(ui, "Install Post Processor...", true, None) {
        if let Some(files) = crate::platform::FileDialog::new().add_filter(tr("Post processor"), &["pp"]).pick_files() {
            machining.machine_files.report_loaded_posts(&mut work.notices, files);
        }
    }
    if entry(ui, "V-Carve Inlay...", true, None) {
        machining.tp_tools.open_inlay(&work.doc);
    }
    if entry(ui, "No-Go Zones...", true, None) {
        machining.no_go_open = true;
    }
    if entry(ui, "CNC Machines...", true, None) {
        machining.right = RightMode::Machines;
        machining.right_open = true;
    }
    if entry(ui, "Save Toolpaths...", true, None) {
        machining.right = RightMode::Save;
        machining.right_open = true;
    }
}
