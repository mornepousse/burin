//! Burin on a computer: its window, what its command line asks for, and what it does when the window
//! can't open. The web version has `web.rs` in its place.

use crate::ui::app::App;
use crate::ui::files::recovery;
use crate::ui::startup::Engine;
use crate::ui::{app, crash, settings_io, startup, states};
use crate::{fit_scale, geom, icon, ui, write_png};
use eframe::egui_wgpu::{wgpu, WgpuSetupCreateNew};
use eframe::glow::HasContext;
use std::path::PathBuf;

/// Once the window has been drawn, trying another way of drawing it no longer helps.
static SHOWING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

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

impl Program {
    /// Drawn more than once: this way of drawing works on this computer. The third time says so
    /// in the log, and is when a crash asked for with --test-crash happens.
    #[expect(clippy::panic, reason = "--test-crash asks for exactly this")]
    fn count_frame_drawn(&mut self) {
        self.drawn = self.drawn.saturating_add(1);
        if self.drawn == 3 {
            startup::log(&format!("Drawing: {}", self.engine.word()));
            match self.crash_later.as_deref() {
                Some("panic") => panic!("This is a test of the crash report, asked for with --test-crash"),
                Some("abort") => std::process::abort(),
                _ => {}
            }
        }
    }

    /// The pictures the window itself asks for: one for a report, one of the 3D view to save.
    fn take_pictures_asked_for(&mut self, ctx: &egui::Context) {
        // A picture of the window for a report, which may come to want it.
        if let Some(slot) = self.app.help.report.want_picture.take() {
            ctx.request_screenshot(move |image| {
                if let Ok(mut held) = slot.lock() {
                    *held = Some((*image).clone());
                }
            });
        }
        // Saving a picture of the 3D view from the preview panel.
        if let Some(path) = self.app.model3d.view.save_preview.take() {
            let area = self.app.layout.view_rect;
            let ppp = ctx.pixels_per_point();
            ctx.request_screenshot(move |image| {
                let _ = write_png(&path, &image.region(&area, Some(ppp)));
            });
        }
    }

