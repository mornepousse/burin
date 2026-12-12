//! The six crates of crates/ each use only those under them (ARCHITECTURE.md), and none uses the
//! window libraries: the toolpaths, files and project can be built and tested without a screen.
//! The compiler only checks that what a crate uses is in its Cargo.toml; this checks the Cargo.toml.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used, reason = "a test stops at the first thing wrong")]

/// From the bottom up: each may use those before it.
const LAYERS: [&str; 6] = ["burin-base", "burin-geometry", "burin-model3d", "burin-cam", "burin-files", "burin-project"];

/// What only the program at the root may use.
const WINDOW_LIBRARIES: [&str; 5] = ["egui", "eframe", "egui_kittest", "winit", "wgpu"];

/// The names of what a Cargo.toml depends on, in any of its dependency sections.
fn dependencies(cargo_toml: &str) -> Vec<String> {
    let mut in_dependencies = false;
    let mut names = Vec::new();
    for line in cargo_toml.lines().map(str::trim) {
        if line.starts_with('[') {
            in_dependencies = line.trim_matches(['[', ']']).split('.').any(|part| part.ends_with("dependencies"));
        } else if in_dependencies && !line.starts_with('#') {
            // `burin-base.workspace = true` or `rfd = "0.17"`: the name is before the dot or the sign.
            if let Some(name) = line.split_once('=').and_then(|(key, _)| key.split('.').next()) {
                names.push(name.trim().to_string());
            }
        }
    }
    names
}

#[test]
fn each_crate_uses_only_those_under_it_and_no_window_library() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for (k, layer) in LAYERS.iter().enumerate() {
        let text = std::fs::read_to_string(root.join("crates").join(layer).join("Cargo.toml")).expect("the crate's Cargo.toml");
        for name in dependencies(&text) {
            if let Some(at) = LAYERS.iter().position(|l| *l == name) {
                assert!(at < k, "{layer} uses {name}, which is not under it");
            }
            assert!(!WINDOW_LIBRARIES.contains(&name.as_str()), "{layer} uses {name}, which only the program may");
        }
    }
}

#[test]
fn dependencies_are_read_from_every_section() {
    let text = "[package]\nname = \"x\"\n[dependencies]\nburin-base.workspace = true\n# egui = 1\n[target.'cfg(windows)'.dependencies]\negui = \"1\"\n[dev-dependencies]\nrqrr = 1\n[lints]\nworkspace = true\n";
    assert_eq!(dependencies(text), ["burin-base", "egui", "rqrr"]);
}
