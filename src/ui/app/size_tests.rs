//! Keeps `App` and its objects small enough to read: counts their fields and methods in the source.

use std::collections::BTreeMap;
use std::path::Path;

/// `App` has its objects, and no field of its own.
const FIELDS_OF_APP: usize = 10;

/// What needs three objects or more stays on `App`. Lower this when it shrinks; don't raise it.
const METHODS_OF_APP: usize = 195;

/// An object with more is about two subjects, and holds an object of its own for one of them
/// (`Machining` has `MachineFiles`, `Model3d` has `View3d`).
const FIELDS_OF_AN_OBJECT: usize = 20;
const METHODS_OF_AN_OBJECT: usize = 80;

#[derive(Default)]
struct Size {
    fields: usize,
    methods: usize,
}

#[test]
fn app_and_its_objects_stay_small() {
    let ui = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui");
    let mut sizes = BTreeMap::new();
    for source in sources(&ui.join("app")) {
        count(
            &source,
            "struct ",
            |l| l.contains(": ") && !l.starts_with("//"),
            |name, n| sizes.entry(name).or_insert_with(Size::default).fields = n,
        );
    }
    assert!(sizes.contains_key("App") && sizes.len() > 10, "the objects of App were not found");
    for source in sources(&ui) {
        count(&source, "impl ", is_method, |name, n| {
            if let Some(size) = sizes.get_mut(&name) {
                size.methods += n;
            }
        });
    }
    let too_big: Vec<String> = sizes
        .iter()
        .filter_map(|(name, size)| {
            let (fields, methods) =
                if name == "App" { (FIELDS_OF_APP, METHODS_OF_APP) } else { (FIELDS_OF_AN_OBJECT, METHODS_OF_AN_OBJECT) };
            (size.fields > fields || size.methods > methods)
                .then(|| format!("{name} has {} fields (at most {fields}) and {} methods (at most {methods})", size.fields, size.methods))
        })
        .collect();
    assert!(
        too_big.is_empty(),
        "{}.\nPut the method on the object, or the state inside it, that it is about: see \"The objects of `App`\" in ARCHITECTURE.md.",
        too_big.join("; ")
    );
}

/// The program's own files in a folder and below, as text.
fn sources(folder: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        if name.ends_with("tests") || name == "monkey" {
            continue;
        }
        if path.is_dir() {
            found.extend(sources(&path));
        } else if path.extension().is_some_and(|x| x == "rs") {
            found.push(std::fs::read_to_string(&path).unwrap());
        }
    }
    found
}

/// Tells the name of each block that starts with `keyword`, and how many of its lines `counts` takes.
fn count(source: &str, keyword: &str, counts: impl Fn(&str) -> bool, mut tell: impl FnMut(String, usize)) {
    let mut block: Option<(String, usize)> = None;
    for line in source.lines() {
        if let Some((name, n)) = &mut block {
            if line == "}" {
                tell(std::mem::take(name), *n);
                block = None;
            } else if line.strip_prefix("    ").is_some_and(|l| !l.starts_with(' ') && counts(l)) {
                *n += 1;
            }
        } else if !line.starts_with(' ') && line.ends_with(" {") {
            let after = line.strip_prefix(keyword).or_else(|| line.split_once(&format!(" {keyword}")).map(|(_, after)| after));
            block = after.and_then(|after| after.strip_suffix(" {")).map(|name| (name.to_string(), 0));
        }
    }
}

fn is_method(line: &str) -> bool {
    line.split_once("fn ").is_some_and(|(before, _)| matches!(before, "" | "const ") || before.starts_with("pub"))
}
