//! Whether the computer speaks French to the person: asked of Windows, of the browser, or of the environment.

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
