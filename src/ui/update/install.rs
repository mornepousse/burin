//! Putting a newer Burin in place of this one: downloaded beside it, checked against the project's
//! signature, then swapped in, to be used at the next start. Only where this copy can replace its
//! own file: an AppImage, or the Windows program. A `.deb`, `.rpm`, Mac or web copy keeps the link.

use std::path::{Path, PathBuf};

/// The key the project signs its releases with (minisign). A file it didn't sign is never put in
/// place, wherever it was downloaded from.
const PUBLIC_KEY: &str = "RWRbiit21ZQYJtQqI2a/EiOcWx9NGqgSf2PJtwagPALOakDL5SAPKAQf";

/// This copy, as something a release replaces: its own file, and the release file that takes its place.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Target {
    pub file: PathBuf,
    pub asset: String,
}

/// What replaces this copy when `version` is out; None when it can't replace itself.
pub(super) fn target(version: &str) -> Option<Target> {
    if cfg!(test) || crate::platform::WEB {
        return None;
    }
    own_target(version)
}

#[cfg(target_os = "linux")]
fn own_target(version: &str) -> Option<Target> {
    // Set by the AppImage's own start; a .deb or .rpm copy has none, and is left to its package.
    let file = PathBuf::from(std::env::var_os("APPIMAGE")?);
    file.is_file().then(|| Target { file, asset: format!("Burin-{version}-x86_64.AppImage") })
}

#[cfg(windows)]
fn own_target(version: &str) -> Option<Target> {
    let file = std::env::current_exe().ok()?;
    Some(Target { file, asset: format!("Burin-{version}-windows-x86_64.exe") })
}

#[cfg(not(any(target_os = "linux", windows)))]
fn own_target(_version: &str) -> Option<Target> {
    None
}

/// Downloads `version`'s file for `target` from `repo`'s release, checks its signature, and puts
/// it in place of this copy. Why not, in a sentence, when it couldn't.
pub(super) fn install(repo: &str, version: &str, target: &Target) -> Result<(), String> {
    let address = format!("https://github.com/{repo}/releases/download/v{version}/{}", target.asset);
    let signature = fetch_text(&format!("{address}.minisig"))
        .ok_or_else(|| crate::i18n::tr("The new version's signature couldn't be downloaded.").to_string())?;
    let beside = beside(&target.file);
    let downloaded = crate::platform::curl(&["-fsSL", "--max-time", "900", "-o", &beside.to_string_lossy(), &address], &[]);
    if !matches!(downloaded, Some((true, _))) {
        let _ = std::fs::remove_file(&beside);
        return Err(crate::i18n::tr("The new version couldn't be downloaded.").into());
    }
    let checked =
        std::fs::read(&beside).map_err(|e| e.to_string()).and_then(|bytes| verified(&bytes, &signature, PUBLIC_KEY, &target.asset));
    if let Err(why) = checked {
        let _ = std::fs::remove_file(&beside);
        return Err(tf!("The downloaded file isn't the project's: it was thrown away ({}).", why));
    }
    put_in_place(&beside, &target.file).map_err(|e| {
        let _ = std::fs::remove_file(&beside);
        tf!("The new version couldn't replace this one: {}", e)
    })
}

/// Whether `bytes` were signed with `key`, as the release file `name`: the signature names the
/// file, so an older signed release can't be passed off as the new one.
fn verified(bytes: &[u8], signature: &str, key: &str, name: &str) -> Result<(), String> {
    let key = minisign_verify::PublicKey::from_base64(key).map_err(|e| e.to_string())?;
    let signature = minisign_verify::Signature::decode(signature).map_err(|e| e.to_string())?;
    key.verify(bytes, &signature, false).map_err(|e| e.to_string())?;
    let named = signature.trusted_comment().split('\t').any(|part| part == format!("file:{name}"));
    if named {
        Ok(())
    } else {
        Err(crate::i18n::tr("signed for another file").into())
    }
}

/// Where the download goes: beside the file it replaces, so the swap is a rename on one disk.
fn beside(file: &Path) -> PathBuf {
    let mut name = file.file_name().unwrap_or_default().to_os_string();
    name.push(".download");
    file.with_file_name(name)
}

/// The old copy set aside on Windows, which can't remove a program while it runs.
fn set_aside(file: &Path) -> PathBuf {
    let mut name = file.file_name().unwrap_or_default().to_os_string();
    name.push(".old");
    file.with_file_name(name)
}

/// Puts the checked download where this copy is. The running program keeps its old file open:
/// it carries on, and the next start is the new version.
fn put_in_place(new: &Path, file: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(new, std::fs::Permissions::from_mode(0o755))?;
        std::fs::rename(new, file)
    }
    #[cfg(not(unix))]
    {
        let old = set_aside(file);
        let _ = std::fs::remove_file(&old);
        std::fs::rename(file, &old)?;
        std::fs::rename(new, file).inspect_err(|_| {
            let _ = std::fs::rename(&old, file);
        })
    }
}

/// Takes away what an update left behind: the old Windows copy set aside, a download cut short.
pub(super) fn tidy() {
    if let Ok(file) = std::env::current_exe() {
        let _ = std::fs::remove_file(set_aside(&file));
    }
    if let Some(file) = std::env::var_os("APPIMAGE").map(PathBuf::from) {
        let _ = std::fs::remove_file(beside(&file));
    }
}

fn fetch_text(address: &str) -> Option<String> {
    let (worked, answer) = crate::platform::curl(&["-fsSL", "--max-time", "30", address], &[])?;
    worked.then_some(answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A key made for these tests only, and a file it signed.
    const TEST_KEY: &str = "RWSDl7WqqLgNJE3uEZIE+51ptQ19RrGvDuC7Ijx7XlfCXMWVWCiP4Pl6";
    const SIGNED: &[u8] = include_bytes!("testdata/signed.bin");
    const SIGNATURE: &str = include_str!("testdata/signed.bin.minisig");

    #[test]
    fn only_a_file_signed_for_its_name_is_taken() {
        assert_eq!(verified(SIGNED, SIGNATURE, TEST_KEY, "Burin-9.9.9-x86_64.AppImage"), Ok(()));
        assert!(verified(b"something else", SIGNATURE, TEST_KEY, "Burin-9.9.9-x86_64.AppImage").is_err(), "changed bytes");
        assert!(verified(SIGNED, SIGNATURE, TEST_KEY, "Burin-10.0.0-x86_64.AppImage").is_err(), "an older file under a new name");
        assert!(verified(SIGNED, SIGNATURE, PUBLIC_KEY, "Burin-9.9.9-x86_64.AppImage").is_err(), "another key");
        assert!(verified(SIGNED, "not a signature", TEST_KEY, "Burin-9.9.9-x86_64.AppImage").is_err());
    }

    #[test]
    fn the_download_takes_the_place_of_the_old_file() {
        let dir = std::env::temp_dir().join(format!("burin-update-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("Burin.AppImage");
        std::fs::write(&file, b"old").unwrap();
        let new = beside(&file);
        std::fs::write(&new, b"new").unwrap();
        put_in_place(&new, &file).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"new");
        assert!(!new.exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o755, "it can be started");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
