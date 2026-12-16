//! The View menu.

use super::scrolling_menu;
use super::{entry, later};
use crate::i18n::tr;
use crate::ui::app::*;
use crate::ui::drawing::canvas::View2dState;
use crate::ui::drawing::guides::GuideWindows;
use crate::ui::keys::{Action, Keys};
use crate::ui::model::view3d::{LIGHT_FOLLOWS_VIEWER_COMMAND, MODELING_PLANE_COMMAND, MULTI_SIDED_COMMAND, SHADOW_SHADING_COMMAND};
use egui::Ui;

impl App {
    pub(super) fn view_menu(&mut self, ui: &mut Ui) {
        view_choice_items(&mut self.layout, &self.help.keys, ui);
        ui.separator();
        self.view_sheet_items(ui);
        ui.separator();
        self.view_3d_items(ui);
        ui.separator();
        if entry(ui, "Save Shaded Image", self.layout.view3d, None) {
            self.model3d.view.save_preview =
                crate::platform::FileDialog::new().add_filter(tr("Picture"), &["png"]).set_file_name("preview.png").save_file();
        }
        ui.separator();
        self.view_tiling_items(ui);
    }

    /// The sheet: zoom, grid, what is shown on it, and the guide lines.
    fn view_sheet_items(&mut self, ui: &mut Ui) {
        let keys = self.help.keys;
        if entry(ui, "Zoom to job", true, Some(keys.text(Action::ZoomFit))) {
            self.layout.zoom_to_job(&mut self.drawing, &mut self.model3d);
        }
        if entry(ui, "Refresh 2D View", true, Some(keys.text(Action::Refresh))) {
            ui.ctx().request_repaint();
        }
        ui.checkbox(&mut self.drawing.view2d.grid, tr("Show Grid"));
        ui.horizontal(|ui| {
            ui.label(tr("Grid Spacing")).on_hover_text(tr("0 follows the zoom."));
            crate::ui::number(ui, &mut self.drawing.view2d.grid_spacing, 50.0);
            self.drawing.view2d.grid_spacing = self.drawing.view2d.grid_spacing.max(0.0);
            ui.label(self.work.doc.job.unit());
        });
        ui.checkbox(&mut self.layout.shown.vectors, tr("Show Shapes"));
        ui.checkbox(&mut self.layout.shown.toolpaths, tr("Show Toolpaths"));
        ui.checkbox(&mut self.drawing.rules.shown, tr("Show the drawing constraints"));
        scrolling_menu(ui, tr("Guide Lines"), |ui| self.drawing.guides.guide_lines_menu(&mut self.work, &mut self.drawing.view2d, ui));
    }

    /// What the 3D view draws and how it is lit; a change is kept for next time.
    fn view_3d_items(&mut self, ui: &mut Ui) {
        let kept = self.layout.view_prefs();
        ui.checkbox(&mut self.layout.shown.origin, tr("Draw Origin"));
        ui.push_id(MODELING_PLANE_COMMAND, |ui| {
            ui.checkbox(&mut self.layout.shown.modeling_plane, tr("Draw Modeling Plane"));
        });
        ui.checkbox(&mut self.layout.shown.block, tr("Draw Material Block"));
        ui.separator();
        let two = self.work.doc.job.two_sided;
        ui.push_id(MULTI_SIDED_COMMAND, |ui| {
            let r = ui.add_enabled(two, egui::Checkbox::new(&mut self.model3d.view.carve.multi_sided, tr("Multi-Sided View")));
            r.on_hover_text(self.help.keys.text(Action::MultiSided)).on_disabled_hover_text(tr("For two-sided jobs"));
        });
        later(ui, "Auto-Wrapping View");
        later(ui, "Color Shaded View");
        ui.checkbox(&mut self.layout.shown.shaded_background, tr("Use Shaded Background"));
        if self.layout.view_prefs() != kept {
            crate::ui::model::viewprefs::save(self.layout.view_prefs());
        }
        ui.push_id(LIGHT_FOLLOWS_VIEWER_COMMAND, |ui| {
            ui.checkbox(&mut self.layout.shown.light_follows_viewer, tr("Light Follows Viewer"));
        });
        ui.push_id(SHADOW_SHADING_COMMAND, |ui| {
            ui.checkbox(&mut self.layout.shown.shadows, tr("Use Shadow Shading"));
        });
        scrolling_menu(ui, tr("3D Quality"), |ui| self.model3d.view.quality_list(ui));
    }

    /// The two views side by side, one above the other, or one at a time.
    fn view_tiling_items(&mut self, ui: &mut Ui) {
        let keys = self.help.keys;
        for (command, label, tiling, action) in [
            (TILE_HORIZONTAL_COMMAND, "Tile Windows Horizontal", Tiling::Stacked, Action::TileStacked),
            (TILE_VERTICAL_COMMAND, "Tile Windows Vertical", Tiling::SideBySide, Action::TileSideBySide),
        ] {
            if ui.push_id(command, |ui| entry(ui, label, true, Some(keys.text(action)))).inner {
                self.layout.tiled = Some(tiling);
                self.drawing.view2d.camera.auto_fit = true;
            }
        }
        // One view at a time: Burin's views don't overlap, so this is the closest it has.
        if ui.push_id(CASCADE_COMMAND, |ui| entry(ui, "Cascade Windows", self.layout.tiled.is_some(), None)).inner {
            self.layout.tiled = None;
            self.drawing.view2d.camera.auto_fit = true;
        }
    }
}

impl GuideWindows {
    /// The Guide Lines sub menu.
    pub(in crate::ui) fn guide_lines_menu(&mut self, work: &mut Work, view2d: &mut View2dState, ui: &mut Ui) {
        ui.checkbox(&mut view2d.guides_shown, tr("Show Guides"))
            .on_hover_text(tr("Drag from a ruler onto the sheet to add one. Drag it back to remove it."));
        if entry(ui, "Add a Guide...", true, None) {
            self.add(work, view2d);
        }
        if entry(ui, "Remove All Guides", !work.doc.guides.is_empty(), None) {
            work.checkpoint();
            work.doc.guides.clear();
        }
        if entry(ui, "Lock All Existing Guides", !view2d.guides_locked, None) {
            view2d.guides_locked = true;
        }
        if entry(ui, "Unlock All Existing Guides", view2d.guides_locked, None) {
            view2d.guides_locked = false;
        }
    }
}

/// The 2D view or the 3D view.
fn view_choice_items(layout: &mut WindowLayout, keys: &Keys, ui: &mut Ui) {
    if ui.selectable_label(!layout.view3d, tr("2D View")).on_hover_text(keys.text(Action::View2d)).clicked() {
        layout.view3d = false;
        ui.close();
    }
    if ui.selectable_label(layout.view3d, tr("3D View")).on_hover_text(keys.text(Action::View3d)).clicked() {
        layout.view3d = true;
        ui.close();
    }
}
