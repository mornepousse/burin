//! Reading a file whose name was written inside a project or an imported file, not chosen by the
//! person: a picture placed on the job, a photo carving's picture, a 3D model to read again.
//!
//! Whoever wrote the project chose that name, and may want to harm the person opening it. So the
//! name is checked before anything is asked of the system: a place on the network (`\\server\share`,
//! which on Windows hands the person's password check to that server), the system's own names
//! (`\\?\`, `\\.\`, `\??\`, a device such as `NUL` on Windows), or anything that is not an ordinary
//! file (a device such as `/dev/zero`, a pipe that never ends, a folder) is refused, and so is a file
//! larger than its kind needs. An ordinary file on this computer is read as it always was.

use std::io;
use std::path::Path;

/// The largest picture read from a name in a project, in bytes: 256 MB, several times a large
/// photo's file (a 100 million pixel picture kept without compression is 300 MB, but nobody places
/// such a file behind a drawing), and small enough that a mistaken file can't use up the memory.
pub const LARGEST_PICTURE_BYTES: u64 = 256 << 20;
/// The largest 3D model read again from a name in a project, in bytes: 1 GB, about twenty million
/// triangles in a binary file, far more than the height map it is laid into can show.
pub const LARGEST_MODEL_BYTES: u64 = 1 << 30;
/// The largest text file read from a name in another file (a machine file's settings that build on
/// another's), in bytes: 16 MB, thousands of times the size of such a file.
pub const LARGEST_TEXT_BYTES: u64 = 16 << 20;

/// The names Windows keeps for its devices: a file of that name, whatever its ending and folder, is
/// the device, not a file.
const WINDOWS_DEVICES: &[&str] = &["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$", "CLOCK$"];

/// Reads a file named in a project or an imported file, if it is an ordinary file on this computer no
/// larger than `most_bytes`. Otherwise says, in plain words, why it was not read.
pub fn read_named(path: impl AsRef<Path>, most_bytes: u64) -> io::Result<Vec<u8>> {
    let path = path.as_ref();
    if names_another_place(&path.to_string_lossy()) {
        return Err(refused(crate::i18n::tr("It names a place on the network or a device, not a file on this computer.")));
    }
    #[cfg(not(target_arch = "wasm32"))]
    let bytes = read_ordinary_file(path, most_bytes)?;
    #[cfg(target_arch = "wasm32")]
    let bytes = super::web::read(path)?;
    if bytes.len() as u64 > most_bytes {
        return Err(too_large(most_bytes));
    }
    Ok(bytes)
}

/// Whether a name points somewhere other than a file on this computer's own disks: two separators
/// first (`\\server\share`, `//server/share`, `\\?\…`, `\\.\…`), the system's `\??\`, or on Windows a
/// device's name, with any spaces before it left aside. Read from the text only, without asking the
/// system anything (asking is already going there). Windows takes `/` as `\`, so both are checked on
/// every computer: a project made on one is opened on the other.
fn names_another_place(text: &str) -> bool {
    let text = text.trim_start();
    let separator = |c: &char| *c == '\\' || *c == '/';
    let start: Vec<char> = text.chars().take(4).collect();
    match start.as_slice() {
        [a, b, ..] if separator(a) && separator(b) => true,
        [a, '?', '?', d] if separator(a) && separator(d) => true,
        _ => cfg!(windows) && is_windows_device(text),
    }
}

/// Whether the last part of a name is one Windows keeps for a device (`NUL`, `COM1`, `con.png`…).
fn is_windows_device(text: &str) -> bool {
    let last = text.rsplit(['\\', '/']).next().unwrap_or(text);
    let stem = last.split('.').next().unwrap_or(last).trim_end_matches([' ', ':']).to_ascii_uppercase();
    let numbered = ["COM", "LPT"].iter().any(|port| {
        stem.strip_prefix(port).is_some_and(|n| ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "¹", "²", "³"].contains(&n))
    });
    numbered || WINDOWS_DEVICES.contains(&stem.as_str())
}

/// Reads an ordinary file, looked at before it is opened (opening a pipe waits for someone to write
/// into it) and again once open, never past `most_bytes`.
#[cfg(not(target_arch = "wasm32"))]
fn read_ordinary_file(path: &Path, most_bytes: u64) -> io::Result<Vec<u8>> {
    use std::io::Read;
    let before = std::fs::metadata(path)?;
    if !before.is_file() {
        return Err(not_a_file());
    }
    if before.len() > most_bytes {
        return Err(too_large(most_bytes));
    }
    let file = open_without_waiting(path)?;
    if !file.metadata()?.is_file() {
        return Err(not_a_file());
    }
    let mut bytes = Vec::with_capacity(usize::try_from(before.len()).unwrap_or(0));
    file.take(most_bytes.saturating_add(1)).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Opens a file to read it. On Unix without waiting: a pipe put in its place after it was looked at
/// would otherwise keep Burin waiting for someone to write into it.
#[cfg(not(target_arch = "wasm32"))]
fn open_without_waiting(path: &Path) -> io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(&mut options, libc::O_NONBLOCK);
    options.open(path)
}

fn refused(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, why.to_string())
}

#[cfg(not(target_arch = "wasm32"))]
fn not_a_file() -> io::Error {
    refused(crate::i18n::tr("It isn't an ordinary file."))
}

