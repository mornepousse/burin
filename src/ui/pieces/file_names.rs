//! The names of the files pieces are written to.

use super::*;

/// A name made fit for a file: the characters that can't be in one become underscores.
pub(in crate::ui) fn file_stem_of(name: &str) -> String {
    let stem: String = name.chars().map(|c| if ":\"/'<>?*|^\\".contains(c) { '_' } else { c }).collect();
    let stem = stem.trim();
    if stem.is_empty() {
        "toolpaths".to_string()
    } else {
        stem.to_string()
    }
}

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
pub(in crate::ui) fn report_written(app: &mut App, path: &std::path::Path, written: std::io::Result<()>) {
    match written {
        Ok(()) => app.work.notices.status = tf!("Saved toolpaths to {}", path.display()),
        Err(e) => {
            app.work.notices.message = Some(tf!(
                "Could not write {}. Check that it isn't read only or open in another program, and that the disk has room.\n\n{e}",
                path.display()
            ))
        }
    }
}
