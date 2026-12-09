// A released Windows program opens its own window only, with no console behind it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// The web version leaves out crash reports, the ways of opening a window and the like: what only they
// use would be flagged as unused there. The program for computers is still checked for it.
#![cfg_attr(target_arch = "wasm32", allow(dead_code, unused_imports))]

//! Burin: a desktop program for designing and carving with a CNC machine.

// The core (geometry, toolpaths, files, 3D) is the burin library: it can't call the interface.
#[macro_use]
extern crate burin;
use burin::{
    arcs, bezier, crv3d, dxfin, export, fit, fonts, formula, gcodein, geom, i18n, layers, pcbin, pdfin, photo, planetcnc, postlib, postp,
    rates, relief, solid, svg, sweep, toolpath,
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

#[path = "ui/app.rs"]
mod app;
#[path = "ui/backups.rs"]
mod backups;
#[path = "import/bitmap.rs"]
mod bitmap;
#[path = "ui/bulk.rs"]
mod bulk;
#[path = "ui/canvas.rs"]
mod canvas;
#[path = "ui/checks.rs"]
mod checks;
#[path = "ui/constraints.rs"]
mod constraints;
#[path = "ui/crash.rs"]
mod crash;
#[path = "ui/curvefit.rs"]
mod curvefit;
#[path = "ui/distort.rs"]
mod distort;
#[path = "ui/edit.rs"]
mod edit;
#[path = "ui/feedback.rs"]
mod feedback;
#[path = "ui/filletmarks.rs"]
mod filletmarks;
#[path = "ui/fontpick.rs"]
mod fontpick;
#[path = "ui/gcodeimport.rs"]
mod gcodeimport;
#[path = "ui/guides.rs"]
mod guides;
#[path = "ui/help.rs"]
mod help;
#[path = "ui/icons.rs"]
mod icons;
#[path = "ui/inlay.rs"]
mod inlay;
#[path = "ui/inspector.rs"]
mod inspector;
#[path = "ui/jobsheet.rs"]
mod jobsheet;
#[path = "ui/keys.rs"]
mod keys;
#[path = "ui/linuxmenu.rs"]
mod linuxmenu;
#[path = "ui/machines.rs"]
mod machines;
#[path = "ui/measure.rs"]
mod measure;
#[path = "ui/menus.rs"]
mod menus;
#[path = "ui/merge.rs"]
mod merge;
#[path = "ui/modeltools.rs"]
mod modeltools;
#[cfg(test)]
#[path = "ui/monkey.rs"]
mod monkey;
#[path = "ui/nodes.rs"]
mod nodes;
#[path = "ui/nogo.rs"]
mod nogo;
#[path = "ui/opdialogs.rs"]
mod opdialogs;
#[path = "ui/palette.rs"]
mod palette;
#[path = "ui/panels.rs"]
mod panels;
#[path = "ui/pencil.rs"]
mod pencil;
#[path = "ui/pieces.rs"]
mod pieces;
#[path = "ui/plates.rs"]
mod plates;
#[path = "ui/printing.rs"]
mod printing;
#[path = "ui/recalc.rs"]
mod recalc;
#[path = "ui/recovery.rs"]
mod recovery;
#[path = "import/relief_import.rs"]
mod relief_import;
#[path = "model3d/sculpt.rs"]
mod sculpt;
#[path = "ui/sheets.rs"]
mod sheets;
#[path = "ui/snap.rs"]
mod snap;
#[path = "ui/solidcraft.rs"]
mod solidcraft;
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
#[path = "cam/toolpath_array.rs"]
mod toolpath_array;
#[path = "cam/tpgroups.rs"]
mod tpgroups;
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
#[path = "ui/viewprefs.rs"]
mod viewprefs;
#[path = "ui/wavetexture.rs"]
mod wavetexture;
#[cfg(target_arch = "wasm32")]
#[path = "ui/web.rs"]
mod web;

use app::App;
use std::path::PathBuf;

/// Once the window has been drawn, trying another way of drawing it no longer helps.
#[cfg(not(target_arch = "wasm32"))]
static SHOWING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(not(target_arch = "wasm32"))]
struct Program {
    app: App,
    screenshot: Option<PathBuf>,
    frames: u32,
    /// True while the window is being driven only by `--screenshot`.
    requested: bool,
    engine: startup::Engine,
    drawn: u32,
    crash_later: Option<String>,
    /// BURIN_CARVE_FRAMES: how many steps of the carving to save as pictures of the 3D view, and
    /// how many are saved, all in one window so they match (for the website's animation).
    carve_frames: Option<(u32, u32)>,
}

