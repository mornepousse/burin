//! Tests of reading post processor files and of writing machine files with them.

use super::number_format::parse_format;
use super::post_def::decode;
use super::*;
use crate::cam::toolpath::{default_tools, Move, PostPath, Tool};

mod planetcnc;

/// A whole post processor file, with every kind of block.
const SAMPLE: &str = r#"
+ A made-up machine, written for this test.
POST_NAME = "Test Router (mm) (*.tap)"
FILE_EXTENSION = "tap"
UNITS = "MM"
LINE_NUMBER_START = 100
LINE_NUMBER_INCREMENT = 10
LINE_NUMBER_MAXIMUM = 999999
LINE_ENDING = "[13][10]"
SUBSTITUTE = "([91])[93]"

VAR LINE_NUMBER = [N|A|N|1.0]
VAR SPINDLE_SPEED = [S|A|S|1.0]
VAR FEED_RATE = [F|C| F|1.1]
VAR CUT_RATE = [FC|C|F|1.0]
VAR PLUNGE_RATE = [FP|C|F|1.0|0.5]
VAR X_POSITION = [X|C| X|1.3]
VAR Y_POSITION = [Y|C| Y|1.3]
VAR Z_POSITION = [Z|C| Z|1.3]
VAR X_HOME_POSITION = [XH|A| X|1.3]
VAR Y_HOME_POSITION = [YH|A| Y|1.3]
VAR Z_HOME_POSITION = [ZH|A| Z|1.3]
VAR SAFE_Z_HEIGHT = [SAFEZ|A|Z|1.3]
VAR DWELL_TIME = [DWELL|A|P|1.2]

begin HEADER
"( [TP_FILENAME].[TP_EXT] by [PRODUCT] )"
"( Tool: [TOOLNAME] D=[TOOL_DIAMETER] )"
"[N] G21 G90"
"[N] T[T] M6 [MYSTERY]"
"[N] [S] M3"

begin RAPID_MOVE
"[N] G0[X][Y][Z]"

begin FIRST_FEED_MOVE
"[N] G1[X][Y][Z][F]"

begin FEED_MOVE
"[N][X][Y][Z]"

begin PLUNGE_MOVE
"[N] G1[X][Y][Z][F]"

begin DWELL_MOVE
"[N] G4 [DWELL]"

begin TOOLCHANGE
"( Next: [TOOLPATH_NAME] )"
"[N] M5"
"[N] T[T] M6"
"[N] [S] M3"

begin NEW_SEGMENT
"( Same tool: [TOOLPATH_NAME] )"

begin FIRST_CW_ARC_MOVE
"[N] G2[X][Y][I][J][F] [ARCS_ARE_NOT_CHECKED]"

begin CW_ARC_MOVE
"[N] G2[X][Y][I][J]"

begin FIRST_CCW_ARC_MOVE
"[N] G3[X][Y][I][J][F]"

begin CCW_ARC_MOVE
"[N] G3[X][Y][I][J]"

begin FOOTER
"[N] M5"
"[N] M30"
"%"
"#;

fn def() -> PostDef {
    PostDef::parse(SAMPLE, &|_| None).unwrap()
}

fn job() -> PostJob<'static> {
    PostJob {
        origin: [0.0, 0.0],
        z_shift: 0.0,
        scale: 1.0,
        metric: true,
        job_metric: true,
        blend: None,
        size: [100.0, 50.0, 10.0],
        home: [0.0, 0.0, 20.0],
        safe_z: 5.0,
        file_name: "plate",
        notes: "",
        date: "2026-11-04".into(),
        time: "12:00".into(),
    }
}

fn mm_tool() -> Tool {
    default_tools().into_iter().find(|t| t.metric).unwrap()
}

fn moves() -> Vec<Move> {
    let r = |p| Move { p, rapid: true, join: false };
    let f = |p| Move { p, rapid: false, join: false };
    vec![r([0.0, 0.0, 20.0]), r([10.0, 5.0, 5.0]), f([10.0, 5.0, -2.0]), f([20.0, 5.0, -2.0]), f([20.0, 15.0, -2.0]), r([20.0, 15.0, 5.0])]
}

