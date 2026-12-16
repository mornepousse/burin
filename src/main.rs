// A released Windows program opens its own window only, with no console behind it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Burin: a desktop program for designing and carving with a CNC machine.

// The core (geometry, toolpaths, files, 3D) is in other crates: it can't call the interface.
#[macro_use]
extern crate burin_base;
use burin_base::{formula, i18n, lengths, spelling};
use burin_cam as cam;
use burin_cam::codes;
use burin_files::{export, import};
use burin_geometry::{bezier, boxes, fit, fonts, geom, keys, makers};
use burin_model3d as model3d;
use burin_project as project;

/// burin-base's platform, except that in the program's tests file dialogs never open. That crate's
/// own `cfg(test)` is off while the program's tests run, so the guard has to live on this side: without
/// it the test monkeys put real "open file" and "choose folder" windows on the screen.
mod platform {
    pub(crate) use burin_base::platform::*;

    #[cfg(test)]
    pub(crate) use quiet::FileDialog;

    #[cfg(test)]
    mod quiet {
        use std::path::{Path, PathBuf};

        /// Every pick answers "nothing chosen" and no window is shown.
        #[derive(Default)]
        pub(crate) struct FileDialog;

        impl FileDialog {
            pub(crate) fn new() -> Self {
                FileDialog
            }
            pub(crate) fn add_filter(self, _name: impl Into<String>, _extensions: &[impl ToString]) -> Self {
                self
            }
            pub(crate) fn set_file_name(self, _name: impl Into<String>) -> Self {
                self
            }
            pub(crate) fn set_directory(self, _dir: impl AsRef<Path>) -> Self {
                self
            }
            pub(crate) fn pick_file(self) -> Option<PathBuf> {
                None
            }
            pub(crate) fn pick_files(self) -> Option<Vec<PathBuf>> {
                None
            }
            pub(crate) fn pick_folder(self) -> Option<PathBuf> {
                None
            }
            pub(crate) fn save_file(self) -> Option<PathBuf> {
                None
            }
        }
    }
}

// The interface: every window, panel and mouse tool, in src/ui/.
mod ui;

/// The narrowest window the panels are laid out for, in screen pixels: a narrower one is drawn smaller.
const NARROWEST: f32 = 1300.0;

/// The language of the whole program; in tests, of the test's own thread, as tests run side by side.
fn set_language(lang: i18n::Lang) {
    if cfg!(test) {
        i18n::set_language_here(lang);
    } else {
        i18n::set_language(lang);
    }
}

fn write_png(path: &std::path::Path, image: &egui::ColorImage) -> Result<(), String> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty() && !platform::WEB) {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let mut file = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut file, image.resolution()[0] as u32, image.resolution()[1] as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        let bytes: Vec<u8> = image.pixels().iter().flat_map(|c| [c.r(), c.g(), c.b(), 255]).collect();
        writer.write_image_data(&bytes).map_err(|e| e.to_string())?;
    }
    platform::write(path, file).map_err(|e| e.to_string())
}

/// Keeps the panels usable in narrow windows by drawing smaller, down to real pixel size.
fn fit_scale(ctx: &egui::Context) {
    let Some(native) = ctx.native_pixels_per_point() else { return };
    let pixels = ctx.content_rect().width() * ctx.pixels_per_point();
    let wanted = (pixels / NARROWEST).clamp(native.min(1.0), native);
    if (wanted - ctx.pixels_per_point()).abs() > 0.01 {
        ctx.set_zoom_factor(wanted / native);
    }
}

fn icon() -> egui::IconData {
    // Part of the program, and checked by a test; a blank square should it ever not read.
    let picture =
        image::load_from_memory(include_bytes!("../release/burin.png")).map_or_else(|_| image::RgbaImage::new(1, 1), |p| p.into_rgba8());
    egui::IconData { width: picture.width(), height: picture.height(), rgba: picture.into_raw() }
}

fn main() {
    // The web version starts from the page's script instead (`web::start`).
    #[cfg(not(target_arch = "wasm32"))]
    {
        fonts::look_on_this_computer();
        ui::desktop::main();
    }
}
