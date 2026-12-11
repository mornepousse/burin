//! The program's settings: one small text or JSON file for each, all in one folder. Everything
//! that keeps a setting reads and writes it here, by the file's name.

use crate::platform::SETTINGS;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Settings that are places on a computer: nothing to keep in a browser.
const ONLY_ON_A_COMPUTER: [&str; 5] = ["spelling.json", "folders.json", "recent.txt", "clipart-folders.txt", "post-processors.txt"];

/// What to tell the person about something that couldn't be kept, until it is told.
static TROUBLE: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// What has been told, by subject: once is enough.
static TROUBLE_TOLD: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The folder where the program keeps its settings.
pub(super) fn folder() -> Option<PathBuf> {
    if crate::platform::WEB {
        // Kept by the browser for this site.
        return Some(PathBuf::from(SETTINGS));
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
pub(super) fn file(name: &str) -> Option<PathBuf> {
    folder().map(|f| f.join(name))
}

/// What was kept as `name`, if anything. Nothing in tests.
pub(super) fn read(name: &str) -> Option<String> {
    crate::platform::read_to_string(file(name).filter(|_| kept(name))?).ok()
}

/// Keeps `text` as `name`. Nothing in tests. When it can't be written, `trouble` says so.
pub(super) fn write(name: &str, text: impl AsRef<[u8]>) {
    let Some(place) = file(name).filter(|_| kept(name)) else { return };
    let made = folder().map_or(Ok(()), crate::platform::create_folder);
    if let Err(e) = made.and_then(|()| crate::platform::write(place, text)) {
        note_trouble(&e.to_string());
    }
}

/// `value` kept as `name`, in JSON.
pub(super) fn write_json(name: &str, value: &impl serde::Serialize) {
    match serde_json::to_string_pretty(value) {
        Ok(text) => write(name, text),
        Err(e) => note_trouble(&e.to_string()),
    }
}

/// What was kept as `name` in JSON, if anything. When it can't be read, a copy is set aside, so that
/// keeping new settings doesn't lose what it held, and the person is told.
pub(super) fn read_json<T: serde::de::DeserializeOwned>(name: &str) -> Option<T> {
    let text = read(name)?;
    match serde_json::from_str(&text) {
        Ok(value) => Some(value),
        Err(e) => {
            let aside = format!("{name}.unreadable");
            write(&aside, &text);
            let said =
                tf!("The settings kept in {} can't be read ({}): Burin starts without them. They are set aside as {}.", name, e, aside);
            tell(name, said);
            None
        }
    }
}

/// Tells the person `what` went wrong about `subject`, the first time only. May be called from any thread.
pub(super) fn tell(subject: &str, what: String) {
    let mut said = locked(&TROUBLE_TOLD);
    if !said.iter().any(|s| s == subject) {
        said.push(subject.to_string());
        locked(&TROUBLE).push(what);
    }
}

/// What went wrong keeping something, to be told: each once, the first time.
pub(super) fn trouble() -> Option<String> {
    let mut waiting = locked(&TROUBLE);
    (!waiting.is_empty()).then(|| waiting.remove(0))
}

fn kept(name: &str) -> bool {
    let only_there = crate::platform::WEB && ONLY_ON_A_COMPUTER.contains(&name);
    !cfg!(test) && !only_there
}

fn note_trouble(why: &str) {
    tell(
        "settings",
        tf!("Burin can't keep its settings on this computer ({}). What you change in them will be forgotten when it closes.", why),
    );
}

fn locked(list: &Mutex<Vec<String>>) -> MutexGuard<'_, Vec<String>> {
    list.lock().unwrap_or_else(PoisonError::into_inner)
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
