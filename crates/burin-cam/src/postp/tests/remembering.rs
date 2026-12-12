//! What a file leaves out because the machine knows it already, and its tool list.

use super::*;

/// A machine that remembers everything: what the settings and fields below change in its files.
const REMEMBERING: &str = r#"
POST_NAME = "Remembers"
NUMBER_TOOLS = "YES"
REMEMBER_BETWEEN_TOOLPATHS = "YES"
SKIP_STILL_MOVES = "YES"
VAR A = [X|C| X|1.3]
VAR B = [Y|C| Y|1.3]
VAR C = [Z|C| Z|1.3]
VAR D = [F|C| F|1.0]
begin HEADER
"([LIST_T] = [LIST_TOOLNAME])"
"T[T]"
begin RAPID_MOVE
"G0[X][Y][Z]"
begin FEED_MOVE
"G1[X][Y][Z][F]"
begin PLUNGE_MOVE
"G1[X][Y][Z][F!]"
begin FEED_RETRACT_MOVE
"G1[X][Y][Z][F!]"
begin CW_ARC_MOVE
"G2[X!][Y!][Z][F]"
begin CCW_ARC_MOVE
"G3[X!][Y!][Z][F]"
begin TOOLCHANGE
"T[T]"
begin DWELL_MOVE
"G4"
"#;

/// The lines of a file for these paths, each a tool and its moves, by the machine that remembers.
fn remembered(paths: &[(&Tool, &[Move])], with: &str) -> Vec<String> {
    let def = PostDef::parse(&format!("{REMEMBERING}{with}"), &|_| None).unwrap();
    assert!(def.notes.is_empty(), "{:?}", def.notes);
    let paths: Vec<PostPath> =
        paths.iter().map(|(tool, moves)| PostPath { name: "p", tool, moves, dwell: 0.5, steps: None, notes: "", slow: None }).collect();
    render(&def, &paths, &job(), None).lines().map(str::to_string).collect()
}

fn slow_tool(number: u32, name: &str) -> Tool {
    let mut t = mm_tool();
    (t.number, t.name, t.feed, t.plunge) = (number, name.into(), 800.0, 300.0);
    t
}

#[test]
fn a_file_can_list_its_tools_and_number_those_that_have_none() {
    let (one, two) = (slow_tool(7, "Seven"), slow_tool(0, "None (3 mm)"));
    let up = [Move { p: [1.0, 1.0, 5.0], rapid: true, join: false }];
    let text = remembered(&[(&one, &up), (&two, &up), (&one, &up)], "");
    assert_eq!(text[..3], ["(7 = Seven)", "(2 = None (3 mm))", "T7"], "each tool once: {text:?}");
    assert_eq!(text.iter().filter(|l| *l == "T2").count(), 1, "{text:?}");
    let text = remembered(&[(&two, &up)], "NUMBER_TOOLS = \"NO\"\n");
    assert_eq!(text[0], "(0 = None (3 mm))", "only when asked");
}

#[test]
fn a_file_can_leave_out_what_the_machine_knows_from_the_toolpath_before() {
    let t = slow_tool(1, "One");
    let first = [Move { p: [1.0, 2.0, 5.0], rapid: true, join: false }];
    let second = [Move { p: [1.0, 2.0, 5.0], rapid: true, join: false }, Move { p: [3.0, 2.0, 5.0], rapid: true, join: false }];
    let text = remembered(&[(&t, &first), (&t, &second)], "");
    assert_eq!(text[2..], ["G0 X1.000 Y2.000 Z5.000", "G0 X3.000"]);
    let text = remembered(&[(&t, &first), (&t, &second)], "REMEMBER_BETWEEN_TOOLPATHS = \"NO\"\n");
    assert_eq!(text[2..], ["G0 X1.000 Y2.000 Z5.000", "G0 X1.000 Y2.000 Z5.000", "G0 X3.000"]);
    let other = slow_tool(2, "Two");
    let text = remembered(&[(&t, &first), (&other, &second)], "");
    assert_eq!(text[3..], ["G0 X1.000 Y2.000 Z5.000", "T2", "G0 X1.000 Y2.000 Z5.000", "G0 X3.000"], "a new tool forgets");
}

#[test]
fn a_move_too_small_for_the_files_numbers_is_left_out_when_asked() {
    let t = slow_tool(1, "One");
    let cut = |p| Move { p, rapid: false, join: false };
    let moves =
        [Move { p: [1.0, 2.0, 5.0], rapid: true, join: false }, cut([1.0, 2.0, -1.0]), cut([1.0001, 2.0, -1.0]), cut([4.0, 2.0, -1.0])];
    let text = remembered(&[(&t, &moves)], "");
    assert_eq!(text[2..], ["G0 X1.000 Y2.000 Z5.000", "G1 Z-1.000 F300", "G1 X4.000 F800"]);
    let text = remembered(&[(&t, &moves)], "SKIP_STILL_MOVES = \"NO\"\n");
    assert_eq!(text[4], "G1 F800");
}

#[test]
fn a_cutting_move_straight_up_has_its_own_block_and_a_field_can_be_written_unchanged() {
    let t = slow_tool(1, "One");
    let cut = |p| Move { p, rapid: false, join: false };
    let moves = [Move { p: [1.0, 2.0, 5.0], rapid: true, join: false }, cut([1.0, 2.0, -1.0]), cut([1.0, 2.0, -2.0]), cut([1.0, 2.0, 1.0])];
    let text = remembered(&[(&t, &moves)], "");
    assert_eq!(text[3..], ["G1 Z-1.000 F300", "G1 Z-2.000 F300", "G1 Z1.000 F300"], "its speed each time");
}

#[test]
fn accents_take_one_byte_when_the_file_asks_for_that() {
    let def = |with: &str| PostDef::parse(&format!("{REMEMBERING}{with}"), &|_| None).unwrap();
    let text = || "poign\u{e9}es \u{20ac}".to_string();
    assert_eq!(def("ENCODING = \"LATIN1\"\n").file_bytes(text()), b"poign\xE9es ?");
    assert_eq!(def("").file_bytes(text()), text().into_bytes());
}
