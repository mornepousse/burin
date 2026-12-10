// A released Windows program opens its own window only, with no console behind it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Burin: a desktop program for designing and carving with a CNC machine.

// The core (geometry, toolpaths, files, 3D) is the burin library: it can't call the interface.
#[macro_use]
extern crate burin;
use burin::{
    arcs, base64, bezier, clip3d, corners, crv3d, curvetext, dxfin, export, fit, fonts, formula, gcodein, geom, gridtools, i18n, layers,
    levels, machinelist, mesh, nest, pcbin, pdfin, photo, places, planetcnc, postlib, postp, rates, relief, render3d, shapepiece, shaping,
    sketch, solid, spelling, svg, sweep, toolpath,
};

/// The library's platform, except that in the program's tests file dialogs never open. The library's
/// own `cfg(test)` is off while the program's tests run, so the guard has to live on this side: without
/// it the test monkeys put real "open file" and "choose folder" windows on the screen.
mod platform {
    pub use burin::platform::*;

    #[cfg(test)]
    pub use quiet::FileDialog;

    #[cfg(test)]
    mod quiet {
        use std::path::{Path, PathBuf};

        /// Every pick answers "nothing chosen" and no window is shown.
        #[derive(Default)]
        pub struct FileDialog;

        impl FileDialog {
            pub fn new() -> Self {
                FileDialog
            }
            pub fn add_filter(self, _name: impl Into<String>, _extensions: &[impl ToString]) -> Self {
                self
            }
            pub fn set_file_name(self, _name: impl Into<String>) -> Self {
                self
            }
            pub fn set_directory(self, _dir: impl AsRef<Path>) -> Self {
                self
            }
            pub fn pick_file(self) -> Option<PathBuf> {
                None
            }
            pub fn pick_files(self) -> Option<Vec<PathBuf>> {
                None
            }
            pub fn pick_folder(self) -> Option<PathBuf> {
                None
            }
            pub fn save_file(self) -> Option<PathBuf> {
                None
            }
        }
    }
}

/// The language of the whole program; in tests, of the test's own thread, as tests run side by side.
pub fn set_language(lang: i18n::Lang) {
    if cfg!(test) {
        i18n::set_language_here(lang);
    } else {
        i18n::set_language(lang);
    }
}