fn lines(text: &str) -> Vec<String> {
    text.split("\r\n").map(str::to_string).collect()
}

#[test]
fn settings_and_formats_are_read() {
    let d = def();
    assert_eq!(d.name, "Test Router (mm) (*.tap)");
    assert_eq!(d.extension, "tap");
    assert_eq!(d.metric, Some(true));
    assert_eq!(d.line_ending, "\r\n");
    let x = &d.formats["X"];
    assert_eq!(x.prefix, " X", "the space in the prefix is kept");
    assert!(!x.always);
    assert_eq!(x.decimals, 3);
    assert_eq!(d.formats["FP"].scale, 0.5);
    assert!(d.formats["S"].always);
}

#[test]
fn notes_go_in_line_by_line_and_cannot_close_a_comment() {
    let text = "POST_NAME = \"x\"\nFILE_EXTENSION = \"nc\"\nbegin HEADER\n\"([FILE_NOTES])\"\n\"[TOOL_NOTES]!\"\n\"<[TOOLPATH_NOTES]>\"\n\"G0 X1\"\nbegin RAPID_MOVE\n\"G0\"\nbegin FEED_MOVE\n\"G1\"\nbegin FOOTER\n\"M30\"\n";
    let tool = Tool { notes: "One\nTwo".into(), ..default_tools().remove(0) };
    let moves = [Move { p: [0.0, 0.0, 5.0], rapid: true, join: false }];
    let paths =
        [PostPath { name: "a", tool: &tool, moves: &moves, dwell: 0.0, steps: None, notes: "Climb (careful)\nThen clean", slow: None }];
    let written = |def: &PostDef, notes: &str| render(def, &paths, &PostJob { notes, ..job() }, None);

    // No list in the file: brackets still can't end the comment early.
    let plain = PostDef::parse(text, &|_| None).unwrap();
    let out = written(&plain, "First (see below) M30\r\n\nSecond\n");
    assert!(out.contains("(First [see below] M30)\n(Second)\n"), "{out}");
    assert!(out.contains("One!\nTwo!\n"), "{out}");
    assert_eq!(out.matches("G0 X1").count(), 1, "only lines with notes repeat");
    assert!(out.contains("<Climb [careful]>\n<Then clean>\n"), "{out}");

    // Nothing to say: the line still comes once.
    assert!(written(&plain, "").contains("()\n"));

    // A list in the file is used instead, and on names as well.
    let own = PostDef::parse(&format!("SUBSTITUTE = \"(<)>e[51]\"\n{text}"), &|_| None).unwrap();
    assert_eq!(own.substitute, [('(', '<'), (')', '>'), ('e', '3')]);
    let out = written(&own, "see (me)");
    assert!(out.contains("(s33 <m3>)"), "{out}");
}

#[test]
fn what_can_not_be_honoured_is_listed() {
    let d = def();
    assert!(!d.notes.iter().any(|n| n.contains("SUBSTITUTE")), "this one is applied now: {:?}", d.notes);
    assert_eq!(d.substitute, [('(', '['), (')', ']')]);
    assert!(d.notes.iter().any(|n| n.contains("[MYSTERY]")), "{:?}", d.notes);
    assert!(!d.notes.iter().any(|n| n.contains("ARCS_ARE_NOT_CHECKED")), "arc blocks are never written");
}

