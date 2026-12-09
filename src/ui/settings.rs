//! The program's settings: one small text or JSON file for each, all in one folder. Everything
//! that keeps a setting reads and writes it here, by the file's name.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// Settings that are places on a computer: nothing to keep in a browser.
const ONLY_ON_A_COMPUTER: [&str; 3] = ["recent.txt", "clipart-folders.txt", "post-processors.txt"];

/// What to tell the person about settings that couldn't be written, until it is told.
static TROUBLE: Mutex<Option<String>> = Mutex::new(None);
/// It has been said once: that is enough.
static SAID: AtomicBool = AtomicBool::new(false);

/// The folder where the program keeps its settings.
pub fn folder() -> Option<PathBuf> {
    if crate::platform::WEB {
        // Kept by the browser for this site.
        return Some(PathBuf::from(crate::platform::SETTINGS));
    }
    // Tests keep their settings in a folder of their own, never the person's.
    if cfg!(test) {
        return Some(std::env::temp_dir().join(format!("burin-tests-{}", std::process::id())));
    }
    // Windows keeps a program's settings in a place of its own.
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    }?;
    Some(base.join("burin"))
}

/// Where the setting kept as `name` is.
pub fn file(name: &str) -> Option<PathBuf> {
    folder().map(|f| f.join(name))
}

fn kept(name: &str) -> bool {
    let only_there = crate::platform::WEB && ONLY_ON_A_COMPUTER.contains(&name);
    !cfg!(test) && !only_there
}

/// What was kept as `name`, if anything. Nothing in tests.
pub fn read(name: &str) -> Option<String> {
    crate::platform::read_to_string(file(name).filter(|_| kept(name))?).ok()
}

/// Keeps `text` as `name`. Nothing in tests. When it can't be written, `trouble` says so.
pub fn write(name: &str, text: impl AsRef<[u8]>) {
    let Some(place) = file(name).filter(|_| kept(name)) else { return };
    let made = folder().map_or(Ok(()), crate::platform::create_folder);
    if let Err(e) = made.and_then(|()| crate::platform::write(place, text)) {
        note_trouble(&e.to_string());
    }
}

/// `value` kept as `name`, in JSON.
pub fn write_json(name: &str, value: &impl serde::Serialize) {
    match serde_json::to_string_pretty(value) {
        Ok(text) => write(name, text),
        Err(e) => note_trouble(&e.to_string()),
    }
}

fn note_trouble(why: &str) {
    if SAID.swap(true, Ordering::Relaxed) {
        return;
    }
    let said = tf!("Burin can't keep its settings on this computer ({}). What you change in them will be forgotten when it closes.", why);
    *TROUBLE.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(said);
}

/// What went wrong keeping the settings, to be told: once, the first time.
pub fn trouble() -> Option<String> {
    TROUBLE.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take()
}

#[cfg(test)]
mod tests {
    #[test]
    fn settings_that_cant_be_kept_are_said_once() {
        super::note_trouble("disk full");
        super::note_trouble("disk full");
        assert!(super::trouble().is_some_and(|t| t.contains("disk full")));
        super::note_trouble("disk full");
        assert_eq!(super::trouble(), None);
    }
}