    /// A frame of a window opened by `--screenshot`: the steps of the carving if asked for, then
    /// the picture, which closes Burin once saved.
    fn screenshot_frame(&mut self, ctx: &egui::Context) {
        self.frames += 1;
        ctx.request_repaint();
        self.carving_step_picture(ctx);
        let carving = self.carve_frames.is_some_and(|(total, done)| done <= total);
        if let Some(path) = self.screenshot.clone().filter(|_| self.frames >= 120 && !self.requested && !carving) {
            self.requested = true;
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

    /// Every few frames, the carving moves on a step and the 3D view is saved as
    /// <picture>-NN.png beside the picture asked for.
    fn carving_step_picture(&mut self, ctx: &egui::Context) {
        if let (Some((total, done)), Some(path)) = (self.carve_frames, self.screenshot.clone()) {
            if done <= total && self.frames >= 40 + done * 10 {
                self.app.model3d.view.carve_to(&self.app.work.doc, done as f64 / total as f64);
                let stem = path.with_extension("");
                let shot = PathBuf::from(format!("{}-{done:02}.png", stem.display()));
                let area = self.app.layout.view_rect;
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
    }
}

impl eframe::App for Program {
    /// Closing normally: nothing to get back next time.
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        crate::ui::files::printing::remove_print_folder();
        if let (Some(data), None, false) = (&self.app.files.data_dir, &self.app.files.unsaved.found, self.app.files.unsaved.left) {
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
        self.count_frame_drawn();
        self.take_pictures_asked_for(&ctx);
        if self.screenshot.is_some() {
            self.screenshot_frame(&ctx);
        }
    }
}

/// What the command line asks for.
struct CommandLine {
    /// `--screenshot`: the picture of the window to save before closing.
    screenshot: Option<PathBuf>,
    /// `--open`: the screen to open on, or the project's file given by the desktop.
    state: Option<String>,
    /// `--renderer`: the way of drawing to use.
    renderer: Option<String>,
    /// `--test-crash`: dies while opening with this way of drawing, or `panic` or `abort` once
    /// running, to try out what happens next.
    test_crash: Option<String>,
}

impl CommandLine {
    /// Reads what Burin was started with.
    fn read() -> Self {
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
        CommandLine { screenshot, state, renderer: asked, test_crash }
    }
}

/// The window's settings for a way of drawing.
pub(super) fn options(engine: Engine, base: eframe::NativeOptions) -> eframe::NativeOptions {
    let mut options = base;
    match engine {
        Engine::Graphics => options.renderer = eframe::Renderer::Wgpu,
        Engine::OpenGl => options.renderer = eframe::Renderer::Glow,
        Engine::Software => {
            options.renderer = eframe::Renderer::Wgpu;
            let mut setup = WgpuSetupCreateNew::without_display_handle();
            setup.native_adapter_selector = Some(std::sync::Arc::new(|adapters, _| {
                adapters
                    .iter()
                    .find(|a| a.get_info().device_type == wgpu::DeviceType::Cpu)
                    .cloned()
                    .ok_or_else(|| "no software drawing on this computer".to_string())
            }));
            options.wgpu_options.wgpu_setup = setup.into();
        }
    }
    options
}

pub(crate) fn main() {
    let command = CommandLine::read();
    let first_copy = startup::claim_session();
    let previous = startup::previous_log();
    let avoid = engines_to_avoid(first_copy, &previous, command.screenshot.is_some());
    if first_copy && (command.screenshot.is_none() || command.state.as_deref() == Some("lasttime")) {
        crash::check_last_run(&previous);
    }
    startup::begin_log();
    startup::log_panics();
    crash::begin_session();
    let Some(reasons) = try_each_engine(&command, &avoid) else {
        return;
    };
    if !SHOWING.load(std::sync::atomic::Ordering::Relaxed) {
        crash::record_no_window(&reasons);
    }
    show_failure(&startup::failure_text(SHOWING.load(std::sync::atomic::Ordering::Relaxed), &reasons));
    startup::log(startup::CLOSED);
    std::process::exit(1);
}

/// The ways of drawing not to try this time, because Burin stopped dead with them before.
/// `picture` when the window is opened only to save a picture.
fn engines_to_avoid(first_copy: bool, previous: &str, picture: bool) -> Vec<Engine> {
    let mut avoid = if first_copy { startup::stopped_before(previous, env!("CARGO_PKG_VERSION")) } else { Vec::new() };
    // And what died while opening before, whatever the version (kept across versions).
    if first_copy && !picture {
        for engine in startup::remembered_failures(startup::died_opening(previous)) {
            if !avoid.contains(&engine) {
                avoid.push(engine);
            }
        }
        // None left to try: try them all again rather than none.
        if startup::attempts(None).iter().all(|e| avoid.contains(e)) {
            avoid.clear();
        }
    }
    avoid
}

/// Opens the window with each way of drawing in turn, until one shows it. Returns nothing when
/// the window was closed normally, or else why each way tried failed.
fn try_each_engine(command: &CommandLine, avoid: &[Engine]) -> Option<Vec<String>> {
    let mut reasons = Vec::new();
    for engine in startup::attempts(command.renderer.as_deref()) {
        if command.renderer.is_none() && avoid.contains(&engine) {
            startup::log(&format!("Avoiding: {}", engine.word()));
            continue;
        }
        startup::log(&format!("Trying: {}", engine.word()));
        let opened = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            open_window(engine, command.screenshot.clone(), command.state.clone(), command.test_crash.as_deref())
        }));
        let reason = match opened {
            Ok(Ok(())) => {
                startup::log(startup::CLOSED);
                return None;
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
    Some(reasons)
}

/// Tells the person in a message box why Burin stopped or could not open.
fn show_failure(text: &str) {
    eprintln!("{text}");
    let answer = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("Burin")
        .set_description(text)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
    startup::log(&format!("Message box closed: {answer:?}"));
}

fn open_window(engine: startup::Engine, screenshot: Option<PathBuf>, state: Option<String>, test_crash: Option<&str>) -> eframe::Result {
    let crash_now = test_crash == Some(engine.word());
    let crash_later = test_crash.filter(|t| matches!(*t, "panic" | "abort")).map(str::to_string);
    let options = options(
        engine,
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_title("Burin")
                .with_icon(icon())
                .with_inner_size([1910.0, 1040.0])
                .with_min_inner_size([900.0, 600.0]),
            ..Default::default()
        },
    );
    eframe::run_native(
        "Burin",
        options,
        Box::new(move |cc| {
            if crash_now {
                // On purpose: nothing below this line can be reached.
                unsafe { std::ptr::null_mut::<u8>().write_volatile(1) };
            }
            crate::ui::theme::load_look();
            ui::setup_style(&cc.egui_ctx);
            note_graphics_card(cc);
            let mut app = app_for_this_window(screenshot.is_some(), state.as_deref());
            open_what_was_asked(&mut app, state);
            let carve_frames = std::env::var("BURIN_CARVE_FRAMES")
                .ok()
                .and_then(|v| v.parse::<u32>().ok())
                .filter(|n| *n > 0 && screenshot.is_some())
                .map(|n| (n, 0));
            Ok(Box::new(Program { app, screenshot, frames: 0, requested: false, engine, drawn: 0, crash_later, carve_frames }))
        }),
    )
}

/// Keeps the name of the graphics card that draws the window, for the log and the reports.
fn note_graphics_card(cc: &eframe::CreationContext<'_>) {
    let adapter = cc
        .wgpu_render_state
        .as_ref()
        .map(|s| s.adapter.get_info())
        .map(|i| format!("{} ({:?}, {:?}, driver {})", i.name, i.backend, i.device_type, i.driver));
    let gl = cc.gl.as_ref().map(|gl| unsafe { gl.get_parameter_string(eframe::glow::RENDERER) });
    if let Some(card) = adapter.or(gl) {
        startup::set_graphics(&card);
    }
}

/// Burin as it starts in a window: this computer's machine files, machines and tools, and where
/// it keeps its reports and its copy of unsaved work. `picture` when the window is opened only
/// to save a picture of `state`.
fn app_for_this_window(picture: bool, state: Option<&str>) -> App {
    // The picture to save has to be the finished one.
    crate::ui::drawing::fontfiles::use_added_fonts();
    let mut app = App::default();
    app.model3d.view.surface.in_background = !picture;
    app.machining.machine_files.restore_posts();
    app.machining.machine_files.restore_machines();
    settings_io::restore_tools(&mut app.work.doc);
    // Pictures for a check shouldn't show this computer's reports, or touch its copy of unsaved work.
    let quiet = picture && state.is_none_or(|s| s != "lasttime");
    app.files.data_dir = if quiet || startup::is_second_copy() { None } else { crate::ui::settings::folder() };
    app
}

/// Opens what the command line asked for: a drawing to import, a project, or one of the screens
/// `--open` knows.
fn open_what_was_asked(app: &mut App, mut state: Option<String>) {
    // For pictures of an imported drawing: a new job of the drawing's size, then the file.
    if let Some(file) = state.as_deref().and_then(|s| s.strip_prefix("import:")) {
        app.new_file();
        app.drawing.in_hand.form = app::LeftForm::None;
        if let Err(why) = app.import_drawing(std::path::Path::new(file)) {
            app.work.notices.message = Some(why);
        }
        if let Some((lo, hi)) = geom::bbox(app.work.doc.vectors.iter().flat_map(|v| v.paths.iter())) {
            app.work.doc.job.set_width((hi[0] - lo[0]).max(1.0) + lo[0].max(0.0));
            app.work.doc.job.set_height((hi[1] - lo[1]).max(1.0) + lo[1].max(0.0));
        }
        state = None;
    }
    match state.as_deref().and_then(|s| s.strip_prefix("project:")) {
        Some(file) => {
            if let Err(why) = app.open_path(file.into()) {
                app.work.notices.message = Some(why);
            }
        }
        None => {
            if let Some(s) = &state {
                states::open_state(app, s);
            }
        }
    }
}
