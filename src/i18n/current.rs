//! Which language the program is in.

use super::computer::computer_language;
use super::Lang;
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};

thread_local! {
    /// The language a thread keeps for itself, which comes before the program's: tests run side by
    /// side and each keeps its own.
    static OF_THIS_THREAD: Cell<Option<Lang>> = const { Cell::new(None) };
}

/// The place in the list of the whole program's language: one for all, so threads working in the
/// background write in it too.
static OF_THE_PROGRAM: AtomicUsize = AtomicUsize::new(0);

pub fn language() -> Lang {
    OF_THIS_THREAD.with(Cell::get).unwrap_or_else(|| Lang::all().nth(OF_THE_PROGRAM.load(Ordering::Relaxed)).unwrap_or_else(Lang::english))
}

/// The language of the whole program (in this crate's own tests, of the test's thread only).
pub fn set_language(lang: Lang) {
    if cfg!(test) {
        set_language_here(lang);
    } else if let Some(place) = Lang::all().position(|l| l == lang) {
        OF_THE_PROGRAM.store(place, Ordering::Relaxed);
    }
}

/// The language of this thread only, before the program's: for tests, which run side by side.
pub fn set_language_here(lang: Lang) {
    OF_THIS_THREAD.with(|l| l.set(Some(lang)));
}

/// The language to start in when none has been chosen: the computer's, if there's a wording for it.
pub fn of_this_computer() -> Lang {
    computer_language().and_then(|name| Lang::from_computer(&name)).unwrap_or_else(Lang::english)
}