#[test]
fn a_file_is_written_the_way_the_blocks_say() {
    let t = mm_tool();
    let m = moves();
    let text = render(
        &def(),
        &[PostPath { name: "Profile 1", tool: &t, moves: &m, dwell: 0.0, steps: None, notes: "", slow: None }],
        &job(),
        None,
    );
    let l = lines(&text);
    assert_eq!(l[0], "( plate.tap by Burin )");
    // The file's SUBSTITUTE keeps the brackets in a tool's name from closing the comment early.
    assert_eq!(l[1], format!("( Tool: {} D=2.000 )", t.name.replace('(', "[").replace(')', "]")));
    assert_eq!(l[2], "N100 G21 G90");
    assert_eq!(l[3], format!("N110 T{} M6 ", t.number), "an unknown field is left blank");
    assert_eq!(l[4], "N120 S18000 M3");
    // First move to home writes all three axes, then only what changed.
    assert_eq!(l[5], "N130 G0 X0.000 Y0.000 Z20.000");
    assert_eq!(l[6], "N140 G0 X10.000 Y5.000 Z5.000");
    assert_eq!(l[7], format!("N150 G1 Z-2.000 F{:.1}", t.plunge), "plunging at the plunge rate");
    assert_eq!(l[8], format!("N160 G1 X20.000 F{:.1}", t.feed), "the first cut uses its own block and the cut rate");
    assert_eq!(l[9], "N170 Y15.000", "after that only what changed");
    assert_eq!(l[10], "N180 G0 Z5.000");
    assert_eq!(l[11], "N190 M5");
    assert_eq!(l[12], "N200 M30");
    assert_eq!(l[13], "%");
}

#[test]
fn units_origin_and_bed_zero_apply() {
    let t = mm_tool();
    let m = moves();
    let j = PostJob { origin: [10.0, 5.0], z_shift: 10.0, scale: 2.0, ..job() };
    let text = render(&def(), &[PostPath { name: "p", tool: &t, moves: &m, dwell: 0.0, steps: None, notes: "", slow: None }], &j, None);
    assert!(text.contains(" X0.000 Y0.000 Z30.000"), "{text}");
    assert!(text.contains(&format!(" Z16.000 F{:.1}", t.plunge * 2.0)), "{text}");
}

/// A tool kept in inches in a millimetre job is written with its numbers in millimetres: the
/// same file as the tool in millimetres gives.
#[test]
fn a_tool_in_another_unit_than_the_job_is_written_in_the_jobs() {
    let t = mm_tool();
    let inch = t.in_units(false);
    assert!(!inch.metric && (inch.feed - t.feed / 25.4).abs() < 1e-9);
    let m = moves();
    let written = |tool: &Tool| {
        render(&def(), &[PostPath { name: "p", tool, moves: &m, dwell: 0.0, steps: None, notes: "", slow: None }], &job(), None)
    };
    let text = written(&inch);
    assert!(text.contains(&format!(" Z-2.000 F{:.1}", t.plunge)), "{text}");
    assert!(text.contains(&format!("F{:.1}", t.feed)), "{text}");
    assert_eq!(text, written(&t));
    // And a millimetre tool in an inch job, written in inches.
    let inch_job = PostJob { metric: false, job_metric: false, ..job() };
    let text =
        render(&def(), &[PostPath { name: "p", tool: &t, moves: &m, dwell: 0.0, steps: None, notes: "", slow: None }], &inch_job, None);
    assert!(text.contains(&format!("F{:.1}", t.plunge / 25.4)) && text.contains(&format!("F{:.1}", t.feed / 25.4)), "{text}");
}

#[test]
fn tool_changes_and_segments_use_their_blocks() {
    let tools = default_tools();
    let (a, b) = (tools[0].clone(), tools[1].clone());
    let m = moves();
    let paths = [
        PostPath { name: "One", tool: &a, moves: &m, dwell: 0.0, steps: None, notes: "", slow: None },
        PostPath { name: "Two", tool: &a, moves: &m, dwell: 0.0, steps: None, notes: "", slow: None },
        PostPath { name: "Three", tool: &b, moves: &m, dwell: 0.0, steps: None, notes: "", slow: None },
    ];
    let text = render(&def(), &paths, &job(), None);
    assert!(text.contains("( Same tool: Two )"), "{text}");
    assert!(text.contains("( Next: Three )"), "{text}");
    assert!(!text.contains("( Next: Two )"));
    let after = text.split("( Next: Three )").nth(1).unwrap();
    assert!(after.contains(" X0.000 Y0.000 Z20.000"), "all axes are repeated after a tool change");
}

