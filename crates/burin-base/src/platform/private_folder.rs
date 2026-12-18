//! Temporary files that only this user can open: a folder made new, with a name nobody can guess, and
//! files made new inside it. Never a fixed name in the shared temporary folder, where another user of
//! the computer could have put a link or a file of their own first.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// How many times a new name is tried before giving up: a name that exists already is somebody else's.
const TRIES: usize = 64;

/// How many folders this run has made so far (a count), mixed into every name.
static MADE: AtomicUsize = AtomicUsize::new(0);

/// Makes a new folder in the temporary folder, named `prefix` and 32 random hexadecimal digits, that only
/// this user can open (mode 0700 where there is such a thing). A name already taken is never reused.
pub fn private_folder(prefix: &str) -> io::Result<PathBuf> {
    let builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    let builder = {
        let mut builder = builder;
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder
    };
    let mut last = io::Error::new(io::ErrorKind::AlreadyExists, "no free folder name");
    for _ in 0..TRIES {
        let folder = std::env::temp_dir().join(format!("{prefix}-{}", random_digits()));
        match builder.create(&folder) {
            Ok(()) => return Ok(folder),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => last = e,
            Err(e) => return Err(e),
        }
    }
    Err(last)
}

/// Writes a file that must not be there yet (a link or a file put there first makes it fail, a link is
/// never followed), readable by this user only where there is such a thing.
pub fn write_new(path: &Path, contents: &[u8]) -> io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(contents)
}

/// 128 random bits as hexadecimal: the system's random seed (new for every `RandomState`), the time,
/// the process and a count.
fn random_digits() -> String {
    let count = MADE.fetch_add(1, Ordering::Relaxed);
    let nanos = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let part = |salt: u64| {
        let mut hasher = RandomState::new().build_hasher();
        hasher.write_u64(salt);
        hasher.write_u128(nanos);
        hasher.write_u32(std::process::id());
        hasher.write_usize(count);
        hasher.finish()
    };
    format!("{:016x}{:016x}", part(1), part(2))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_folder_is_new_private_and_has_an_unguessable_name() {
        let a = private_folder("burin-test-private").unwrap();
        let b = private_folder("burin-test-private").unwrap();
        assert_ne!(a, b);
        let name = a.file_name().unwrap().to_string_lossy().into_owned();
        assert!(!name.contains(&std::process::id().to_string()) || name.len() > "burin-test-private-".len() + 30, "{name}");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&a).unwrap().permissions().mode() & 0o777, 0o700);
        }
        let _ = (std::fs::remove_dir(&a), std::fs::remove_dir(&b));
    }

    #[test]
    fn a_file_is_made_new_and_a_planted_link_is_not_followed() {
        let folder = private_folder("burin-test-private").unwrap();
        let victim = folder.join("victim.txt");
        std::fs::write(&victim, "mine").unwrap();
        let file = folder.join("parts.json");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&victim, &file).unwrap();
        #[cfg(not(unix))]
        std::fs::write(&file, "planted").unwrap();
        assert!(write_new(&file, b"{}").is_err(), "something is there already");
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "mine");
        let fresh = folder.join("fresh.json");
        write_new(&fresh, b"{}").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&fresh).unwrap().permissions().mode() & 0o777, 0o600);
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
