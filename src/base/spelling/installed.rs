//! The dictionaries found on this computer.

use std::path::PathBuf;

/// The dictionaries of this computer: each one's name and its list of words.
pub fn installed() -> Vec<(String, PathBuf)> {
    if crate::base::platform::WEB {
        return Vec::new();
    }
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let mut places: Vec<PathBuf> = Vec::new();
    if let Some(home) = var("HOME") {
        places.extend([home.join(".local/share/hunspell"), home.join("Library/Spelling"), home.join(".nix-profile/share/hunspell")]);
    }
    if let Some(all) = std::env::var_os("XDG_DATA_DIRS") {
        places.extend(std::env::split_paths(&all).map(|p| p.join("hunspell")));
    }
    for p in [
        "/usr/share/hunspell",
        "/usr/local/share/hunspell",
        "/usr/share/myspell/dicts",
        "/run/current-system/sw/share/hunspell",
        "/opt/homebrew/share/hunspell",
        "/Library/Spelling",
    ] {
        places.push(p.into());
    }
    // An office suite brings its own, a folder for each language.
    for office in [
        var("ProgramFiles").map(|p| p.join("LibreOffice/share/extensions")),
        Some("/usr/lib/libreoffice/share/extensions".into()),
        Some("/opt/libreoffice/share/extensions".into()),
        Some("/Applications/LibreOffice.app/Contents/Resources/extensions".into()),
    ]
    .into_iter()
    .flatten()
    {
        places.extend(std::fs::read_dir(office).into_iter().flatten().flatten().map(|e| e.path()));
    }
    let mut out: Vec<(String, PathBuf)> = Vec::new();
    for place in places {
        let mut here: Vec<PathBuf> = std::fs::read_dir(place).into_iter().flatten().flatten().map(|e| e.path()).collect();
        here.sort();
        for dic in here {
            let name = dic.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let hyphens = name.starts_with("hyph") || name.starts_with("th_");
            if dic.extension().is_some_and(|e| e == "dic")
                && !hyphens
                && dic.with_extension("aff").is_file()
                && !out.iter().any(|(n, _)| *n == name)
            {
                out.push((name, dic));
            }
        }
    }
    out
}