#[test]
fn dwell_is_written_at_the_bottom_of_a_hole() {
    let t = mm_tool();
    let m = vec![
        Move { p: [5.0, 5.0, 5.0], rapid: true, join: false },
        Move { p: [5.0, 5.0, -3.0], rapid: false, join: false },
        Move { p: [5.0, 5.0, 5.0], rapid: true, join: false },
    ];
    let text =
        render(&def(), &[PostPath { name: "d", tool: &t, moves: &m, dwell: 0.25, steps: None, notes: "", slow: None }], &job(), None);
    assert!(text.contains("G4 P0.25"), "{text}");
}

#[test]
fn a_file_without_special_blocks_still_works() {
    let small = "POST_NAME = \"Tiny\"\nVAR X_POSITION = [X|A|X|1.1]\nbegin RAPID_MOVE\n\"G0 [X]\"\nbegin FEED_MOVE\n\"G1 [X]\"\n";
    let d = PostDef::parse(small, &|_| None).unwrap();
    assert_eq!(d.metric, None);
    let t = mm_tool();
    let m = moves();
    let text = render(&d, &[PostPath { name: "p", tool: &t, moves: &m, dwell: 0.0, steps: None, notes: "", slow: None }], &job(), None);
    assert!(text.contains("G1 X20.0"), "{text}");
    assert!(text.ends_with('\n'));
}

#[test]
fn number_formats_handle_sign_padding_scale_and_negative_zero() {
    let (_, f) = parse_format("[Z|A|Z|+1.2]").unwrap();
    assert_eq!(f.write(1.5), "Z+1.50");
    assert_eq!(f.write(-1.5), "Z-1.50");
    assert_eq!(f.write(-0.0001), "Z+0.00");
    let (_, n) = parse_format("[N|A|N|04.0]").unwrap();
    assert_eq!(n.write(7.0), "N0007");
    let (_, s) = parse_format("[F|C|F|1.1|0.0166]").unwrap();
    assert_eq!(s.write(1000.0), "F16.6");
}

#[test]
fn line_numbers_wrap_at_the_maximum() {
    let text = "POST_NAME = \"W\"\nLINE_NUMBER_START = 1\nLINE_NUMBER_INCREMENT = 1\nLINE_NUMBER_MAXIMUM = 2\nVAR N = [N|A|N|1.0]\nbegin HEADER\n\"[N]\"\n\"[N]\"\n\"[N]\"\nbegin RAPID_MOVE\n\"\"\nbegin FEED_MOVE\n\"\"\n";
    let d = PostDef::parse(text, &|_| None).unwrap();
    let t = mm_tool();
    let out = render(&d, &[PostPath { name: "p", tool: &t, moves: &[], dwell: 0.0, steps: None, notes: "", slow: None }], &job(), None);
    assert!(out.starts_with("N1\nN2\nN1\n"), "{out}");
}

#[test]
fn a_base_file_supplies_what_the_child_leaves_out() {
    let base = "POST_NAME = \"Base\"\nFILE_EXTENSION = \"nc\"\nUNITS = \"INCHES\"\nVAR X_POSITION = [X|A|X|1.3]\nbegin RAPID_MOVE\n\"BASE G0 [X]\"\nbegin FEED_MOVE\n\"BASE G1 [X]\"\n";
    let child = "POST_NAME = \"Child\"\nPOST_BASE = \"base.pp\"\nVAR X_POSITION = [X|A|X|1.1]\nbegin FEED_MOVE\n\"CHILD G1 [X]\"\n";
    let d = PostDef::parse(child, &|n| (n == "base.pp").then(|| base.to_string())).unwrap();
    assert_eq!(d.name, "Child");
    assert_eq!(d.metric, Some(false));
    assert_eq!(d.blocks["RAPID_MOVE"], vec!["BASE G0 [X]".to_string()]);
    assert_eq!(d.blocks["FEED_MOVE"], vec!["CHILD G1 [X]".to_string()]);
    assert_eq!(d.formats["X"].decimals, 1);
    let missing = PostDef::parse(child, &|_| None).unwrap_err();
    assert!(missing.contains("base.pp"), "{missing}");
}

