//! The core's layers hold: none names one above it. To go once each is a crate of its own, when the
//! compiler refuses such a link by itself.

use std::path::{Path, PathBuf};

/// The layers, each a folder of src/ that uses only those before it.
const LAYERS: [&str; 5] = ["geometry", "model3d", "cam", "files", "project"];

/// The folder of the program's code.
fn source() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

fn code_files(folder: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            code_files(&path, files);
        } else if path.extension().is_some_and(|e| e == "rs") {
            files.push(path);
        }
    }
}

/// The code without its comments.
fn without_comments(code: &str) -> String {
    code.lines().map(|line| line.split("//").next().unwrap_or_default()).collect::<Vec<_>>().join("\n")
}

/// The word a text starts with.
fn first_word(text: &str) -> &str {
    let end = text.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(text.len());
    &text[..end]
}

/// The first names inside the braces a text starts with: `a` and `c` in `{a::{b}, c}`.
fn first_names(group: &str) -> Vec<&str> {
    let (mut names, mut depth, mut starts) = (Vec::new(), 0, true);
    for (at, letter) in group.char_indices() {
        match letter {
            '{' => depth += 1,
            '}' => depth -= 1,
            ',' => starts = depth == 1,
            c if c.is_whitespace() => {}
            _ if depth == 1 && starts => {
                names.push(first_word(&group[at..]));
                starts = false;
            }
            _ => {}
        }
        if depth == 0 {
            break;
        }
    }
    names
}

/// The names that follow `crate::` or `super::` in the code.
fn names_reached(code: &str) -> Vec<&str> {
    let after = ["crate::", "super::"].iter().flat_map(|way| code.match_indices(way).map(|(at, way)| &code[at + way.len()..]));
    after.flat_map(|rest| if rest.starts_with('{') { first_names(rest) } else { vec![first_word(rest)] }).collect()
}

#[test]
fn no_layer_names_one_above_it() {
    let mut wrong = Vec::new();
    for (k, layer) in LAYERS.iter().enumerate() {
        let mut files = Vec::new();
        code_files(&source().join(layer), &mut files);
        assert!(!files.is_empty(), "{layer} has no code");
        for file in files {
            let code = without_comments(&std::fs::read_to_string(&file).unwrap());
            for name in names_reached(&code).into_iter().filter(|name| LAYERS[k + 1..].contains(name)) {
                wrong.push(format!("{} uses {name}", file.strip_prefix(source()).unwrap().display()));
            }
        }
    }
    assert!(wrong.is_empty(), "a layer uses one above it:\n{}", wrong.join("\n"));
}

/// Nothing of the core is out of the layers, where the test above wouldn't look.
#[test]
fn the_core_is_its_layers_and_nothing_else() {
    let code = without_comments(&std::fs::read_to_string(source().join("lib.rs")).unwrap());
    let modules: Vec<&str> = code.lines().filter_map(|line| line.strip_prefix("pub mod ")?.strip_suffix(';')).collect();
    assert_eq!(modules, LAYERS);
    let lines: Vec<&str> =
        code.lines().map(str::trim).filter(|l| !l.is_empty() && !["#[macro_use]", "extern crate burin_base;"].contains(l)).collect();
    assert_eq!(lines.len(), LAYERS.len(), "lib.rs names its layers only: {lines:?}");
}

#[test]
fn every_way_of_naming_a_layer_is_seen() {
    let code = "use crate::cam::nest; use crate::{files::{import, export}, tf, model3d}; super::super::cam::x(); use super::{files, a}; // crate::base";
    let code = without_comments(code);
    let mut found = names_reached(&code);
    found.sort_unstable();
    assert_eq!(found, ["a", "cam", "cam", "files", "files", "model3d", "super", "tf"]);
}
