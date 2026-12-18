//! Reports of what went wrong, kept on this computer. Burin never sends one: the person reads it and
//! decides (`feedback.rs`). They hold what helps to find the fault, never the job or its file names.

#[cfg(not(target_arch = "wasm32"))]
use crate::platform::Instant;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::OnceLock;

mod report;
#[cfg(test)]
mod tests;
mod windows;

pub(super) use report::Report;
#[cfg(not(target_arch = "wasm32"))]
use report::REPORT_FORMAT;

/// The most crash reports kept (a count): past it the oldest go.
const MOST_REPORTS_KEPT: usize = 20;

/// How long a crash report is kept, in days.
const MOST_DAYS_KEPT: u64 = 90;

/// The most crash reports one run writes (a count), so a crash that repeats doesn't fill the folder.
#[cfg(not(target_arch = "wasm32"))]
const MOST_REPORTS_PER_RUN: usize = 5;

/// How many of the last commands used are remembered for a report (a count).
const RECENT_ACTIONS: usize = 32;

/// The most lines of the call stack kept in a report (a count).
#[cfg(not(target_arch = "wasm32"))]
const MOST_FRAMES: usize = 40;

/// The names of the last commands the person used, oldest first.
static RECENT_ACTION_NAMES: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

/// When this run started.
#[cfg(not(target_arch = "wasm32"))]
static STARTED_AT: OnceLock<Instant> = OnceLock::new();

/// How many shapes the open job has, as last told by `set_job` (a count).
static SHAPE_COUNT: AtomicUsize = AtomicUsize::new(0);

/// How many toolpaths the open job has (a count).
static TOOLPATH_COUNT: AtomicUsize = AtomicUsize::new(0);

/// How many moves its toolpaths hold (a count).
static MOVE_COUNT: AtomicU64 = AtomicU64::new(0);

/// How many crash reports this run has written (a count).
#[cfg(not(target_arch = "wasm32"))]
static REPORTS_WRITTEN: AtomicUsize = AtomicUsize::new(0);

/// The reports of Burin stopping by itself, and the window that lists them.
#[derive(Default)]
pub(super) struct CrashState {
    pub open: bool,
    chosen: usize,
    pub(super) unseen: usize,
    pub checked: bool,
}

// ---- What's going on, for when something goes wrong ----

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn begin_session() {
    let _ = STARTED_AT.set(Instant::now());
}

/// Notes something the person did: the name of a command or the kind of control, one of Burin's own
/// words. Never a name from the job (a file, a layer, a piece, a level) and nothing they typed: the
/// report may leave the computer.
pub(super) fn note(action: &str) {
    if let Ok(mut recent) = RECENT_ACTION_NAMES.lock() {
        if recent.len() == RECENT_ACTIONS {
            recent.pop_front();
        }
        recent.push_back(action.to_string());
    }
}

pub(super) fn set_job(shapes: usize, toolpaths: usize, moves: u64) {
    SHAPE_COUNT.store(shapes, Ordering::Relaxed);
    TOOLPATH_COUNT.store(toolpaths, Ordering::Relaxed);
    MOVE_COUNT.store(moves, Ordering::Relaxed);
}

#[cfg(not(target_arch = "wasm32"))]
fn job_now() -> String {
    format!(
        "{} shapes, {} toolpaths, {} moves",
        SHAPE_COUNT.load(Ordering::Relaxed),
        TOOLPATH_COUNT.load(Ordering::Relaxed),
        MOVE_COUNT.load(Ordering::Relaxed)
    )
}

// ---- Keeping private things out ----

#[cfg(not(target_arch = "wasm32"))]
/// The person's home folder says who they are, and it turns up in paths.
pub(super) fn without_home(text: &str) -> String {
    let mut out = text.to_string();
    for name in ["HOME", "USERPROFILE"] {
        if let Some(home) = std::env::var_os(name).map(|h| h.to_string_lossy().to_string()).filter(|h| h.len() > 1) {
            out = out.replace(&home, "~");
        }
    }
    out
}

