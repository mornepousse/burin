//! Where the PDF of File > Print is written: a folder made new for this run, that only this user can
//! open. The viewer reads the file after Burin has handed it over, at a moment Burin cannot know, so
//! the folder is removed when Burin closes, not before.

use std::path::PathBuf;
use std::sync::Mutex;

/// The folder this run's printed PDFs are in, made at the first print.
static FOLDER: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Writes `bytes` as a new PDF in this run's private folder and says where it is.
pub(crate) fn write_print_pdf(bytes: &[u8]) -> std::io::Result<PathBuf> {
    let mut folder = FOLDER.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let at = match folder.as_ref() {
        Some(at) => at.clone(),
        None => folder.insert(crate::platform::private_folder("burin-print")?).clone(),
    };
    // A name of its own for each print: the viewer may still hold the one before.
    let mut number = 1;
    loop {
        let file = at.join(format!("drawing-{number}.pdf"));
        match crate::platform::write_new(&file, bytes) {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => number += 1,
            done => return done.map(|()| file),
        }
    }
}

/// Removes the printed PDFs and their folder: Burin is closing (a window of a computer; a page has none).
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn remove_print_folder() {
    let taken = FOLDER.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take();
    if let Some(folder) = taken {
        let _ = std::fs::remove_dir_all(folder);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_printed_pdf_is_in_a_private_folder_and_gone_when_burin_closes() {
        let first = write_print_pdf(b"%PDF-1").unwrap();
        let second = write_print_pdf(b"%PDF-2").unwrap();
        assert_ne!(first, second, "the viewer may still hold the first");
        assert_eq!(std::fs::read(&first).unwrap(), b"%PDF-1");
        let folder = first.parent().unwrap().to_path_buf();
        assert_ne!(folder, std::env::temp_dir(), "never straight in the shared folder");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&folder).unwrap().permissions().mode() & 0o777, 0o700);
            assert_eq!(std::fs::metadata(&first).unwrap().permissions().mode() & 0o077, 0, "nobody else can read it");
        }
        remove_print_folder();
        assert!(!folder.exists());
    }
}