#[cfg(not(target_arch = "wasm32"))]
impl eframe::App for Program {
    /// Closing normally: nothing to get back next time.
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let (Some(data), None, false) = (&self.app.data_dir, &self.app.recovery, self.app.recovery_left) {
            recovery::remove(data);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if !SHOWING.swap(true, std::sync::atomic::Ordering::Relaxed) {
            startup::log("The window is showing.");
        }
        let ctx = ui.ctx().clone();
        fit_scale(&ctx);
        self.app.frame(ui);
        // Drawn more than once: this way of drawing works on this computer.
        self.drawn = self.drawn.saturating_add(1);
        if self.drawn == 3 {
            startup::log(&format!("Drawing: {}", self.engine.word()));
            match self.crash_later.as_deref() {
                Some("panic") => panic!("This is a test of the crash report, asked for with --test-crash"),
                Some("abort") => std::process::abort(),
                _ => {}
            }
        }
        // A picture of the window for a report, which may come to want it.
        if let Some(slot) = self.app.want_picture.take() {
            ctx.request_screenshot(move |image| {
                if let Ok(mut held) = slot.lock() {
                    *held = Some((*image).clone());
                }
            });
        }
        // Saving a picture of the 3D view from the preview panel.
        if let Some(path) = self.app.save_preview.take() {
            let area = self.app.view_rect;
            let ppp = ctx.pixels_per_point();
            ctx.request_screenshot(move |image| {
                let _ = write_png(&path, &image.region(&area, Some(ppp)));
            });
        }
        if self.screenshot.is_some() {
            self.frames += 1;
            ctx.request_repaint();
            // Every few frames, the carving moves on a step and the 3D view is saved as
            // <picture>-NN.png beside the picture asked for.
            if let (Some((total, done)), Some(path)) = (self.carve_frames, self.screenshot.clone()) {
                if done <= total && self.frames >= 40 + done * 10 {
                    self.app.carve_to(done as f64 / total as f64);
                    let stem = path.with_extension("");
                    let shot = PathBuf::from(format!("{}-{done:02}.png", stem.display()));
                    let area = self.app.view_rect;
                    let ppp = ctx.pixels_per_point();
                    // The picture is taken once the step above is drawn.
                    if self.frames >= 45 + done * 10 {
                        ctx.request_screenshot(move |image| {
                            let _ = write_png(&shot, &image.region(&area, Some(ppp)));
                        });
                        self.carve_frames = Some((total, done + 1));
                    }
                }
            }
            let carving = self.carve_frames.is_some_and(|(total, done)| done <= total);
            if self.frames >= 120 && !self.requested && !carving {
                self.requested = true;
                let path = self.screenshot.clone().unwrap();
                ctx.request_screenshot(move |image| match write_png(&path, &image) {
                    Ok(()) => {
                        startup::log(startup::CLOSED);
                        std::process::exit(0)
                    }
                    Err(e) => {
                        eprintln!("Could not save {}: {e}", path.display());
                        std::process::exit(1);
                    }
                });
            }
        }
    }
}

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

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    let mut screenshot = None;
    let mut state = None;
    let mut asked = None;
    let mut test_crash = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--screenshot" => screenshot = args.next().map(PathBuf::from),
            "--open" => state = args.next(),
            "--renderer" => asked = args.next(),
            // Dies while opening with this way of drawing, or `panic` or `abort` once running,
            // to try out what happens next.
            "--test-crash" => test_crash = args.next(),
            flag if flag.starts_with("--") => {}
            // As given by the desktop when a project's file is opened.
            file => {
                if state.is_none() {
                    state = Some(format!("project:{file}"));
                }
            }
        }
    }
    let first_copy = startup::claim_session();
    let previous = startup::previous_log();
    let mut avoid = if first_copy { startup::stopped_before(&previous, env!("CARGO_PKG_VERSION")) } else { Vec::new() };
    // And what died while opening before, whatever the version (kept across versions).
    if first_copy && screenshot.is_none() {
        for engine in startup::remembered_failures(startup::died_opening(&previous)) {
            if !avoid.contains(&engine) {
                avoid.push(engine);
            }
        }
        // None left to try: try them all again rather than none.
        if startup::attempts(None).iter().all(|e| avoid.contains(e)) {
            avoid.clear();
        }
    }
    if first_copy && (screenshot.is_none() || state.as_deref() == Some("lasttime")) {
        crash::check_last_run(&previous);
    }
    startup::begin_log();
    startup::log_panics();
    crash::begin_session();
    let mut reasons = Vec::new();
    for engine in startup::attempts(asked.as_deref()) {
        if asked.is_none() && avoid.contains(&engine) {
            startup::log(&format!("Avoiding: {}", engine.word()));
            continue;
        }
        startup::log(&format!("Trying: {}", engine.word()));
        let opened = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            open_window(engine, screenshot.clone(), state.clone(), test_crash.as_deref())
        }));
        let reason = match opened {
            Ok(Ok(())) => {
                startup::log(startup::CLOSED);
                return;
            }
            Ok(Err(e)) => e.to_string(),
            Err(crash) => startup::panic_text(crash.as_ref()),
        };
        let line = format!("{}: {reason}", engine.word());
        startup::log(&line);
        reasons.push(line);
        if SHOWING.load(std::sync::atomic::Ordering::Relaxed) {
            break;
        }
    }
    if !SHOWING.load(std::sync::atomic::Ordering::Relaxed) {
        crash::record_no_window(&reasons);
    }
    startup::show_failure(&startup::failure_text(SHOWING.load(std::sync::atomic::Ordering::Relaxed), &reasons));
    startup::log(startup::CLOSED);
    std::process::exit(1);
}

