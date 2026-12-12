//! The web version's files: what the person chose or dropped, what is saved to the downloads, settings kept by the browser.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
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
/// Whether the browser's file picker is open, as far as the page can tell.
static PICKING: AtomicBool = AtomicBool::new(false);
/// How many chosen files the browser is still reading.
static READING: AtomicUsize = AtomicUsize::new(0);

/// What the page waits for from the browser.
pub(super) fn waiting() -> Option<super::Waiting> {
    if READING.load(Ordering::Relaxed) > 0 {
        Some(super::Waiting::Reading)
    } else {
        PICKING.load(Ordering::Relaxed).then_some(super::Waiting::Choice)
    }
}

/// The picker closed without a file: nothing more is waited for.
fn picking_ended() {
    PICKING.store(false, Ordering::Relaxed);
    super::wake();
}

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
        PICKING.store(false, Ordering::Relaxed);
        let Some(files) = chosen.files() else { return super::wake() };
        READING.fetch_add(files.length() as usize, Ordering::Relaxed);
        for i in 0..files.length() {
            let Some(file) = files.get(i) else {
                READING.fetch_sub(1, Ordering::Relaxed);
                continue;
            };
            let name = file.name();
            wasm_bindgen_futures::spawn_local(async move {
                let read = wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await;
                READING.fetch_sub(1, Ordering::Relaxed);
                match read {
                    Ok(buffer) => arrived(keep(&name, js_sys::Uint8Array::new(&buffer).to_vec())),
                    Err(_) => super::wake(),
                }
            });
        }
        super::wake();
    });
    input.set_onchange(Some(on_change.as_ref().unchecked_ref()));
    on_change.forget();
    let on_cancel = Closure::<dyn FnMut()>::new(picking_ended);
    input.set_oncancel(Some(on_cancel.as_ref().unchecked_ref()));
    on_cancel.forget();
    PICKING.store(true, Ordering::Relaxed);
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
    let on_cancel = Closure::<dyn FnMut()>::new(move || {
        gone.remove();
        picking_ended();
    });
    cancel.set_onclick(Some(on_cancel.as_ref().unchecked_ref()));
    on_cancel.forget();
    choose.focus()?;
    Ok(())
}
