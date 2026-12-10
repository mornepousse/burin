//! What differs between the program on a computer and the same program in a web browser.
//!
//! On a computer everything here is the usual thing. In a browser there are no files, no threads and
//! no clock from the system, so: files chosen to open come from the browser's own picker, files
//! saved go to its downloads, work is done in turn instead of side by side, and time comes from the page.

use std::io;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub use web_time::{Instant, SystemTime, UNIX_EPOCH};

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

/// The file dialogs, with the calls Burin makes. In a browser, saving gives a name to download to,
/// and opening shows the browser's picker: what's chosen arrives a moment later, through `picked`.
#[derive(Default)]
pub struct FileDialog {
    #[cfg(not(target_arch = "wasm32"))]
    inner: Option<rfd::FileDialog>,
    /// What kind of file it's about, from the first of its filters.
    #[cfg(not(target_arch = "wasm32"))]
    kind: Option<crate::places::Kind>,
    /// The folder it opens in has been said.
    #[cfg(not(target_arch = "wasm32"))]
    placed: bool,
    #[cfg(target_arch = "wasm32")]
    extensions: Vec<String>,
    #[cfg(target_arch = "wasm32")]
    name: Option<String>,
}

impl FileDialog {
    pub fn new() -> Self {
        // Tests never open a window of the computer's: every pick answers "nothing chosen".
        #[cfg(all(not(target_arch = "wasm32"), test))]
        return FileDialog { inner: None, kind: None, placed: false };
        #[cfg(all(not(target_arch = "wasm32"), not(test)))]
        return FileDialog { inner: Some(rfd::FileDialog::new()), kind: None, placed: false };
        #[cfg(target_arch = "wasm32")]
        return FileDialog::default();
    }

    pub fn add_filter(mut self, name: impl Into<String>, extensions: &[impl ToString]) -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let first = extensions.first().map(|e| crate::places::Kind::of(&e.to_string()));
            self.kind = self.kind.or(first);
            self.inner = self.inner.map(|d| d.add_filter(name, extensions));
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = name.into();
            self.extensions.extend(extensions.iter().map(|e| e.to_string()));
        }
        self
    }

    pub fn set_file_name(mut self, name: impl Into<String>) -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.inner = self.inner.map(|d| d.set_file_name(name));
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.name = Some(name.into());
        }
        self
    }

    #[allow(unused_mut)]
    pub fn set_directory(mut self, dir: impl AsRef<Path>) -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.placed = true;
            self.inner = self.inner.map(|d| d.set_directory(dir));
        }
        #[cfg(target_arch = "wasm32")]
        let _ = dir;
        self
    }

    /// The box, in the folder for its kind of file, and what keeps that folder once it's answered.
    #[cfg(not(target_arch = "wasm32"))]
    fn ready(self) -> Option<(rfd::FileDialog, impl Fn(&Path))> {
        let kind = self.kind;
        let folder = kind.filter(|_| !self.placed).and_then(crate::places::opens_in);
        let inner = self.inner?;
        let inner = match folder {
            Some(f) => inner.set_directory(f),
            None => inner,
        };
        Some((inner, move |file: &Path| {
            if let Some(kind) = kind {
                crate::places::went(kind, file);
            }
        }))
    }

    pub fn pick_file(self) -> Option<PathBuf> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (dialog, keep) = self.ready()?;
            dialog.pick_file().inspect(|f| keep(f))
        }
        #[cfg(target_arch = "wasm32")]
        {
            web::pick(&self.extensions, false);
            None
        }
    }

    pub fn pick_files(self) -> Option<Vec<PathBuf>> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (dialog, keep) = self.ready()?;
            dialog.pick_files().inspect(|f| f.iter().for_each(|f| keep(f)))
        }
        #[cfg(target_arch = "wasm32")]
        {
            web::pick(&self.extensions, true);
            None
        }
    }

    /// A browser can't choose a folder for a program.
    pub fn pick_folder(self) -> Option<PathBuf> {
        #[cfg(not(target_arch = "wasm32"))]
        return self.inner?.pick_folder();
        #[cfg(target_arch = "wasm32")]
        None
    }

    pub fn save_file(self) -> Option<PathBuf> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (dialog, keep) = self.ready()?;
            dialog.save_file().inspect(|f| keep(f))
        }
        #[cfg(target_arch = "wasm32")]
        {
            let ext = self.extensions.first().cloned().unwrap_or_else(|| "txt".into());
            let name = self.name.unwrap_or_else(|| format!("burin.{ext}"));
            Some(PathBuf::from(web::DOWNLOADS).join(name))
        }
    }
}

/// Seconds since 1970, by the computer's clock or, in a browser, the page's.
pub fn seconds_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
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