#[cfg(not(target_arch = "wasm32"))]
fn open_window(
    engine: startup::Engine,
    screenshot: Option<PathBuf>,
    mut state: Option<String>,
    test_crash: Option<&str>,
) -> eframe::Result {
    let crash_now = test_crash == Some(engine.word());
    let crash_later = test_crash.filter(|t| matches!(*t, "panic" | "abort")).map(str::to_string);
    let options = engine.options(eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Burin")
            .with_icon(icon())
            .with_inner_size([1910.0, 1040.0])
            .with_min_inner_size([900.0, 600.0]),
        ..Default::default()
    });
    eframe::run_native(
        "Burin",
        options,
        Box::new(move |cc| {
            if crash_now {
                // On purpose: nothing below this line can be reached.
                unsafe { std::ptr::null_mut::<u8>().write_volatile(1) };
            }
            crate::theme::load_look();
            ui::setup_style(&cc.egui_ctx);
            let adapter = cc
                .wgpu_render_state
                .as_ref()
                .map(|s| s.adapter.get_info())
                .map(|i| format!("{} ({:?}, {:?}, driver {})", i.name, i.backend, i.device_type, i.driver));
            let gl = cc.gl.as_ref().map(|gl| {
                use eframe::glow::HasContext;
                unsafe { gl.get_parameter_string(eframe::glow::RENDERER) }
            });
            if let Some(card) = adapter.or(gl) {
                startup::set_graphics(&card);
            }
            // The picture to save has to be the finished one.
            let mut app = App { surface_in_background: screenshot.is_none(), ..App::default() };
            app.restore_posts();
            app.restore_machines();
            app.restore_tools();
            // Pictures for a check shouldn't show this computer's reports, or touch its copy of unsaved work.
            let quiet = screenshot.is_some() && state.as_deref().is_none_or(|s| s != "lasttime");
            app.data_dir =
                if quiet || startup::is_second_copy() { None } else { app::settings_file("x").and_then(|f| f.parent().map(PathBuf::from)) };
            // For pictures of an imported drawing: a new job of the drawing's size, then the file.
            if let Some(file) = state.as_deref().and_then(|s| s.strip_prefix("import:")) {
                app.new_file();
                app.left = app::LeftForm::None;
                if let Err(why) = app.import_drawing(std::path::Path::new(file)) {
                    app.message = Some(why);
                }
                if let Some((lo, hi)) = geom::bbox(app.doc.vectors.iter().flat_map(|v| v.paths.iter())) {
                    (app.doc.job.width, app.doc.job.height) =
                        ((hi[0] - lo[0]).max(1.0) + lo[0].max(0.0), (hi[1] - lo[1]).max(1.0) + lo[1].max(0.0));
                }
                state = None;
            }
            match state.as_deref().and_then(|s| s.strip_prefix("project:")) {
                Some(file) => {
                    if let Err(why) = app.open_path(file.into()) {
                        app.message = Some(why);
                    }
                }
                None => {
                    if let Some(s) = &state {
                        states::open_state(&mut app, s);
                    }
                }
            }
            let carve_frames = std::env::var("BURIN_CARVE_FRAMES")
                .ok()
                .and_then(|v| v.parse::<u32>().ok())
                .filter(|n| *n > 0 && screenshot.is_some())
                .map(|n| (n, 0));
            Ok(Box::new(Program { app, screenshot, frames: 0, requested: false, engine, drawn: 0, crash_later, carve_frames }))
        }),
    )
}

/// The web version starts from the page's script instead (`web::start`).
#[cfg(target_arch = "wasm32")]
fn main() {}