fn too_large(most_bytes: u64) -> io::Error {
    refused(&tf!("It is larger than {} MB.", most_bytes >> 20))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own for one test's files.
    fn folder(name: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("burin-named-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn network_and_system_names_are_refused_from_the_text_alone() {
        for name in [
            r"\\server\share\a.png",
            "//server/share/a.png",
            r"\/server\share\a.png",
            r"/\server/share/a.png",
            r"\\?\C:\pictures\a.png",
            r"\\?\UNC\server\share\a.png",
            r"\\.\PhysicalDrive0",
            r"\\.\pipe\a",
            r"\??\C:\pictures\a.png",
            "/??/C:/pictures/a.png",
        ] {
            assert!(names_another_place(name), "{name}");
            let why = read_named(name, LARGEST_PICTURE_BYTES).unwrap_err();
            assert_eq!(why.kind(), io::ErrorKind::InvalidInput, "{name}");
            assert!(why.to_string().contains("network"), "{name}: {why}");
        }
    }

    #[test]
    fn names_of_files_on_this_computer_are_not_refused() {
        for name in [
            r"C:\Users\someone\a.png",
            "C:/pictures/a.png",
            "C:a.png",
            "/home/someone/a.png",
            "a.png",
            "./a.png",
            r"\pictures\a.png",
            "?a.png",
            "/aé/x",
            "/Téléchargements/a.png",
            "/é??/a.png",
            "é",
            "",
        ] {
            assert!(!names_another_place(name), "{name}");
        }
    }

    #[test]
    fn spaces_before_a_network_name_do_not_hide_it() {
        for name in [" \\\\server\\share\\a.png", "\u{a0}\\\\server\\share\\a.png", "\t//server/share/a.png", "  \\??\\C:\\a.png"] {
            assert!(names_another_place(name), "{name:?}");
        }
    }

    #[test]
    fn windows_device_names_are_known_whatever_their_ending_and_folder() {
        for name in ["NUL", "con", r"C:\pictures\con.png", "com1.stl", "LPT¹", "aux .png", "prn:", "CONOUT$", "D:/a/Lpt9.tar.gz"] {
            assert!(is_windows_device(name), "{name}");
        }
        for name in ["console.png", "com10.png", "nullish.png", "comet", r"C:\con\a.png", ""] {
            assert!(!is_windows_device(name), "{name}");
        }
    }

    #[test]
    fn an_ordinary_file_is_read_as_it_is() {
        let folder = folder("ordinary");
        let file = folder.join("a.png");
        std::fs::write(&file, b"some bytes").unwrap();
        assert_eq!(read_named(&file, LARGEST_PICTURE_BYTES).unwrap(), b"some bytes");
        assert_eq!(read_named(&file, 10).unwrap(), b"some bytes", "exactly as large as allowed");
        let why = read_named(&file, 9).unwrap_err();
        assert!(why.to_string().contains("larger"), "{why}");
        assert_eq!(read_named(folder.join("gone.png"), LARGEST_PICTURE_BYTES).unwrap_err().kind(), io::ErrorKind::NotFound);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_folder_is_not_read() {
        let folder = folder("folder");
        assert!(read_named(&folder, LARGEST_PICTURE_BYTES).unwrap_err().to_string().contains("ordinary"));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn devices_are_refused_without_reading_them() {
        for device in ["/dev/zero", "/dev/null", "/dev/urandom"] {
            let why = read_named(device, LARGEST_PICTURE_BYTES).unwrap_err();
            assert!(why.to_string().contains("ordinary"), "{device}: {why}");
        }
    }

    /// A pipe put in place of a file after it was looked at is opened without waiting, then refused.
    #[cfg(unix)]
    #[test]
    fn a_pipe_is_opened_without_waiting() {
        let folder = folder("pipe-open");
        let pipe = folder.join("a.png");
        assert!(std::process::Command::new("mkfifo").arg(&pipe).status().unwrap().success());
        let (send, got) = std::sync::mpsc::channel();
        let asked = pipe.clone();
        std::thread::spawn(move || {
            send.send(open_without_waiting(&asked).map(|f| f.metadata().unwrap().is_file()).map_err(|e| e.to_string()))
        });
        let opened = got.recv_timeout(std::time::Duration::from_secs(5));
        if opened.is_err() {
            std::thread::spawn(move || drop(std::fs::OpenOptions::new().write(true).open(&pipe)));
        }
        assert_eq!(opened.expect("it opens at once"), Ok(false), "open, and seen not to be a file");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// A pipe nobody writes into: opening it to read would wait for ever.
    #[cfg(unix)]
    #[test]
    fn a_pipe_is_refused_without_waiting() {
        let folder = folder("pipe");
        let pipe = folder.join("a.png");
        let made = std::process::Command::new("mkfifo").arg(&pipe).status().unwrap();
        assert!(made.success());
        let (send, got) = std::sync::mpsc::channel();
        let asked = pipe.clone();
        std::thread::spawn(move || send.send(read_named(&asked, LARGEST_PICTURE_BYTES).map_err(|e| e.to_string())));
        let read = got.recv_timeout(std::time::Duration::from_secs(5));
        if read.is_err() {
            // Let the stuck reader go before failing.
            std::thread::spawn(move || drop(std::fs::OpenOptions::new().write(true).open(&pipe)));
        }
        let why = read.expect("it answers at once").unwrap_err();
        assert!(why.contains("ordinary"), "{why}");
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
