//! SolidCraft as it is installed on this computer: where its command line and its program are, and a design written with it.

use serde_json::Value;
use std::path::PathBuf;

/// SolidCraft's command line, when it is on this computer: the AppImage the desktop starts (kept
/// up to date by SolidCraft itself), else a `solidcraft-cli` that still runs (an AppImage's
/// launcher can outlive the AppImage it was written for once SolidCraft is updated), else the
/// newest AppImage where people keep them.
pub fn command_line() -> Option<std::process::Command> {
    let from_image = |image: PathBuf| {
        let mut command = std::process::Command::new(image);
        command.env("SOLIDCRAFT_APPIMAGE_CLI", "1");
        command
    };
    if let Some(image) = desktop_image() {
        return Some(from_image(image));
    }
    if let Some(found) = on_path(if cfg!(windows) { "solidcraft-cli.exe" } else { "solidcraft-cli" }).filter(|f| launcher_works(f)) {
        return Some(std::process::Command::new(found));
    }
    app_image().map(from_image)
}

/// SolidCraft itself, to open a design in.
pub fn program() -> Option<PathBuf> {
    desktop_image()
        .or_else(|| on_path(if cfg!(windows) { "solidcraft.exe" } else { "solidcraft" }).filter(|f| launcher_works(f)))
        .or_else(app_image)
}

/// Replays `script` into a SolidCraft design at `target`, with SolidCraft's command line.
pub fn write_design(script: &Value, target: &std::path::Path) -> Result<(), String> {
    let mut command = command_line().ok_or_else(|| burin_base::i18n::tr("SolidCraft isn't on this computer.").to_string())?;
    // A folder made new for this design, that only this user can open, even with two built at once.
    let folder = burin_base::platform::private_folder("burin-solidcraft").map_err(|e| e.to_string())?;
    let result = run_in(&mut command, &folder, script, target);
    let _ = std::fs::remove_dir_all(&folder);
    result
}

/// Writes the script as a new file in `folder` and has SolidCraft replay it into `target`.
fn run_in(command: &mut std::process::Command, folder: &std::path::Path, script: &Value, target: &std::path::Path) -> Result<(), String> {
    let file = folder.join("parts.json");
    burin_base::platform::write_new(&file, &serde_json::to_vec_pretty(script).unwrap_or_default()).map_err(|e| e.to_string())?;
    let out = command
        .arg("run")
        .arg(&file)
        .arg("--save")
        .arg(target)
        .arg("--quiet")
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() && target.is_file() {
        Ok(())
    } else {
        let said = String::from_utf8_lossy(&out.stderr);
        // What SolidCraft says went wrong, from its error line on.
        let lines: Vec<&str> = said.lines().filter(|l| !l.trim().is_empty() && !l.contains("installed in")).collect();
        let from = lines.iter().position(|l| l.trim_start().starts_with("error")).unwrap_or(0);
        Err(lines[from..].iter().take(4).copied().collect::<Vec<_>>().join("\n"))
    }
}

/// Whether a program found on the path can start: a small launcher script naming a program that
/// is no longer there can't.
fn launcher_works(file: &std::path::Path) -> bool {
    let Ok(text) = std::fs::read(file) else { return false };
    if text.len() > 64 * 1024 || !text.starts_with(b"#!") {
        return true;
    }
    let text = String::from_utf8_lossy(&text);
    text.split(['"', '\'', ' ', '\n']).filter(|w| w.starts_with('/') && w.contains("AppImage")).all(|w| std::path::Path::new(w).is_file())
}

/// The AppImage SolidCraft's desktop entry starts, when it is there.
fn desktop_image() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let folder = home.join(".local/share/applications");
    std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.to_lowercase().contains("solidcraft") && n.ends_with(".desktop"))
        })
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .filter_map(|text| {
            let exec = text.lines().find_map(|l| l.strip_prefix("Exec="))?;
            let program = exec
                .trim()
                .strip_prefix('"')
                .and_then(|e| e.split('"').next())
                .unwrap_or_else(|| exec.split_whitespace().next().unwrap_or(""));
            let program = PathBuf::from(program);
            (program.is_file() && program.to_string_lossy().ends_with(".AppImage")).then_some(program)
        })
        .next()
}

fn on_path(name: &str) -> Option<PathBuf> {
    let mut places: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if let Some(home) = std::env::var_os("HOME") {
        places.push(PathBuf::from(home).join(".local/bin"));
    }
    places.into_iter().map(|d| d.join(name)).find(|f| f.is_file())
}

/// The newest SolidCraft AppImage where people keep them.
fn app_image() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let mut found: Vec<PathBuf> = ["Applications", "Downloads", "Téléchargements", "bin", ".local/bin"]
        .iter()
        .filter_map(|d| std::fs::read_dir(home.join(d)).ok())
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.to_lowercase().starts_with("solidcraft") && n.ends_with(".AppImage"))
        })
        .collect();
    found.sort_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok());
    found.pop()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Another user planted `parts.json` as a link to a file of the person: the script is never written
    /// through it, and SolidCraft is never started on it.
    #[test]
    #[cfg(unix)]
    fn a_planted_link_in_the_folder_is_not_written_through() {
        let folder = burin_base::platform::private_folder("burin-test-solidcraft").unwrap();
        let precious = folder.join("precious.txt");
        std::fs::write(&precious, "keep me").unwrap();
        std::os::unix::fs::symlink(&precious, folder.join("parts.json")).unwrap();
        let mut command = std::process::Command::new("/nonexistent/solidcraft-never-started");
        let answer = run_in(&mut command, &folder, &serde_json::json!({"commands": []}), &folder.join("out.sc"));
        assert!(answer.is_err());
        assert_eq!(std::fs::read_to_string(&precious).unwrap(), "keep me");
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
