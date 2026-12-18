//! Tests of reading project files, and the helpers they share.

use std::io::Write;

mod drawing;
mod groups;
mod hostile;
mod texts;
mod toolpaths;

/// A job kept on this computer only, by its name in the folder essais/ (which stays out of the
/// repository); a folder of them too. Where it is missing, says so and gives `None`, so that
/// a test which then checks nothing isn't taken for one that checked.
pub(crate) fn local_job(name: &str) -> Option<std::path::PathBuf> {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../essais").join(name);
    if file.exists() {
        return Some(file);
    }
    // Written straight to stderr: what a passing test says with eprintln! is hidden.
    let _ = writeln!(std::io::stderr(), "skipped for lack of local jobs: essais/{name} is not on this computer");
    None
}

fn text_bytes(t: &str) -> Vec<u8> {
    let units: Vec<u16> = t.encode_utf16().collect();
    let mut b = vec![0xFF, 0xFE, 0xFF];
    if units.len() < 0xFF {
        b.push(units.len() as u8);
    } else {
        b.push(0xFF);
        b.extend_from_slice(&(units.len() as u16).to_le_bytes());
    }
    for u in units {
        b.extend_from_slice(&u.to_le_bytes());
    }
    b
}