#[test]
fn files_that_are_not_post_processors_are_refused_with_a_reason() {
    assert!(PostDef::parse("just some text\nmore text", &|_| None).unwrap_err().contains("POST_NAME"));
    assert!(PostDef::parse("POST_NAME = \"x\"\nbegin HEADER\n\"G21\"\n", &|_| None).unwrap_err().contains("blocks"));
}

#[test]
fn old_style_text_and_windows_line_ends_are_read() {
    let mut bytes = b"POST_NAME = \"Caf\xE9\"\r\nbegin RAPID_MOVE\r\n\"G0\"\r\nbegin FEED_MOVE\r\n\"G1\"\r\n".to_vec();
    assert_eq!(PostDef::parse(&decode(&bytes), &|_| None).unwrap().name, "Caf\u{e9}");
    let mut with_bom = vec![0xEF, 0xBB, 0xBF];
    with_bom.append(&mut bytes);
    assert!(decode(&with_bom).starts_with("POST_NAME"));
}

#[test]
fn today_is_written_as_a_real_date() {
    let (date, time) = now_strings();
    assert_eq!(date.len(), 10);
    assert!(date.starts_with("20"), "{date}");
    assert_eq!(time.len(), 5);
}

fn circle_moves() -> Vec<Move> {
    let mut m = vec![Move { p: [7.0, 5.0, 5.0], rapid: true, join: false }];
    for i in 0..=256 {
        let a = i as f64 / 256.0 * std::f64::consts::TAU;
        m.push(Move { p: [5.0 + 2.0 * a.cos(), 5.0 + 2.0 * a.sin(), -1.0], rapid: false, join: false });
    }
    m
}

#[test]
fn curves_use_the_arc_blocks_when_asked_and_their_centres_are_always_written() {
    let t = mm_tool();
    let m = circle_moves();
    let path = [PostPath { name: "p", tool: &t, moves: &m, dwell: 0.0, steps: None, notes: "", slow: None }];
    let plain = render(&def(), &path, &job(), None);
    assert!(!plain.contains("G3"));
    // Without a way to write the centres, it stays with straight moves.
    assert!(!render(&def(), &path, &job(), Some(0.012)).contains(" G3 "));
    let with_centres = SAMPLE.replacen(
        "begin FIRST_CW_ARC_MOVE",
        "VAR ARC_CENTRE_I_INC_POSITION = [I|A|I|1.0|3]\nVAR ARC_CENTRE_J_INC_POSITION = [J|A|J|1.0|3]\n\nbegin FIRST_CW_ARC_MOVE",
        1,
    );
    let d = PostDef::parse(&with_centres, &|_| None).unwrap();
    assert!(d.formats.contains_key("I"), "{:?}", d.formats.keys());
    let text = render(&d, &path, &job(), Some(0.012));
    assert!(text.contains("G3"), "{text}");
    assert!(text.lines().count() < plain.lines().count() / 5, "{} vs {}", text.lines().count(), plain.lines().count());
    for line in text.lines().filter(|l| l.contains("G3")) {
        assert!(line.contains(" I") && line.contains(" J") || line.contains('I') && line.contains('J'), "{line}");
    }
}

#[test]
fn a_post_processor_without_arc_blocks_gets_straight_moves() {
    let no_arcs = SAMPLE.replace("begin FIRST_CCW_ARC_MOVE", "begin UNUSED_ONE").replace("begin CCW_ARC_MOVE", "begin UNUSED_TWO");
    let d = PostDef::parse(&no_arcs, &|_| None).unwrap();
    let t = mm_tool();
    let m = circle_moves();
    let text =
        render(&d, &[PostPath { name: "p", tool: &t, moves: &m, dwell: 0.0, steps: None, notes: "", slow: None }], &job(), Some(0.012));
    assert!(!text.contains(" G2 ") && !text.contains(" G3 "), "{text}");
}