#[path = "ui/allowance.rs"]
mod allowance;
#[path = "ui/app.rs"]
mod app;
#[path = "ui/app_state.rs"]
mod app_state;
#[cfg(test)]
#[path = "ui/app_tests.rs"]
mod app_tests;
#[path = "ui/backups.rs"]
mod backups;
#[path = "ui/bars.rs"]
mod bars;
#[path = "import/bitmap.rs"]
mod bitmap;
#[path = "ui/boardpicture.rs"]
mod boardpicture;
#[path = "ui/bulk.rs"]
mod bulk;
#[path = "ui/canvas.rs"]
mod canvas;
#[path = "ui/centre.rs"]
mod centre;
#[path = "ui/checks.rs"]
mod checks;
#[path = "ui/clipart.rs"]
mod clipart;
#[path = "ui/complist.rs"]
mod complist;
#[path = "ui/constraints.rs"]
mod constraints;
#[path = "ui/cornerhandle.rs"]
mod cornerhandle;
#[path = "ui/crash.rs"]
mod crash;
#[path = "ui/curvefit.rs"]
mod curvefit;
#[path = "ui/curvetextform.rs"]
mod curvetextform;
#[cfg(not(target_arch = "wasm32"))]
#[path = "ui/desktop.rs"]
mod desktop;
#[path = "ui/dialog.rs"]
mod dialog;
#[path = "ui/dimhandle.rs"]
mod dimhandle;
#[path = "ui/distort.rs"]
mod distort;
#[path = "ui/doc.rs"]
mod doc;
#[path = "ui/draw3d.rs"]
mod draw3d;
#[path = "ui/draw_forms.rs"]
mod draw_forms;
#[path = "ui/drawing_pics.rs"]
mod drawing_pics;
#[path = "ui/drawing_tab.rs"]
mod drawing_tab;
#[path = "ui/edit.rs"]
mod edit;
#[path = "ui/faces.rs"]
mod faces;
#[path = "ui/feedback.rs"]
mod feedback;
#[path = "ui/file_actions.rs"]
mod file_actions;
#[path = "ui/filletmarks.rs"]
mod filletmarks;
#[path = "ui/folders.rs"]
mod folders;
#[path = "ui/fontpick.rs"]
mod fontpick;
#[path = "ui/form_types.rs"]
mod form_types;
#[path = "ui/gcodeimport.rs"]
mod gcodeimport;
#[path = "ui/guides.rs"]
mod guides;
#[path = "ui/help.rs"]
mod help;
#[path = "ui/history.rs"]
mod history;
#[path = "ui/icons.rs"]
mod icons;
#[path = "ui/illustrations.rs"]
mod illustrations;
#[path = "ui/importing.rs"]
mod importing;
#[path = "ui/inlay.rs"]
mod inlay;
#[path = "ui/inspector.rs"]
mod inspector;
#[path = "ui/job_setup.rs"]
mod job_setup;
#[path = "ui/jobsheet.rs"]
mod jobsheet;
#[path = "ui/keys.rs"]
mod keys;
#[path = "ui/layerlist.rs"]
mod layerlist;
#[path = "ui/linetool.rs"]
mod linetool;
#[path = "ui/linuxmenu.rs"]
mod linuxmenu;
#[path = "ui/livehelp.rs"]
mod livehelp;
#[path = "ui/machines.rs"]
mod machines;
#[path = "ui/machinesetup.rs"]
mod machinesetup;
#[path = "ui/material_form.rs"]
mod material_form;
#[path = "ui/measure.rs"]
mod measure;
#[path = "ui/menus.rs"]
mod menus;
#[path = "ui/merge.rs"]
mod merge;
#[path = "ui/model_pics.rs"]
mod model_pics;
#[path = "ui/modeltools.rs"]
mod modeltools;
#[cfg(test)]
#[path = "ui/monkey.rs"]
mod monkey;
#[path = "ui/nesting.rs"]
mod nesting;
#[path = "ui/nodes.rs"]
mod nodes;
#[path = "ui/nogo.rs"]
mod nogo;
#[path = "ui/op_cards.rs"]
mod op_cards;
#[path = "ui/op_forms.rs"]
mod op_forms;
#[path = "ui/opdialogs.rs"]
mod opdialogs;
#[path = "ui/palette.rs"]
mod palette;
#[path = "ui/panels.rs"]
mod panels;
#[path = "ui/pencil.rs"]
mod pencil;
#[path = "ui/picture_widgets.rs"]
mod picture_widgets;
#[path = "ui/pictures.rs"]
mod pictures;
#[path = "ui/pieces.rs"]
mod pieces;
#[path = "ui/plates.rs"]
mod plates;
#[path = "ui/preferences.rs"]
mod preferences;
#[path = "ui/preview_carve.rs"]
mod preview_carve;
#[path = "ui/preview_panel.rs"]
mod preview_panel;
#[path = "ui/printing.rs"]
mod printing;
#[path = "ui/profile_forms.rs"]
mod profile_forms;
#[path = "ui/project_io.rs"]
mod project_io;
#[path = "ui/projtemplates.rs"]
mod projtemplates;
#[path = "ui/rails.rs"]
mod rails;
#[path = "ui/recalc.rs"]
mod recalc;
#[path = "ui/recovery.rs"]
mod recovery;
#[path = "import/relief_import.rs"]
mod relief_import;
#[path = "ui/replacebelow.rs"]
mod replacebelow;
#[path = "ui/save_form.rs"]
mod save_form;
#[path = "model3d/sculpt.rs"]
mod sculpt;
#[path = "ui/selection_edit.rs"]
mod selection_edit;
#[path = "ui/settings.rs"]
mod settings;
#[path = "ui/settings_io.rs"]
mod settings_io;
#[path = "ui/shapeform.rs"]
mod shapeform;
#[path = "ui/sheets.rs"]
mod sheets;
#[path = "ui/sheets_output.rs"]
mod sheets_output;
#[path = "ui/shortcuts.rs"]
mod shortcuts;
#[path = "ui/snap.rs"]
mod snap;
#[path = "ui/solidcraft.rs"]
mod solidcraft;
#[path = "ui/spellcheck.rs"]
mod spellcheck;
#[path = "ui/start_screen.rs"]
mod start_screen;
#[path = "ui/starters.rs"]
mod starters;
#[path = "ui/startup.rs"]
mod startup;
#[path = "ui/states.rs"]
mod states;
#[path = "ui/support.rs"]
mod support;
#[path = "ui/sweepwin.rs"]
mod sweepwin;
#[path = "ui/templates.rs"]
mod templates;
#[path = "ui/theme.rs"]
mod theme;
#[path = "ui/thumbs.rs"]
mod thumbs;
#[path = "ui/tool_list.rs"]
mod tool_list;
#[path = "ui/toolpath_actions.rs"]
mod toolpath_actions;
#[path = "cam/toolpath_array.rs"]
mod toolpath_array;
#[path = "ui/toolpath_list.rs"]
mod toolpath_list;
#[path = "ui/toolpath_ops.rs"]
mod toolpath_ops;
#[path = "cam/tpgroups.rs"]
mod tpgroups;
#[path = "ui/turnedbox.rs"]
mod turnedbox;
#[path = "ui/ui.rs"]
mod ui;
#[cfg(test)]
#[path = "ui/ui_tests.rs"]
mod ui_tests;
#[path = "ui/update.rs"]
mod update;
#[path = "ui/varcopy.rs"]
mod varcopy;
#[path = "ui/variables.rs"]
mod variables;
#[path = "ui/view3d.rs"]
mod view3d;
#[path = "ui/viewcube.rs"]
mod viewcube;
#[path = "ui/viewprefs.rs"]
mod viewprefs;
#[path = "ui/wavetexture.rs"]
mod wavetexture;
#[cfg(target_arch = "wasm32")]
#[path = "ui/web.rs"]
mod web;
#[path = "ui/widgets.rs"]
mod widgets;
#[path = "ui/xform_bulk.rs"]
mod xform_bulk;
#[path = "ui/xform_copies.rs"]
mod xform_copies;
#[path = "ui/xform_forms.rs"]
mod xform_forms;

