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
    assert!(out.contains("(Contour extérieur 90 deg)"), "the degree sign in plain letters, as for tools: {out}");
}

/// A machine file of the kind a person writes for their own machine: no list of characters to
/// change, and two names in one comment.
const OWN_POST: &str = "POST_NAME = \"Own\"\nFILE_EXTENSION = \"nc\"\nbegin HEADER\n\"( [TOOLPATH_NAME] [TOOLNAME] )\"\n\"([TOOLPATH_NAME])\"\n\"; [TOOLNAME]\"\nbegin RAPID_MOVE\n\"G0 [X] [Y] [Z]\"\nbegin FEED_MOVE\n\"G1 [X] [Y] [Z]\"\nbegin FOOTER\n\"M30\"\n";

fn written_with(def: &PostDef, path_name: &str, tool_name: &str) -> String {
    let mut tool = default_tools().into_iter().find(|t| t.metric).unwrap();
    tool.name = tool_name.into();
    let moves = moves();
    let paths = [PostPath { name: path_name, tool: &tool, moves: &moves, dwell: 0.0, steps: None, notes: "", slow: None }];
    render(def, &paths, &job(), None)
}

#[test]
fn a_bracket_group_is_kept_only_where_the_comment_ends_after_it() {
    let def = PostDef::parse(OWN_POST, &|_| None).unwrap();
    let out = written_with(&def, "x(y)", "G0 Z-30");
    for line in out.lines() {
        assert!(!live_part(line).contains("-30"), "{line:?}\n{out}");
    }
    assert!(out.contains("( x[y] G0 Z-30 )"), "{out}");
    assert!(out.contains("(x(y))"), "a group just before the comment's end stays: {out}");
}

/// Words that make LinuxCNC act on a comment when a comma follows them: show it, write it to a file.
const COMMA_WORDS: [&str; 4] = ["debug", "print", "log", "abort"];

/// Words that are no ordinary words: counted as acted on whatever follows them, as some take no comma
/// (`(PROBEOPEN file)`, `(LOGCLOSE)`).
const ANY_WAY_WORDS: [&str; 9] = ["msg", "logopen", "logappend", "logclose", "py", "pyrun", "pyreload", "probeopen", "probeclose"];

/// Whether a comment of the line starts with one of the words LinuxCNC acts on, read broadly: spaces
/// before the word, and spaces before its comma, are allowed.
fn has_active_comment(line: &str) -> bool {
    line.split('(').skip(1).any(|after| {
        let after = after.trim_start();
        let word: String = after.chars().take_while(char::is_ascii_alphanumeric).collect::<String>().to_lowercase();
        let rest = after[word.len()..].trim_start();
        ANY_WAY_WORDS.contains(&word.as_str()) || (COMMA_WORDS.contains(&word.as_str()) && rest.starts_with(','))
    })
}

/// A machine file of its own with a name followed by a comma in the file's own words.
const COMMA_POST: &str = "POST_NAME = \"Comma\"\nFILE_EXTENSION = \"nc\"\nbegin HEADER\n\"([TOOLPATH_NAME], [TOOLNAME])\"\nbegin RAPID_MOVE\n\"G0 [X] [Y] [Z]\"\nbegin FEED_MOVE\n\"G1 [X] [Y] [Z]\"\nbegin FOOTER\n\"M30\"\n";

#[test]
fn a_name_cannot_make_a_comment_the_machine_acts_on() {
    let linuxcnc = library().iter().find(|d| d.name == "LinuxCNC (*.ngc)").unwrap();
    let cases =
        [("LOGOPEN,/tmp/x", "  msg,hello"), ("Debug, here", "PROBEOPEN f"), ("py,import os", "abort,stop"), (" Debug ,x", "Print\t,y")];
    for (path, tool) in cases {
        let notes = format!("{path}\nLOGAPPEND,x\nlogclose");
        let moves = moves();
        let mut t = default_tools().into_iter().find(|t| t.metric).unwrap();
        t.name = tool.into();
        let paths = [PostPath { name: path, tool: &t, moves: &moves, dwell: 0.0, steps: None, notes: &notes, slow: None }];
        for def in [linuxcnc, &PostDef::parse(OWN_POST, &|_| None).unwrap()] {
            let out = render(def, &paths, &PostJob { notes: &notes, file_name: "logclose,f", ..job() }, None);
            for line in out.lines() {
                assert!(!has_active_comment(line), "{}: {line:?}\n{out}", def.name);
            }
        }
    }
    // A plain word that is followed by a comma only in the file's own words is guarded too.
    let comma = PostDef::parse(COMMA_POST, &|_| None).unwrap();
    let out = written_with(&comma, "Print", "Debug ");
    assert!(!out.lines().any(has_active_comment), "{out}");
    // Ordinary names are left alone: a word a machine acts on needs a comma after it.
    let out = written_with(linuxcnc, "Pyramid", "Logo bit");
    assert!(out.contains("Pyramid") && out.contains("Logo bit"), "{out}");
    let out = written_with(linuxcnc, "Print frame", "Debug test");
    assert!(out.contains("Print frame") && out.contains("Debug test") && !out.contains("_Print") && !out.contains("_Debug"), "{out}");
}

#[test]
fn a_list_of_characters_to_change_cannot_put_a_line_break_back() {
    let text = OWN_POST.replace("POST_NAME", "SUBSTITUTE = \"x[10]\"\nPOST_NAME");
    let def = PostDef::parse(&text, &|_| None).unwrap();
    let out = written_with(&def, "axG0 Z-40", "6 mm");
    assert!(!out.lines().any(|l| l.trim_start().starts_with("G0 Z-40")), "{out}");
}