/// Writes a file. In a browser, a file the person chose to save is downloaded; anything else is kept
/// for as long as the page stays open.
pub fn write(path: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> io::Result<()> {
    #[cfg(not(target_arch = "wasm32"))]
    return std::fs::write(path, contents);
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

/// Runs the computer's `curl` with these options, giving it `input` to send: whether it worked and
/// what it answered, or nothing when it can't be run (a browser runs no programs).
pub fn curl(options: &[&str], input: &[u8]) -> Option<(bool, String)> {
    let mut command = Command::new("curl");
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

/// Whether the computer speaks French to the person: what Windows is set to.
#[cfg(windows)]
pub(crate) fn speaks_french() -> bool {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    // The low ten bits are the language, and 0x0c is French wherever it's spoken.
    unsafe { GetUserDefaultUILanguage() & 0x3ff == 0x0c }
}

/// In a browser: the language the browser asks pages for.
#[cfg(target_arch = "wasm32")]
pub(crate) fn speaks_french() -> bool {
    web_sys::window().and_then(|w| w.navigator().language()).is_some_and(|l| l.starts_with("fr"))
}

#[cfg(not(any(windows, target_arch = "wasm32")))]
pub(crate) fn speaks_french() -> bool {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.is_empty())
        .is_some_and(|value| value.starts_with("fr"))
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

#[cfg(target_arch = "wasm32")]
mod web {
    use std::collections::HashMap;
    use std::io;
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;
    use wasm_bindgen::{closure::Closure, JsCast};

    /// Where files to download are written; a save dialog answers with a name in here.
    pub(super) const DOWNLOADS: &str = "/downloads";
    /// Where files from the person's computer are kept.
    const UPLOADS: &str = "/uploads";

    /// The files this page holds, by path: those the person chose or dropped, and those written.
    static PAGE_FILES: Mutex<Option<HashMap<PathBuf, Vec<u8>>>> = Mutex::new(None);
    /// Files chosen or dropped since the program last asked, waiting for `take_picked`.
    static PICKED_FILES: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

    fn unsupported(path: &Path) -> io::Error {
        io::Error::new(io::ErrorKind::NotFound, format!("{} isn't in this page", path.display()))
    }

    /// A settings file's place in the browser's storage for this site.
    fn stored(path: &Path) -> Option<(web_sys::Storage, String)> {
        let name = path.strip_prefix(super::SETTINGS).ok()?;
        let storage = web_sys::window()?.local_storage().ok()??;
        Some((storage, format!("burin/{}", name.to_string_lossy())))
    }

    pub(super) fn read(path: &Path) -> io::Result<Vec<u8>> {
        if let Some((storage, key)) = stored(path) {
            return storage.get_item(&key).ok().flatten().map(String::into_bytes).ok_or_else(|| unsupported(path));
        }
        PAGE_FILES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .and_then(|f| f.get(path).cloned())
            .ok_or_else(|| unsupported(path))
    }

    pub(super) fn write(path: &Path, contents: &[u8]) -> io::Result<()> {
        if let Some((storage, key)) = stored(path) {
            // Settings are text; anything else stays in the page only.
            if let Ok(text) = std::str::from_utf8(contents) {
                return storage.set_item(&key, text).map_err(|e| io::Error::other(format!("{e:?}")));
            }
        }
        if path.starts_with(DOWNLOADS) {
            let name = path.file_name().map_or("burin".into(), |n| n.to_string_lossy().to_string());
            download(&name, contents).map_err(|e| io::Error::other(format!("{e:?}")))?;
        }
        PAGE_FILES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get_or_insert_with(HashMap::new)
            .insert(path.to_path_buf(), contents.to_vec());
        Ok(())
    }

    pub(super) fn keep(name: &str, bytes: Vec<u8>) -> PathBuf {
        let path = Path::new(UPLOADS).join(name);
        PAGE_FILES.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get_or_insert_with(HashMap::new).insert(path.clone(), bytes);
        path
    }

    pub(super) fn arrived(path: PathBuf) {
        PICKED_FILES.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(path);
        super::wake();
    }

    pub(super) fn take_picked() -> Vec<PathBuf> {
        std::mem::take(&mut *PICKED_FILES.lock().unwrap_or_else(std::sync::PoisonError::into_inner))
    }

    /// Hands the bytes to the browser as a file to save.
    fn download(name: &str, contents: &[u8]) -> Result<(), wasm_bindgen::JsValue> {
        let window = web_sys::window().ok_or("no window")?;
        let document = window.document().ok_or("no document")?;
        let parts = js_sys::Array::new();
        parts.push(&js_sys::Uint8Array::from(contents));
        let options = web_sys::BlobPropertyBag::new();
        options.set_type("application/octet-stream");
        let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &options)?;
        let url = web_sys::Url::create_object_url_with_blob(&blob)?;
        let link: web_sys::HtmlAnchorElement = document.create_element("a")?.dyn_into()?;
        link.set_href(&url);
        link.set_download(name);
        link.click();
        web_sys::Url::revoke_object_url(&url)?;
        Ok(())
    }

    /// Shows the browser's file picker; the files chosen are kept and listed for `take_picked`.
    pub(super) fn pick(extensions: &[String], several: bool) {
        let Some(document) = web_sys::window().and_then(|w| w.document()) else { return };
        let Ok(input) = document.create_element("input").and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().map_err(Into::into)) else {
            return;
        };
        input.set_type("file");
        input.set_multiple(several);
        if !extensions.is_empty() {
            let accept: Vec<String> = extensions.iter().map(|e| format!(".{e}")).collect();
            input.set_accept(&accept.join(","));
        }
        let chosen = input.clone();
        let on_change = Closure::<dyn FnMut()>::new(move || {
            let Some(files) = chosen.files() else { return };
            for i in 0..files.length() {
                let Some(file) = files.get(i) else { continue };
                let name = file.name();
                wasm_bindgen_futures::spawn_local(async move {
                    let Ok(buffer) = wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await else { return };
                    let bytes = js_sys::Uint8Array::new(&buffer).to_vec();
                    arrived(keep(&name, bytes));
                });
            }
        });
        input.set_onchange(Some(on_change.as_ref().unchecked_ref()));
        on_change.forget();
        // Firefox and Safari only open a picker straight from a click, and Burin asks for it a frame
        // after the click. Chromium allows it a moment later; elsewhere a real button on the page
        // takes the click and opens the picker from it.
        let chromium = web_sys::window()
            .and_then(|w| w.navigator().user_agent().ok())
            .is_some_and(|ua| ua.contains("Chrome/") || ua.contains("Chromium/"));
        if chromium || ask_with_button(&document, input.clone(), several).is_err() {
            input.click();
        }
    }

    /// A small box over the page with a real button that opens the picker from its own click.
    fn ask_with_button(document: &web_sys::Document, input: web_sys::HtmlInputElement, several: bool) -> Result<(), wasm_bindgen::JsValue> {
        let body = document.body().ok_or("no body")?;
        let shade: web_sys::HtmlElement = document.create_element("div")?.dyn_into()?;
        shade.set_attribute("style", "position:fixed;inset:0;background:rgba(0,0,0,0.45);display:flex;align-items:center;justify-content:center;z-index:1000;font-family:sans-serif")?;
        let card: web_sys::HtmlElement = document.create_element("div")?.dyn_into()?;
        card.set_attribute("style", "background:#1b1f26;color:#e6e8eb;border:1px solid #2e343d;border-radius:10px;padding:18px 20px;min-width:280px;box-shadow:0 8px 30px rgba(0,0,0,0.5)")?;
        let text: web_sys::HtmlElement = document.create_element("div")?.dyn_into()?;
        text.set_text_content(Some(crate::i18n::tr(if several { "Choose the files to open." } else { "Choose the file to open." })));
        text.set_attribute("style", "margin-bottom:14px;font-size:14px")?;
        let row: web_sys::HtmlElement = document.create_element("div")?.dyn_into()?;
        row.set_attribute("style", "display:flex;gap:10px;justify-content:flex-end")?;
        let button = |label: &str, main: bool| -> Result<web_sys::HtmlElement, wasm_bindgen::JsValue> {
            let b: web_sys::HtmlElement = document.create_element("button")?.dyn_into()?;
            b.set_text_content(Some(label));
            b.set_attribute(
                "style",
                if main {
                    "background:#14a37f;color:#fff;border:0;border-radius:6px;padding:7px 14px;font-size:14px;cursor:pointer"
                } else {
                    "background:#2a3039;color:#e6e8eb;border:0;border-radius:6px;padding:7px 14px;font-size:14px;cursor:pointer"
                },
            )?;
            Ok(b)
        };
        let cancel = button(crate::i18n::tr("Cancel"), false)?;
        let choose = button(crate::i18n::tr("Choose ..."), true)?;
        row.append_child(&cancel)?;
        row.append_child(&choose)?;
        card.append_child(&text)?;
        card.append_child(&row)?;
        shade.append_child(&card)?;
        body.append_child(&shade)?;
        let gone = shade.clone();
        let on_choose = Closure::<dyn FnMut()>::new(move || {
            gone.remove();
            input.click();
        });
        choose.set_onclick(Some(on_choose.as_ref().unchecked_ref()));
        on_choose.forget();
        let gone = shade.clone();
        let on_cancel = Closure::<dyn FnMut()>::new(move || gone.remove());
        cancel.set_onclick(Some(on_cancel.as_ref().unchecked_ref()));
        on_cancel.forget();
        choose.focus()?;
        Ok(())
    }
}