#[test]
fn each_kind_of_move_uses_its_first_block_only_when_the_kind_changes() {
    let mut d = def();
    for (name, line) in [
        ("INITIAL_RAPID_MOVE", "INIT [X]"),
        ("FIRST_RAPID_MOVE", "G0 [X]"),
        ("RAPID_MOVE", "[X]"),
        ("FIRST_PLUNGE_MOVE", "DOWN1 [Z]"),
        ("PLUNGE_MOVE", "DOWN [Z]"),
        ("FIRST_FEED_MOVE", "G1 [X]"),
        ("FEED_MOVE", "[X]"),
        ("RETRACT_MOVE", "UP [Z]"),
        ("FEED_RATE_CHANGE", "RATE [F]"),
        ("NEW_SEGMENT", "SEGMENT"),
        ("TOOLCHANGE", "CHANGE"),
    ] {
        d.blocks.insert(name.to_string(), vec![line.to_string()]);
    }
    d.blocks.insert("HEADER".to_string(), vec!["HEAD".to_string()]);
    d.blocks.insert("FOOTER".to_string(), vec!["FOOT".to_string()]);
    let m = |p: [f64; 3], rapid: bool| Move { p, rapid, join: false };
    let one = vec![
        m([10.0, 0.0, 5.0], true),
        m([20.0, 0.0, 5.0], true),
        m([20.0, 0.0, -2.0], false),
        m([30.0, 0.0, -2.0], false),
        m([40.0, 0.0, -2.0], false),
        m([40.0, 0.0, 5.0], true),
    ];
    let (t, mut other) = (mm_tool(), mm_tool());
    other.number += 1;
    let path = |tool, moves| PostPath { name: "P", tool, moves, dwell: 0.0, steps: None, notes: "", slow: None };
    let text = render(&d, &[path(&t, &one), path(&t, &one), path(&other, &one)], &job(), None);
    let blocks: Vec<String> = text
        .lines()
        .map(|l| {
            l.split_whitespace().next().unwrap_or("").trim_end_matches(|c: char| c.is_ascii_digit() || c == '.' || c == '-').to_string()
        })
        .collect();
    let first = ["HEAD", "INIT", "X", "RATE", "DOWN", "RATE", "G", "X", "UP"];
    assert!(blocks[..9].iter().zip(first).all(|(b, f)| b.starts_with(f)), "{text}");
    // The next toolpath starts over with the first block, and repeats what the last one set.
    let second = text.lines().position(|l| l == "SEGMENT").unwrap();
    assert!(text.lines().nth(second + 1).unwrap().starts_with("G0  X10"), "{text}");
    // With a new tool, both lines, and then the block for after a change of tool.
    let change = text.lines().position(|l| l == "CHANGE").unwrap();
    assert_eq!(text.lines().nth(change + 1), Some("SEGMENT"));
    assert!(text.lines().nth(change + 2).unwrap().starts_with("INIT  X10"), "{text}");
    assert_eq!(text.lines().last(), Some("FOOT"));
}

#[test]
fn a_file_can_ask_to_come_down_at_the_plunge_rate_the_whole_way() {
    let m = |p: [f64; 3], rapid: bool| Move { p, rapid, join: false };
    let moves = vec![m([10.0, 0.0, 15.0], true), m([10.0, 0.0, 2.0], true), m([10.0, 0.0, -3.0], false)];
    let t = mm_tool();
    let mut d = def();
    d.blocks.insert("PLUNGE_MOVE".to_string(), vec!["DOWN [Z]".to_string()]);
    let text = |d: &PostDef| {
        render(d, &[PostPath { name: "P", tool: &t, moves: &moves, dwell: 0.0, steps: None, notes: "", slow: None }], &job(), None)
    };
    assert_eq!(text(&d).lines().filter(|l| l.contains("DOWN")).count(), 1, "fast to just above, by default");
    d.rapid_plunge = false;
    assert_eq!(text(&d).lines().filter(|l| l.contains("DOWN")).count(), 2, "{}", text(&d));
}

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
