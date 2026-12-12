//! Machine files written the way the blocks say: units, origin, tools, dwells.

use super::*;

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
