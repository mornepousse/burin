//! The names of the files pieces are written to.

use super::*;

/// A name nothing has yet: the path itself when it is free, else the same name with -2, -3...
/// before its extension (`pieces` → `pieces-2`, `pieces.step` → `pieces-2.step`). Nothing is ever
/// written over.
pub(in crate::ui) fn unused_path(path: std::path::PathBuf) -> std::path::PathBuf {
    if !path.exists() {
        return path;
    }
    let stem = path.file_stem().map_or(String::new(), |s| s.to_string_lossy().to_string());
    let extension = path.extension().map(|e| format!(".{}", e.to_string_lossy()));
    let parent = path.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
    (2..).map(|n| parent.join(format!("{stem}-{n}{}", extension.as_deref().unwrap_or("")))).find(|p| !p.exists()).unwrap_or(path)
}

/// A file chosen with no extension gets the one the post processor writes.
pub(in crate::ui) fn with_extension(path: std::path::PathBuf, extension: &str) -> std::path::PathBuf {
    if path.extension().is_some() {
        path
    } else {
        path.with_extension(extension)
    }
}

/// Says how writing the machine file went.
pub(in crate::ui) fn report_written(notices: &mut Notices, path: &std::path::Path, written: std::io::Result<()>) {
    match written {
        Ok(()) => notices.status = tf!("Saved toolpaths to {}", path.display()),
        Err(e) => {
            notices.message = Some(tf!(
                "Could not write {}. Check that it isn't read only or open in another program, and that the disk has room.\n\n{e}",
                path.display()
            ))
        }
    }
}