#[cfg(not(target_arch = "wasm32"))]
/// Every absolute path in `text` (`/…`, `~/…`, `C:\…`, `\\server\…`) becomes `<path>`: a panic's message
/// may quote a file of the person, and the report can be sent away.
pub(super) fn without_paths(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let starts_word = i == 0 || chars[i - 1].is_whitespace() || "'\"`([{<=,;".contains(chars[i - 1]);
        if starts_word && path_starts_at(&chars[i..]) {
            out.push_str("<path>");
            // A path may hold spaces: it runs to the quote or bracket that closes the one before it,
            // else to the end of the line.
            let closing = if i == 0 { None } else { closer_of(chars[i - 1]) };
            while i < chars.len() && chars[i] != '\n' && Some(chars[i]) != closing {
                i += 1;
            }
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// The quote or bracket that closes `opener`, if it is one.
#[cfg(not(target_arch = "wasm32"))]
fn closer_of(opener: char) -> Option<char> {
    match opener {
        '\'' | '"' | '`' => Some(opener),
        '(' => Some(')'),
        '[' => Some(']'),
        '{' => Some('}'),
        '<' => Some('>'),
        _ => None,
    }
}

/// Whether an absolute path begins here.
#[cfg(not(target_arch = "wasm32"))]
fn path_starts_at(c: &[char]) -> bool {
    let next = |n: usize| c.get(n).copied().unwrap_or(' ');
    match c[0] {
        '/' => !next(1).is_whitespace(),
        '~' => matches!(next(1), '/' | '\\'),
        '\\' => next(1) == '\\',
        d => d.is_ascii_alphabetic() && next(1) == ':' && matches!(next(2), '\\' | '/'),
    }
}

#[cfg(not(target_arch = "wasm32"))]
/// A panic's backtrace with the machinery of panicking left out.
fn clean_frames(raw: &str) -> Vec<String> {
    let mut frames: Vec<String> = Vec::new();
    for line in raw.lines() {
        let line = line.trim();
        if let Some(place) = line.strip_prefix("at ") {
            if let Some(last) = frames.last_mut() {
                last.push_str(&format!(" ({})", without_home(place)));
            }
        } else if let Some((number, symbol)) = line.split_once(": ") {
            if number.chars().all(|c| c.is_ascii_digit()) {
                frames.push(symbol.to_string());
            }
        }
    }
    // Everything up to the panic itself is the machinery of panicking, and of this report.
    let machinery = [
        "record_panic",
        "PanicHookInfo",
        "panic_with_hook",
        "rust_panic",
        "panic_handler",
        "begin_panic",
        "rust_begin_unwind",
        "__rust_end_short_backtrace",
        "core::panicking",
    ];
    if let Some(last) = frames.iter().rposition(|f| machinery.iter().any(|m| f.contains(m))) {
        frames.drain(..=last);
    }
    frames.truncate(MOST_FRAMES);
    frames
}

#[cfg(not(target_arch = "wasm32"))]
/// The same fault gives the same mark, whatever numbers are in its message.
fn signature(kind: &str, location: &str, message: &str) -> String {
    let mut hash: u32 = 0x811c9dc5;
    for b in format!("{kind}|{location}|{message}").bytes().filter(|b| !b.is_ascii_digit()) {
        hash ^= u32::from(b);
        hash = hash.wrapping_mul(0x01000193);
    }
    format!("{hash:08x}")
}

// ---- Dates, with no library for them ----

/// `2026-11-07 09:00:00` in universal time.
pub(super) fn stamp(seconds: u64) -> String {
    let (days, rest) = (seconds / 86400, seconds % 86400);
    // Days to a date in the Gregorian calendar, counting years from March.
    let z = days as i64 + 719468;
    let era = z.div_euclid(146097);
    let day_of_era = z.rem_euclid(146097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36524 - day_of_era / 146096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 { shifted + 3 } else { shifted - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}", rest / 3600, rest / 60 % 60, rest % 60)
}

// ---- The folder of reports ----

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn folder() -> Option<PathBuf> {
    crate::ui::settings::file("crashes")
}

pub(super) fn list_in(dir: &Path) -> Vec<Report> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<Report> = entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| {
            let text = crate::platform::read_to_string(e.path()).ok()?;
            let mut report: Report = serde_json::from_str(&text).ok()?;
            report.file = e.path();
            Some(report)
        })
        .collect();
    out.sort_by(|a, b| b.last_seen.cmp(&a.last_seen));
    out
}

fn write(report: &Report) {
    if let Ok(text) = serde_json::to_string_pretty(report) {
        let _ = crate::platform::write(&report.file, text);
    }
}

/// Keeps a report: a fault seen before only counts up. Old ones go when there are too many.
pub(super) fn save_in(dir: &Path, mut report: Report, now: u64) -> PathBuf {
    let _ = std::fs::create_dir_all(dir);
    let existing = list_in(dir);
    let when = stamp(now);
    if let Some(mut same) = existing.iter().find(|r| r.signature == report.signature).cloned() {
        same.count += 1;
        same.last_seen = when;
        same.seen = false;
        same.seconds_running = report.seconds_running;
        same.recent_actions = std::mem::take(&mut report.recent_actions);
        same.job = report.job;
        same.version = report.version;
        write(&same);
        return same.file;
    }
    report.count = 1;
    report.first_seen.clone_from(&when);
    report.last_seen.clone_from(&when);
    let name = format!("{}-{}.json", when.replace([' ', ':', '-'], ""), report.signature);
    report.file = dir.join(name);
    write(&report);
    tidy_in(dir, now);
    report.file
}

/// Too many or too old: the oldest go first.
fn tidy_in(dir: &Path, now: u64) {
    let cutoff = stamp(now.saturating_sub(MOST_DAYS_KEPT * 86400));
    for (i, report) in list_in(dir).iter().enumerate() {
        if i >= MOST_REPORTS_KEPT || report.last_seen < cutoff {
            let _ = std::fs::remove_file(&report.file);
        }
    }
}

pub(super) fn mark_seen(reports: &mut [Report]) {
    for r in reports.iter_mut().filter(|r| !r.seen) {
        r.seen = true;
        write(r);
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn base_report(kind: &str, message: &str, location: &str) -> Report {
    let recent = RECENT_ACTION_NAMES.try_lock().map(|r| r.iter().cloned().collect()).unwrap_or_default();
    Report {
        format: REPORT_FORMAT.to_string(),
        kind: kind.to_string(),
        signature: signature(kind, location, message),
        message: without_paths(&without_home(message)),
        location: without_home(location),
        version: env!("CARGO_PKG_VERSION").to_string(),
        system: crate::ui::startup::system_line(),
        graphics: crate::ui::startup::graphics_line(),
        seconds_running: STARTED_AT.get().map_or(0, |s| s.elapsed().as_secs()),
        recent_actions: recent,
        job: job_now(),
        ..Default::default()
    }
}

#[cfg(not(target_arch = "wasm32"))]
/// Called as a panic happens. Nothing here may panic in turn.
pub(super) fn record_panic(info: &std::panic::PanicHookInfo<'_>) {
    if REPORTS_WRITTEN.fetch_add(1, Ordering::Relaxed) >= MOST_REPORTS_PER_RUN {
        return;
    }
    let Some(dir) = folder() else { return };
    let message = crate::ui::startup::panic_text(info.payload());
    let location = info.location().map_or(String::new(), |l| l.to_string());
    let mut report = base_report("panic", &message, &location);
    report.thread = std::thread::current().name().unwrap_or("unnamed").to_string();
    report.backtrace = clean_frames(&std::backtrace::Backtrace::force_capture().to_string());
    save_in(&dir, report, crate::platform::seconds_now());
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn record_no_window(reasons: &[String]) {
    let Some(dir) = folder() else { return };
    save_in(&dir, base_report("no_window", &reasons.join("\n"), ""), crate::platform::seconds_now());
}

#[cfg(not(target_arch = "wasm32"))]
/// What the last start's log says about how it ended, if it ended badly: it says so itself when it
/// closes, so a log without that line belongs to a program that died. A panic was reported as it
/// happened. Logs from another version aren't compared.
fn died_last_time(log: &str, version: &str) -> Option<Report> {
    let mut lines = log.lines();
    if !lines.next()?.starts_with(&format!("Burin {version} ")) {
        return None;
    }
    let lines: Vec<&str> = lines.collect();
    if lines.iter().any(|l| *l == crate::ui::startup::CLOSED || l.starts_with("Crash: ")) {
        return None;
    }
    let native = lines.iter().find(|l| l.starts_with("Crash outside")).map(|l| l.to_string());
    let last = lines.iter().rev().find(|l| !l.starts_with("Crash outside")).unwrap_or(&"").to_string();
    let drawing = lines.iter().any(|l| l.starts_with("Drawing: "));
    let message = native.clone().unwrap_or_else(|| {
        if drawing { "Burin ended without saying why while it was running (a crash in the system or a graphics driver, the program being killed, or the computer shutting down).".to_string() } else { "Burin ended without saying why while it was opening.".to_string() }
    });
    let graphics = lines.iter().find_map(|l| l.strip_prefix("Graphics card: ")).unwrap_or("").to_string();
    let system = lines.iter().find_map(|l| l.strip_prefix("System: ")).unwrap_or("").to_string();
    let location = if drawing { "while running".to_string() } else { format!("opening: {last}") };
    Some(Report {
        format: REPORT_FORMAT.to_string(),
        kind: "unclean_exit".to_string(),
        signature: signature("unclean_exit", &location, &message),
        message: without_paths(&without_home(&message)),
        location,
        last_step: without_home(&last),
        version: version.to_string(),
        system,
        graphics,
        ..Default::default()
    })
}

#[cfg(not(target_arch = "wasm32"))]
/// To be called before the new log starts, and only by the one copy of the program running.
pub(super) fn check_last_run(log: &str) {
    if let (Some(dir), Some(report)) = (folder(), died_last_time(log, env!("CARGO_PKG_VERSION"))) {
        save_in(&dir, report, crate::platform::seconds_now());
    }
}
