//! Curves, and the first block of each kind of move.

use super::*;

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
