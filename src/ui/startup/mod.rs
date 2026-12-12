//! Starting the window on whatever the computer can do, and saying why when it can't: a released
//! Windows program has no console, so anything not shown here would just look like nothing happening.

#[cfg(not(target_arch = "wasm32"))]
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

#[cfg(test)]
mod tests;

#[cfg(not(target_arch = "wasm32"))]
/// Written when the program closes normally: a log without it belongs to one that died.
pub(super) const CLOSED: &str = "Closed.";

/// Another copy is running, and the log is that copy's.
static SECOND_COPY: AtomicBool = AtomicBool::new(false);

/// Held while the program runs. The system lets it go however the program ends.
#[cfg(not(target_arch = "wasm32"))]
static SESSION: Mutex<Option<std::fs::File>> = Mutex::new(None);

/// The graphics card as recorded at start, for About and for reports.
static GRAPHICS: Mutex<String> = Mutex::new(String::new());

#[cfg(not(target_arch = "wasm32"))]
/// The ways of drawing the window, tried in this order. Older graphics cards often have no Direct3D 12
/// or recent OpenGL but do have older OpenGL; the last one needs no graphics card at all.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Engine {
    Graphics,
    OpenGl,
    Software,
}

#[cfg(not(target_arch = "wasm32"))]
impl Engine {
    pub(super) fn word(self) -> &'static str {
        match self {
            Engine::Graphics => "graphics",
            Engine::OpenGl => "opengl",
            Engine::Software => "software",
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
/// What to try: all of them, or only the one asked for on the command line.
pub(super) fn attempts(asked: Option<&str>) -> Vec<Engine> {
    let all = [Engine::Graphics, Engine::OpenGl, Engine::Software];
    match asked {
        Some(word) => all.into_iter().filter(|e| e.word() == word).collect(),
        None => all.to_vec(),
    }
}

#[cfg(not(target_arch = "wasm32"))]
/// Whether this is the only copy running. If it isn't, it leaves the log and the reports alone.
pub(super) fn claim_session() -> bool {
    let Some(file) = crate::ui::settings::file("session.lock") else { return true };
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let Ok(lock) = std::fs::OpenOptions::new().create(true).write(true).truncate(false).open(file) else { return true };
    let first = lock.try_lock().is_ok();
    if first {
        if let Ok(mut held) = SESSION.lock() {
            *held = Some(lock);
        }
    } else {
        SECOND_COPY.store(true, Ordering::Relaxed);
    }
    first
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn is_second_copy() -> bool {
    SECOND_COPY.load(Ordering::Relaxed)
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn set_graphics(card: &str) {
    log(&format!("Graphics card: {card}"));
    if let Ok(mut g) = GRAPHICS.lock() {
        *g = card.to_string();
    }
}

pub(super) fn graphics_line() -> String {
    GRAPHICS.try_lock().map_or(String::new(), |g| g.clone())
}

/// How the 3D view is drawn, said in About (through the
/// system's OpenGL, or in software). `card` is what was recorded at start: wgpu's
/// "name (backend, device type, driver ...)", or OpenGL's renderer name.
pub(super) fn drawing_name(card: &str, web: bool) -> String {
    if web {
        return "WebGL".into();
    }
    let lower = card.to_ascii_lowercase();
    if lower.contains(", cpu,") || ["llvmpipe", "softpipe", "swiftshader", "software"].iter().any(|s| lower.contains(s)) {
        return crate::i18n::tr("software drawing").into();
    }
    // wgpu names its backend first inside the brackets.
    if let Some(inside) = card.split_once(" (").map(|(_, rest)| rest) {
        let backend = inside.split(',').next().unwrap_or("").trim();
        match backend {
            "Vulkan" | "Metal" => return backend.into(),
            "Dx12" => return "DirectX 12".into(),
            "Gl" => return "OpenGL".into(),
            _ => {}
        }
    }
    "OpenGL".into()
}

#[cfg(not(target_arch = "wasm32"))]
/// The ways of drawing that stopped the program dead when it last started, read from the log it left.
/// A driver can crash the whole program, leaving nothing to fall back from: the next start avoids it.
/// A new version tries them all again.
pub(super) fn stopped_before(log: &str, version: &str) -> Vec<Engine> {
    let all = [Engine::Graphics, Engine::OpenGl, Engine::Software];
    let named = |word: &str| all.into_iter().find(|e| e.word() == word);
    let mut lines = log.lines();
    if !lines.next().is_some_and(|first| first.starts_with(&format!("Burin {version} "))) {
        return Vec::new();
    }
    let mut avoid: Vec<Engine> = Vec::new();
    let mut trying = None;
    for line in lines {
        if let Some(e) = line.strip_prefix("Avoiding: ").and_then(named) {
            avoid.push(e);
        } else if let Some(e) = line.strip_prefix("Trying: ").and_then(named) {
            trying = Some(e);
        } else if line.starts_with("Drawing: ") || trying.is_some_and(|e| line.starts_with(&format!("{}: ", e.word()))) {
            trying = None;
        }
    }
    avoid.extend(trying);
    // All of them failed: nothing is lost by trying again from the start.
    if all.iter().all(|e| avoid.contains(e)) {
        avoid.clear();
    }
    avoid
}

#[cfg(not(target_arch = "wasm32"))]
/// What the last start left behind, for choosing how to start now. To be read before `begin_log`.
/// The way of drawing that was being tried when the program died while opening, whatever version
/// wrote the log: the last "Trying:" with no "Drawing:" after it.
pub(super) fn died_opening(log: &str) -> Option<Engine> {
    let all = [Engine::Graphics, Engine::OpenGl, Engine::Software];
    let mut trying = None;
    for line in log.lines() {
        if let Some(e) = line.strip_prefix("Trying: ").and_then(|w| all.into_iter().find(|e| e.word() == w)) {
            trying = Some(e);
        } else if line.starts_with("Drawing: ") || trying.is_some_and(|e| line.starts_with(&format!("{}: ", e.word()))) {
            trying = None;
        }
    }
    trying
}

#[cfg(not(target_arch = "wasm32"))]
/// The ways of drawing that stopped the program dead while opening on this computer, kept across
/// versions (a file of their own): a new version used to try them all again, so a driver that
/// crashes one of them crashed the first start of every version (the person's Windows 10 with an
/// Intel HD 520). `died` is added; when all of them are in, the list starts again.
pub(super) fn remembered_failures(died: Option<Engine>) -> Vec<Engine> {
    let all = [Engine::Graphics, Engine::OpenGl, Engine::Software];
    let file = crate::ui::settings::file("drawing-failures.txt");
    let text = file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
    let mut list: Vec<Engine> = text.lines().filter_map(|w| all.into_iter().find(|e| e.word() == w.trim())).collect();
    if let Some(e) = died.filter(|e| !list.contains(e)) {
        list.push(e);
    }
    if all.iter().all(|e| list.contains(e)) {
        list.clear();
    }
    if let Some(f) = file {
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = crate::platform::write(f, list.iter().map(|e| format!("{}\n", e.word())).collect::<String>());
    }
    list
}

pub(super) fn previous_log() -> String {
    log_file().and_then(|f| crate::platform::read_to_string(f).ok()).unwrap_or_default()
}

#[cfg(not(target_arch = "wasm32"))]
/// A new log for this start, naming the program and the system.
pub(super) fn begin_log() {
    let Some(file) = log_file() else { return };
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = crate::platform::write(
        file,
        format!("Burin {} on {} {}\n", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH),
    );
    log(&system_line());
    #[cfg(windows)]
    native_crash::catch();
}

/// The system and what the processor can do, as much as the program can tell.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn system_line() -> String {
    #[cfg(windows)]
    let system = native_crash::windows_version();
    #[cfg(not(windows))]
    let system = std::env::consts::OS.to_string();
    let cores = std::thread::available_parallelism().map_or(0, |n| n.get());
    #[cfg(target_arch = "x86_64")]
    let extras = format!("sse4.2 {}, avx2 {}", std::arch::is_x86_feature_detected!("sse4.2"), std::arch::is_x86_feature_detected!("avx2"));
    #[cfg(not(target_arch = "x86_64"))]
    let extras = String::new();
    format!("System: {system}, {cores} threads, {extras}")
}

/// In a page: the browser, as it names itself, and how many threads the computer has.
#[cfg(target_arch = "wasm32")]
pub(super) fn system_line() -> String {
    let navigator = web_sys::window().map(|w| w.navigator());
    let browser = navigator.as_ref().and_then(|n| n.user_agent().ok()).unwrap_or_default();
    let cores = navigator.map_or(0.0, |n| n.hardware_concurrency());
    format!("System: web browser, {cores} threads, {browser}")
}

/// A crash outside the program's own code, in a graphics driver say, ends it with no message at all.
#[cfg(windows)]
mod native_crash;

#[cfg(not(target_arch = "wasm32"))]
/// Written straight away, so the last line tells how far it got even if the program dies suddenly.
pub(super) fn log(line: &str) {
    if let Some(mut f) = log_file().and_then(|file| std::fs::OpenOptions::new().append(true).create(true).open(file).ok()) {
        let _ = writeln!(f, "{line}");
    }
}

#[cfg(not(target_arch = "wasm32"))]
/// Keeps the reason for a crash, which would otherwise go to a console nobody can see.
pub(super) fn log_panics() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log(&format!("Crash: {}", crate::ui::crash::without_home(&info.to_string())));
        crate::ui::crash::record_panic(info);
        before(info);
    }));
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn panic_text(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| crate::i18n::tr("it stopped unexpectedly").to_string())
}

#[cfg(not(target_arch = "wasm32"))]
/// The message for someone whose program didn't open, with what they can do and what to send on.
pub(super) fn failure_text(started: bool, reasons: &[String]) -> String {
    let where_to = log_file().map_or(String::new(), |f| tf!("\n\nThis is also saved in:\n{}", f.display()));
    let (heading, advice) = if started {
        (crate::i18n::tr("Burin stopped unexpectedly."), crate::i18n::tr("Unsaved work may be lost."))
    } else {
        (
            crate::i18n::tr("Burin could not open its window."),
            crate::i18n::tr("This usually comes from the graphics card's driver. Updating it from the maker's website often fixes this."),
        )
    };
    format!("{heading}\n\n{advice}\n\n{}{where_to}", reasons.join("\n"))
}

fn log_file() -> Option<PathBuf> {
    if SECOND_COPY.load(Ordering::Relaxed) {
        return None;
    }
    crate::ui::settings::file("startup-log.txt")
}
