//! The language the computer speaks to the person, by its name there (`fr-FR`, `fr_FR.UTF-8`...): asked
//! of Windows, of the browser, or of the environment.

/// What Windows shows its own menus in.
#[cfg(windows)]
pub(super) fn computer_language() -> Option<String> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
        fn LCIDToLocaleName(language: u32, name: *mut u16, room: i32, flags: u32) -> i32;
    }
    // The longest name Windows gives is 85 letters, with the zero that ends it.
    let mut name = [0u16; 85];
    // SAFETY: the buffer is as long as the call is told.
    let length = unsafe { LCIDToLocaleName(GetUserDefaultUILanguage() as u32, name.as_mut_ptr(), name.len() as i32, 0) };
    let letters = usize::try_from(length).ok()?.checked_sub(1)?;
    Some(String::from_utf16_lossy(name.get(..letters)?))
}

/// In a browser: the language the browser asks pages for.
#[cfg(target_arch = "wasm32")]
pub(super) fn computer_language() -> Option<String> {
    web_sys::window().and_then(|w| w.navigator().language())
}

#[cfg(not(any(windows, target_arch = "wasm32")))]
pub(super) fn computer_language() -> Option<String> {
    ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|name| std::env::var(name).ok()).find(|value| !value.is_empty())
}