use app::App;

/// Keeps the panels usable in narrow windows by drawing smaller, down to real pixel size.
fn fit_scale(ctx: &egui::Context) {
    const NARROWEST: f32 = 1300.0;
    let Some(native) = ctx.native_pixels_per_point() else { return };
    let pixels = ctx.content_rect().width() * ctx.pixels_per_point();
    let wanted = (pixels / NARROWEST).clamp(native.min(1.0), native);
    if (wanted - ctx.pixels_per_point()).abs() > 0.01 {
        ctx.set_zoom_factor(wanted / native);
    }
}

pub(crate) fn write_png(path: &std::path::Path, image: &egui::ColorImage) -> Result<(), String> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty() && !platform::WEB) {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let mut file = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut file, image.size[0] as u32, image.size[1] as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        let bytes: Vec<u8> = image.pixels.iter().flat_map(|c| [c.r(), c.g(), c.b(), 255]).collect();
        writer.write_image_data(&bytes).map_err(|e| e.to_string())?;
    }
    platform::write(path, file).map_err(|e| e.to_string())
}

fn icon() -> egui::IconData {
    let picture = image::load_from_memory(include_bytes!("../release/burin.png")).expect("the icon is part of the program").into_rgba8();
    egui::IconData { width: picture.width(), height: picture.height(), rgba: picture.into_raw() }
}

fn main() {
    // The web version starts from the page's script instead (`web::start`).
    #[cfg(not(target_arch = "wasm32"))]
    desktop::main();
}
