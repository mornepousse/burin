//! Tests of reading post processor files and of writing machine files with them.

use super::number_format::parse_format;
use super::post_def::decode;
use super::*;
use crate::toolpath::{default_tools, Move, PostPath, Tool};

mod arcs;
mod hostile_names;
mod planetcnc;
mod remembering;
mod writing;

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
