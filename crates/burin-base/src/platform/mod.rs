//! What differs between the program on a computer and the same program in a web browser.
//!
//! On a computer everything here is the usual thing. In a browser there are no files, no threads and
//! no clock from the system, so: files chosen to open come from the browser's own picker, files
//! saved go to its downloads, work is done in turn instead of side by side, and time comes from the page.

pub use clock::{now_strings, seconds_now};
pub use file_dialog::FileDialog;
pub use named_file::{read_named, LARGEST_MODEL_BYTES, LARGEST_PICTURE_BYTES, LARGEST_TEXT_BYTES};
pub use private_folder::{private_folder, write_new};
pub use web_time::{Instant, SystemTime, UNIX_EPOCH};

use std::io;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

mod clock;
mod file_dialog;
mod named_file;
pub mod places;
mod private_folder;
mod system_programs;
#[cfg(test)]
mod tests;
#[cfg(target_arch = "wasm32")]
mod web;

/// In the web version, where settings files are: the browser keeps them for the site, in its local storage.
pub const SETTINGS: &str = "/settings";

/// True in the web version.
pub const WEB: bool = cfg!(target_arch = "wasm32");

/// How to ask for a new frame, once the program has said (`set_waker`).
static WAKER: std::sync::Mutex<Option<Box<dyn Fn() + Send + Sync>>> = std::sync::Mutex::new(None);

#[cfg(target_arch = "wasm32")]
pub struct InTurn;

#[cfg(target_arch = "wasm32")]
impl InTurn {
    pub fn spawn<F: FnOnce()>(&self, f: F) {
        f()
    }
}

/// How many threads to share work between. Always one in a browser, where none can be started.
pub fn threads(leave_one: bool) -> usize {
    if WEB {
        return 1;
    }
    let all = std::thread::available_parallelism().map_or(4, |n| n.get());
    if leave_one {
        all.saturating_sub(1).max(1)
    } else {
        all
    }
}

/// Work shared between threads that all end before this returns. In a browser, each piece is done in turn.
#[cfg(not(target_arch = "wasm32"))]
pub use std::thread::scope;

#[cfg(target_arch = "wasm32")]
pub fn scope<R>(f: impl FnOnce(&InTurn) -> R) -> R {
    f(&InTurn)
}

/// Runs `f` on its own thread, or right away in a browser.
pub fn spawn(f: impl FnOnce() + Send + 'static) {
    #[cfg(not(target_arch = "wasm32"))]
    std::thread::spawn(f);
    #[cfg(target_arch = "wasm32")]
    f();
}

/// The file is written under a name beside it, then renamed to it, which replaces the old one whole.
#[cfg(not(target_arch = "wasm32"))]
fn write_beside_then_rename(path: &Path, contents: &[u8]) -> io::Result<()> {
    let mut beside = path.as_os_str().to_owned();
    beside.push(".burin-writing");
    let beside = PathBuf::from(beside);
    let written = std::fs::write(&beside, contents).and_then(|()| std::fs::rename(&beside, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&beside);
    }
    written
}

/// Reads a file. In a browser, only files the person chose or dropped on the page are there.
pub fn read(path: impl AsRef<Path>) -> io::Result<Vec<u8>> {
    #[cfg(not(target_arch = "wasm32"))]
    return std::fs::read(path);
    #[cfg(target_arch = "wasm32")]
    return web::read(path.as_ref());
}

pub fn read_to_string(path: impl AsRef<Path>) -> io::Result<String> {
    String::from_utf8(read(path)?).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// Writes a file. On a computer it is written beside first, then put in place in one step: a full
/// disk or a crash part way leaves the file as it was, never half written. In a browser, a file the
/// person chose to save is downloaded; anything else is kept for as long as the page stays open.
pub fn write(path: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> io::Result<()> {
    #[cfg(not(target_arch = "wasm32"))]
    return write_beside_then_rename(path.as_ref(), contents.as_ref());
    #[cfg(target_arch = "wasm32")]
    return web::write(path.as_ref(), contents.as_ref());
}

/// Makes a folder, and those it is in. Nothing to make in a browser, which has none.
pub fn create_folder(path: impl AsRef<Path>) -> io::Result<()> {
    if WEB {
        return Ok(());
    }
    std::fs::create_dir_all(path)
}

/// The program that shows a folder in the computer's own file window, by its full path on Windows.
pub fn file_window_program() -> PathBuf {
    system_programs::file_window_here()
}

/// Runs the computer's `curl` with these options, giving it `input` to send: whether it worked and
/// what it answered, or nothing when it can't be run (a browser runs no programs).
pub fn curl(options: &[&str], input: &[u8]) -> Option<(bool, String)> {
    let mut command = Command::new(system_programs::curl_here());
    command.args(["-A", concat!("Burin/", env!("CARGO_PKG_VERSION"))]).args(options);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window flashing up.
        command.creation_flags(0x0800_0000);
    }
    let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    if let Some(mut pipe) = child.stdin.take() {
        // When it can't be given what to send, its answer says so.
        let _ = pipe.write_all(input);
    }
    let out = child.wait_with_output().ok()?;
    Some((out.status.success(), String::from_utf8_lossy(&out.stdout).into_owned()))
}

/// What the web version is waiting for from the browser, so that the page can say it is busy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waiting {
    /// The browser's file picker is open.
    Choice,
    /// Files chosen are being read by the browser.
    Reading,
}

/// What the browser is still to hand over, if anything. Never anything on a computer, where a file
/// is chosen and read while the program waits.
pub fn waiting() -> Option<Waiting> {
    #[cfg(target_arch = "wasm32")]
    return web::waiting();
    #[cfg(not(target_arch = "wasm32"))]
    None
}

/// Files chosen in the browser's picker since the last call, kept so they can be read.
pub fn picked() -> Vec<PathBuf> {
    #[cfg(target_arch = "wasm32")]
    return web::take_picked();
    #[cfg(not(target_arch = "wasm32"))]
    Vec::new()
}

/// Keeps a file dropped on the page, read by the program, to arrive through `picked`. Only for the
/// web version: on a computer a dropped file is already on disk.
pub fn keep_dropped(name: &str, bytes: Vec<u8>) {
    #[cfg(target_arch = "wasm32")]
    web::arrived(web::keep(name, bytes));
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (name, bytes);
}

/// Says how to ask for a new frame when something arrives from outside, such as a file picked in
/// the browser. The program says how: the core knows nothing of the window.
pub fn set_waker(wake: impl Fn() + Send + Sync + 'static) {
    *WAKER.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Box::new(wake));
}

// Only the web version has anything arriving from outside.
#[cfg(target_arch = "wasm32")]
fn wake() {
    if let Some(wake) = WAKER.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref() {
        wake();
    }
}
