//! Names read from someone else's file, written through every machine file that comes with Burin:
//! a line break or a bracket in them must never leave a command outside a comment.

use super::{job, moves};
use crate::postp::{library::library, render, PostDef, PostJob};
use crate::toolpath::{default_tools, PostPath, Tool};

/// What a toolpath, a tool and a file name could be called by someone who wants the machine to
/// plunge: each tries to end its comment and start a fast move of its own.
const PATH_NAME: &str = "Profile 1\nG0 Z-40";
const TOOL_NAME: &str = "6 mm) G0 Z-30 (x";
const OTHER_PATH_NAME: &str = "Pocket\r\nG0 Z-41\u{2028}G0 Z-42\u{85}G0 Z-43\u{b}G0 Z-44";
const OTHER_TOOL_NAME: &str = "V-Bit\n; G0 Z-31 (y) G0 Z-32";
const FILE_NAME: &str = "plate)\nG0 Z-45 (";

/// The heights the names above try to plunge to.
const PLUNGES: [&str; 9] = ["-30", "-31", "-32", "-40", "-41", "-42", "-43", "-44", "-45"];

/// What of a line a machine runs: comments in brackets taken out (each ending at the first closing
/// bracket, as most machines read them), and the rest from a line comment mark on.
fn live_part(line: &str) -> String {
    let mut live = String::new();
    let mut in_comment = false;
    for c in line.chars() {
        match c {
            '(' if !in_comment => in_comment = true,
            ')' if in_comment => in_comment = false,
            c if !in_comment => live.push(c),
            _ => {}
        }
    }
    let end = [";", "'", "//"].iter().filter_map(|mark| live.find(mark)).min().unwrap_or(live.len());
    live[..end].to_string()
}

fn tools() -> [Tool; 2] {
    let mut first = default_tools().into_iter().find(|t| t.metric).unwrap();
    first.name = TOOL_NAME.into();
    first.number = 1;
    let mut second = first.clone();
    second.name = OTHER_TOOL_NAME.into();
    second.number = 2;
    second.dia = 3.0;
    [first, second]
}

fn written(def: &PostDef) -> String {
    let [first, second] = tools();
    let moves = moves();
    let paths = [
        PostPath { name: PATH_NAME, tool: &first, moves: &moves, dwell: 0.0, steps: None, notes: "", slow: None },
        PostPath { name: OTHER_PATH_NAME, tool: &second, moves: &moves, dwell: 0.0, steps: None, notes: "", slow: None },
        PostPath { name: PATH_NAME, tool: &second, moves: &moves, dwell: 0.0, steps: None, notes: "", slow: None },
    ];
    render(def, &paths, &PostJob { file_name: FILE_NAME, ..job() }, None)
}

#[test]
fn names_from_a_file_add_no_command_to_any_machine_file() {
    let posts = library();
    for wanted in ["Marlin CNC (mm) (*.gcode)", "PlanetCNC (mm) (*.gcode)", "ShopBot (mm) (*.sbp)", "LinuxCNC (*.ngc)"] {
        assert!(posts.iter().any(|d| d.name == wanted), "{wanted} comes with Burin");
    }
    for def in posts {
        let out = written(def);
        for line in out.lines() {
            let live = live_part(line);
            assert!(!line.trim_start().starts_with("G0 Z-"), "{}: a line of its own from a name: {line:?}", def.name);
            for depth in PLUNGES {
                assert!(!live.contains(depth), "{}: {depth} left outside a comment in {line:?}\n{out}", def.name);
            }
        }
    }
}

#[test]
fn ordinary_names_are_written_as_they_are() {
    let planetcnc = library().iter().find(|d| d.name == "PlanetCNC (mm) (*.gcode)").unwrap();
    let mut tool = default_tools().into_iter().find(|t| t.metric).unwrap();
    tool.name = "End Mill (3 mm)".into();
    let moves = moves();
    let paths = [PostPath { name: "Contour extérieur 90°", tool: &tool, moves: &moves, dwell: 0.0, steps: None, notes: "", slow: None }];
    let out = render(planetcnc, &paths, &job(), None);
    assert!(out.contains("(End Mill (3 mm))"), "{out}");
    assert!(out.contains("(Contour extérieur 90°)"), "{out}");
}
