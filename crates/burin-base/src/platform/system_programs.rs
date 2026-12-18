//! Where the computer's own programs are (`curl`, the file window): always a full path where there is a
//! known one, never a bare name (Windows would look in the program's own folder first, and a planted
//! `curl.exe` or `explorer.exe` there would run).

use std::path::{Path, PathBuf};

/// Folders where the usual systems keep `curl`, tried in this order outside Windows.
const UNIX_PLACES: [&str; 5] =
    ["/usr/bin/curl", "/bin/curl", "/run/current-system/sw/bin/curl", "/usr/local/bin/curl", "/opt/homebrew/bin/curl"];

/// Where Windows is when the computer does not say.
const WINDOWS_FOLDER: &str = "C:\\Windows";

/// The program to start for `curl`. On Windows, the one in the system's own folder (see
/// [`windows_folder`]). Elsewhere, the first of the usual places where a file `exists`; when none is, the
/// bare name, which those systems look up only in the folders of the search path.
pub(super) fn curl_program(windows: bool, system_root: Option<&str>, exists: impl Fn(&Path) -> bool) -> PathBuf {
    if windows {
        return PathBuf::from(format!("{}\\System32\\curl.exe", windows_folder(system_root)));
    }
    UNIX_PLACES.iter().map(Path::new).find(|p| exists(p)).map_or_else(|| PathBuf::from("curl"), Path::to_path_buf)
}

/// The program that shows a folder in the computer's own file window. On Windows, `explorer.exe` in the
/// system's own folder (see [`windows_folder`]). Elsewhere `xdg-open`, which those systems look up only in
/// the folders of the search path.
pub(super) fn file_window_program(windows: bool, system_root: Option<&str>) -> PathBuf {
    if windows {
        return PathBuf::from(format!("{}\\explorer.exe", windows_folder(system_root)));
    }
    PathBuf::from("xdg-open")
}

/// Windows's own folder: `system_root`, what the computer calls it, when it is a full drive path
/// (anything else is ignored), else the usual place.
fn windows_folder(system_root: Option<&str>) -> &str {
    system_root.map(|r| r.trim_end_matches(['\\', '/'])).filter(|r| is_drive_path(r)).unwrap_or(WINDOWS_FOLDER)
}

/// True for `C:\something`: a drive letter and a full path, not a relative or network one.
fn is_drive_path(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
}

/// The program to start for `curl` on this computer.
pub(super) fn curl_here() -> PathBuf {
    let root = std::env::var("SystemRoot").ok();
    curl_program(cfg!(windows), root.as_deref(), Path::is_file)
}

/// The program to start to show a folder in the computer's file window.
pub(super) fn file_window_here() -> PathBuf {
    let root = std::env::var("SystemRoot").ok();
    file_window_program(cfg!(windows), root.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_starts_the_system_folders_curl_by_full_path() {
        let p = curl_program(true, Some("D:\\Win"), |_| false);
        assert_eq!(p, PathBuf::from("D:\\Win\\System32\\curl.exe"));
        let p = curl_program(true, Some("D:\\Win\\"), |_| false);
        assert_eq!(p, PathBuf::from("D:\\Win\\System32\\curl.exe"));
    }

    #[test]
    fn windows_never_falls_back_to_a_bare_name() {
        for odd in [None, Some(""), Some("."), Some("\\\\server\\share"), Some("curl"), Some("C:")] {
            let p = curl_program(true, odd, |_| true);
            assert_eq!(p, PathBuf::from("C:\\Windows\\System32\\curl.exe"), "{odd:?}");
            assert!(p.is_absolute() || p.to_string_lossy().starts_with("C:\\"));
        }
    }

    #[test]
    fn windows_shows_folders_with_the_system_folders_explorer_by_full_path() {
        assert_eq!(file_window_program(true, Some("D:\\Win\\")), PathBuf::from("D:\\Win\\explorer.exe"));
        for odd in [None, Some(""), Some("explorer"), Some("\\\\server\\share")] {
            assert_eq!(file_window_program(true, odd), PathBuf::from("C:\\Windows\\explorer.exe"), "{odd:?}");
        }
        assert_eq!(file_window_program(false, None), PathBuf::from("xdg-open"));
    }

    #[test]
    fn elsewhere_the_first_known_place_with_a_curl_is_used() {
        let p = curl_program(false, None, |p| p == Path::new("/bin/curl") || p == Path::new("/usr/local/bin/curl"));
        assert_eq!(p, PathBuf::from("/bin/curl"));
        assert_eq!(curl_program(false, None, |_| false), PathBuf::from("curl"));
    }
}
