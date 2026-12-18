//! Tests of reading saved toolpaths, their tools and their settings.

use super::text_bytes;
use crate::import::crv3d::compound::Compound;
use crate::import::crv3d::groups::group_members;
use crate::import::crv3d::layers::read_layers;
use crate::import::crv3d::objects::find_objects;
use crate::import::crv3d::read;
use crate::import::crv3d::samples::*;
use crate::import::crv3d::saved_options::{read_options, sequence_list, SavedOptions};
use crate::import::crv3d::saved_tool::read_tool;
use crate::import::crv3d::saved_toolpath::{pass_list, read_toolpaths, sources_ahead_of};
use crate::import::crv3d::settings::{read_settings, Setting};
use burin_cam::arcs::Step;

/// Toolpaths naming shapes the reading didn't find: BURIN_JOB=<file> cargo test unfound_sources -- --ignored --nocapture
#[test]
#[ignore = "probe: set BURIN_JOB=<job file> and run with --ignored"]
fn unfound_sources() {
    let Ok(file) = std::env::var("BURIN_JOB") else { return };
    let bytes = std::fs::read(&file).unwrap();
    let p = read(&bytes).unwrap();
    let c = Compound::open(&bytes).unwrap();
    let d = c.stream("VectorData", "2dDataV2").unwrap();
    let layer_marks: Vec<[u8; 16]> = read_layers(&d).iter().map(|(_, m, _)| *m).collect();
    let objects = find_objects(&d, &layer_marks);
    if std::env::var("BURIN_LAYERS").is_ok() {
        for (at, m, info) in read_layers(&d) {
            println!("  layer at {at} {:02x?} {}", &m[..4], info.name);
        }
    }
    if std::env::var("BURIN_NORMAL").is_ok() {
        let marker = b"Vectric__Version";
        if let Some(a) = d.windows(marker.len()).position(|w| w == marker) {
            for row in (a..a + 200).step_by(32) {
                let bytes = &d[row..(row + 32).min(d.len())];
                let hex: Vec<String> = bytes.iter().map(|b| format!("{b:02x}")).collect();
                let txt: String = bytes.iter().map(|b| if b.is_ascii_graphic() { *b as char } else { '.' }).collect();
                println!("  normal {row:6} {} {}", hex.join(""), txt);
            }
        }
    }
    if let Ok(h) = std::env::var("BURIN_MARK") {
        let want: Vec<u8> = (0..16).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
        for (k, m) in p.marks.iter().enumerate() {
            if m.as_slice() == want.as_slice() {
                let (lo, hi) = burin_geometry::geom::bbox(std::slice::from_ref(&p.shapes[k].1)).unwrap();
                println!("  mark is shape {k}: n {} closed {} box {lo:?} {hi:?}", p.shapes[k].1.pts.len(), p.shapes[k].1.closed);
            }
        }
        for (g, members) in group_members(&objects).0 {
            if members.iter().any(|m| m.as_slice() == want.as_slice()) {
                println!("  in group {:02x?}", &g[..4]);
            }
        }
    }
    for t in &p.toolpaths {
        let missing: Vec<&[u8; 16]> = t.sources.iter().filter(|s| !p.marks.contains(s)).collect();
        if missing.is_empty() {
            continue;
        }
        println!("{} ({}): {} sources, {} not found", t.name, t.kind, t.sources.len(), missing.len());
        for m in missing.iter().take(4) {
            println!("   missing {:02x?}", m);
            let at = d.windows(16).position(|w| w == m.as_slice());
            let obj = objects.iter().find(|o| &o.mark == *m);
            let context = at.map(|a| {
                let from = a.saturating_sub(60);
                let text: String =
                    d[from..(a + 80).min(d.len())].iter().map(|b| if b.is_ascii_graphic() { *b as char } else { '.' }).collect();
                text
            });
            println!("   mark at {:?}, object {:?}, around: {:?}", at, obj.map(|o| (o.at, o.children)), context);
            if let (Some(a), true) = (at, std::env::var("BURIN_HEX").is_ok()) {
                for row in (a.saturating_sub(std::env::var("BURIN_BACK").ok().and_then(|v| v.parse().ok()).unwrap_or(320))
                    ..(a + std::env::var("BURIN_FWD").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(64)).min(d.len()))
                    .step_by(32)
                {
                    let bytes = &d[row..(row + 32).min(d.len())];
                    let hex: Vec<String> = bytes.iter().map(|b| format!("{b:02x}")).collect();
                    let txt: String = bytes.iter().map(|b| if b.is_ascii_graphic() { *b as char } else { '.' }).collect();
                    println!("     {row:6} {} {}", hex.join(""), txt);
                }
            }
        }
    }
}

#[test]
fn a_pocket_finds_its_shapes_ahead_of_its_settings() {
    let mut d = vec![9u8; 40];
    d.extend_from_slice(&[2, 0, 0, 0, 0, 2, 0, 0, 0]);
    d.extend_from_slice(&[0xC0; 16]);
    d.extend_from_slice(&[0xC1; 16]);
    d.extend_from_slice(&[1; 121]);
    let head = d.len();
    assert_eq!(sources_ahead_of(&d, 0, head), [[0xC0; 16], [0xC1; 16]]);
    assert!(sources_ahead_of(&d, 60, head).is_empty(), "not back past the toolpath before");
    // A count too large to fit before the settings isn't a list.
    let mut bad = vec![2, 0, 0, 0, 0, 200, 0, 0, 0];
    bad.extend_from_slice(&[0; 60]);
    let head = bad.len();
    assert!(sources_ahead_of(&bad, 0, head).is_empty());
}

#[test]
fn the_ways_of_ordering_shapes_are_read_from_their_list() {
    assert_eq!(sequence_list("V1|3|0|2|6|"), [0, 2, 6]);
    assert_eq!(sequence_list("V1|4|10|0|2|6|"), [10, 0, 2, 6]);
    assert_eq!(sequence_list("V1|1|10|"), [10]);
    assert_eq!(sequence_list("V1|2|11|8|"), [8], "a code it doesn't know is left out");
    assert!(sequence_list("V2|1|10|").is_empty(), "another version isn't guessed at");
    assert!(sequence_list("").is_empty());
}

#[test]
fn each_kind_of_ramp_and_special_toolpath_is_told_apart() {
    let list = |items: Vec<(&str, Setting)>| -> Vec<(String, Setting)> { items.into_iter().map(|(n, v)| (n.to_string(), v)).collect() };
    let o = read_options(
        &list(vec![
            ("_mcrdDoRamping", Setting::Flag(true)),
            ("_mcrdRampingType", Setting::Whole(2)),
            ("_mcrdRampingConstraint", Setting::Whole(1)),
            ("_mcrdRampingAngleMaxDistance", Setting::Number(100.0)),
            ("_mcsdSequenceOptions", Setting::Text("V1|3|0|2|6|".into())),
        ]),
        "Profile On",
    );
    assert_eq!((o.ramp_kind, o.ramp_by_angle, o.ramp_angle_limit), (Some(2), true, Some(100.0)));
    assert_eq!(o.sequence, [0, 2, 6]);
    assert!(!o.special);
    assert!(read_options(&list(vec![("_ppdProfileMode", Setting::Whole(1))]), "Profile On").special, "an inlay");
    // Both spellings of keeping start points, the newer one counting where there are both.
    assert!(read_options(&list(vec![("_ppdKeepStatrPoints", Setting::Flag(true))]), "Profile On").keep_starts);
    assert!(read_options(&list(vec![("_ppdKeepStartPoints", Setting::Flag(true))]), "Profile On").keep_starts);
    assert!(
        !read_options(
            &list(vec![("_ppdKeepStatrPoints", Setting::Flag(true)), ("_ppdKeepStartPoints", Setting::Flag(false))]),
            "Profile On"
        )
        .keep_starts
    );
    // A chosen point only counts when it's asked for.
    let chosen = vec![("_ppdUseNearestPoint", Setting::Flag(true)), ("_ppdNearestPointPosition", Setting::Whole(3))];
    assert_eq!(read_options(&list(chosen), "Profile On").nearest_start, Some(3));
    let not_chosen = vec![("_ppdUseNearestPoint", Setting::Flag(false)), ("_ppdNearestPointPosition", Setting::Whole(3))];
    assert_eq!(read_options(&list(not_chosen), "Profile On").nearest_start, None);
    assert!(read_options(&list(vec![("_pkpdPocketMode", Setting::Whole(1))]), "Pocket").special);
    // Both names for the outline pass, the longer one counting where there are both.
    assert_eq!(read_options(&list(vec![("_pkpdProfileType", Setting::Whole(1))]), "Pocket").profile_pass, Some(1));
    let thick = vec![("_mctddUseLastPassThickness", Setting::Flag(true)), ("_mctddLastPassThickness", Setting::Number(0.2))];
    assert_eq!(read_options(&list(thick), "Profile On").last_thickness, Some(0.2));
    let unused = vec![("_mctddUseLastPassThickness", Setting::Flag(false)), ("_mctddLastPassThickness", Setting::Number(0.2))];
    assert_eq!(read_options(&list(unused), "Profile On").last_thickness, None);
    assert_eq!(
        read_options(&list(vec![("_pkpdProfileType", Setting::Whole(0)), ("_pkpdProfilePassType", Setting::Whole(2))]), "Pocket")
            .profile_pass,
        Some(2)
    );
    assert!(read_options(&list(vec![("_ppdDoFluting", Setting::Flag(true))]), "Profile Outside").special);
    // Settings of a neighbour are not this toolpath's.
    let v = list(vec![("_vcpdDoFlatBottom", Setting::Flag(true)), ("_vcpdFlatDepth", Setting::Number(2.0))]);
    assert_eq!(read_options(&v, "VCarveToolpath").flat_depth, Some(2.0));
    assert_eq!(read_options(&v, "Profile On").flat_depth, None);
}

#[test]
fn options_are_read_by_their_exact_names() {
    let list = |items: Vec<(&str, Setting)>| -> Vec<(String, Setting)> { items.into_iter().map(|(n, v)| (n.to_string(), v)).collect() };
    let o = read_options(
        &list(vec![
            ("_ppdCutDirection", Setting::Whole(1)),
            ("_ppdUseTabs", Setting::Flag(true)),
            ("_ppdZigZagOpen", Setting::Flag(true)),
            ("_ppdTabLength", Setting::Number(12.0)),
            ("_mcrdDoRamping", Setting::Flag(false)),
            ("_mcldDoRamping", Setting::Flag(true)),
            ("_mcldLeadType", Setting::Whole(1)),
            ("_mcldLeadLength", Setting::Number(25.0)),
            ("_pkpdCutDirection", Setting::Whole(0)),
        ]),
        "Profile Outside",
    );
    assert_eq!(o.climb, Some(false), "1 is the conventional way round");
    assert!(o.tabs && o.lead && o.lead_circular && !o.ramp, "{o:?}");
    assert_eq!((o.tab_length, o.lead_length, o.overcut), (Some(12.0), Some(25.0), None));
    assert!(o.zigzag_open);
    // A pocket reads its own names, even with a neighbouring profile's in reach.
    let climb = read_options(
        &list(vec![
            ("_ppdCutDirection", Setting::Whole(1)),
            ("_pkpdCutDirection", Setting::Whole(0)),
            ("_mcrdDoRamping", Setting::Flag(false)),
            ("_pkpdDoRamping", Setting::Flag(true)),
            ("_pkpdRampDistance", Setting::Number(3.0)),
        ]),
        "Pocket",
    );
    assert_eq!((climb.climb, climb.ramp, climb.ramp_distance), (Some(true), true, Some(3.0)));
}

#[test]
fn a_list_of_passes_is_only_taken_when_it_fits_the_depths() {
    assert_eq!(pass_list("3.45;6.9;10.35;13.8;", 13.8), Some(vec![3.45, 6.9, 10.35, 13.8]));
    assert_eq!(pass_list("3.45;6.9;", 13.8), None, "ends somewhere else");
    assert_eq!(pass_list("6.9;3.45;13.8;", 13.8), None, "out of order");
    assert_eq!(pass_list("Profile;Inside;", 13.8), None);
    assert_eq!(pass_list("13.8", 13.8), None);
}

#[test]
fn a_v_bit_record_is_read_with_its_kind_and_tip() {
    let hex = "02000000030000003333cb3ff3f92f40060000000166666666666609400000000000000040a01a2fdd2406c13f0000000000002e40000000000000144000000000803e0000010000001900000056 2d4269742028363020646567203 32e313735206d6d292000";
    let hex: String = hex.chars().filter(|c| !c.is_whitespace()).collect();
    let bytes: Vec<u8> = (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap()).collect();
    let mut d = vec![0u8; 8];
    d.extend_from_slice(&bytes);
    d.extend_from_slice(&[0u8; 96]);
    let t = read_tool(&d).expect("the V-bit is read");
    assert_eq!(t.kind, 3);
    assert!((t.dia - 3.175).abs() < burin_geometry::geom::SAME);
    assert_eq!(t.name.trim(), "V-Bit (60 deg 3.175 mm)");
    let angle = (2.0 * (t.tip.0 as f64).atan2(t.tip.1 as f64)).to_degrees();
    assert!((angle - 60.0).abs() < 0.01, "{angle}");
}

#[test]
fn an_inch_tool_record_is_read_in_millimetres() {
    // The V-bit record above with its units byte (just before the diameter) at 0: inches.
    let hex = "02000000030000003333cb3ff3f92f40060000000066666666666609400000000000000040a01a2fdd2406c13f0000000000002e40000000000000144000000000803e0000010000001900000056 2d4269742028363020646567203 32e313735206d6d292000";
    let hex: String = hex.chars().filter(|c| !c.is_whitespace()).collect();
    let bytes: Vec<u8> = (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap()).collect();
    let mut d = vec![0u8; 8];
    d.extend_from_slice(&bytes);
    d.extend_from_slice(&[0u8; 96]);
    let t = read_tool(&d).expect("the V-bit is read");
    assert!((t.dia - 3.175 * 25.4).abs() < burin_geometry::geom::SAME, "{}", t.dia);
    assert!((t.feed - 15.0 * 25.4).abs() < burin_geometry::geom::SAME, "{}", t.feed);
    assert!((t.pass_depth - 2.0 * 25.4).abs() < burin_geometry::geom::SAME);
    // The angle doesn't change with the units.
    let angle = (2.0 * (t.tip.0 as f64).atan2(t.tip.1 as f64)).to_degrees();
    assert!((angle - 60.0).abs() < 0.01, "{angle}");
}

#[test]
fn a_drill_record_is_read_with_its_kind() {
    // The same V-bit record with the kind set to 6 (a through drill) and no tip.
    let hex = "02000000060000003333cb3f00000000060000000166666666666609400000000000000040a01a2fdd2406c13f0000000000002e40000000000000144000000000803e0000010000001900000056 2d4269742028363020646567203 32e313735206d6d292000";
    let hex: String = hex.chars().filter(|c| !c.is_whitespace()).collect();
    let bytes: Vec<u8> = (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap()).collect();
    let mut d = vec![0u8; 8];
    d.extend_from_slice(&bytes);
    d.extend_from_slice(&[0u8; 96]);
    assert_eq!(read_tool(&d).expect("the drill is read").kind, 6);
    // Kind 11 is past the list of tool kinds.
    d[8 + 4] = 11;
    assert!(read_tool(&d).is_none());
}

#[test]
fn a_saved_toolpath_comes_with_its_moves_tool_and_settings() {
    let list = read_toolpaths(&toolpath_stream(&[0x42; 16]));
    assert_eq!(list.len(), 1);
    let t = &list[0];
    assert_eq!(t.name, "Contour \u{e9}");
    assert_eq!(t.kind, "Profile Outside");
    assert_eq!((t.start_depth, t.cut_depth, t.allowance), (0.0, 6.0, 0.25));
    assert_eq!(t.dwell, 1.5);
    assert_eq!(t.sources, vec![[0x42; 16]]);
    let tool = t.tool.as_ref().expect("a tool");
    assert_eq!(tool.name, "Fraise 3");
    assert_eq!(
        (tool.dia, tool.pass_depth, tool.stepover, tool.feed, tool.plunge, tool.number, tool.rpm),
        (3.0, 2.5, 1.2, 800.0, 200.0, 3, 18000)
    );
    assert_eq!((t.safe_z, t.plunge_gap, t.home), (15.0, 2.0, [0.0, 0.0, 20.0]));
    let m = |x: f64, y: f64, z: f64, fast: bool| ([x, y, z], fast);
    assert_eq!(
        t.moves,
        vec![
            m(0.0, 0.0, 20.0, true),
            m(10.0, -10.0, 15.0, true),
            m(10.0, -10.0, -6.0, false),
            m(110.0, -10.0, -6.0, false),
            m(117.0, -13.0, -6.0, false),
            m(120.0, -20.0, -6.0, false),
            m(120.0, -20.0, 15.0, true),
            m(0.0, 0.0, 20.0, true),
        ]
    );
    // The curve stays one true arc in the other list.
    let arcs: Vec<_> = t.steps.iter().filter(|s| matches!(s, Step::Arc { .. })).collect();
    assert_eq!(arcs.len(), 1);
    assert!(matches!(arcs[0], Step::Arc { end, .. } if *end == [120.0, -20.0, -6.0]));
    assert_eq!(t.steps.len(), t.moves.len() - 1, "two small sides became one arc");
}

#[test]
fn a_pocket_is_one_toolpath_made_of_several_groups() {
    // Its settings first, then two groups with nothing after them but the next toolpath.
    let group = |x: f32| -> Vec<u8> {
        let mut out = Vec::new();
        for v in [15.0f64, 2.0] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for v in [0.0f32, 0.0, 20.0] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        let rec = |kind: u32, a: [f32; 3], b: [f32; 3]| -> Vec<u8> {
            let mut r = 0x20u32.to_le_bytes().to_vec();
            r.extend_from_slice(&kind.to_le_bytes());
            for v in a.iter().chain(&b) {
                r.extend_from_slice(&v.to_le_bytes());
            }
            r
        };
        let mut body = rec(2, [0.0, 0.0, 20.0], [x, 0.0, 15.0]);
        body.extend(rec(7, [x, 0.0, 15.0], [x, 0.0, -3.0]));
        body.extend(rec(3, [x, 0.0, -3.0], [x + 5.0, 0.0, -3.0]));
        body.extend(rec(8, [x + 5.0, 0.0, -3.0], [x + 5.0, 0.0, 15.0]));
        body.extend(rec(10, [0.0, 0.0, 20.0], [0.0, 0.0, 20.0]));
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(&9u32.to_le_bytes());
        for v in [0.0f32, 0.0, 20.0, 0.0, 0.0, 20.0] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend(body);
        out.extend_from_slice(&[0u8; 2000]);
        out
    };
    let text = |s: &str| -> Vec<u8> {
        let mut r = vec![0xFF, 0xFE, 0xFF, s.encode_utf16().count() as u8];
        for u in s.encode_utf16() {
            r.extend_from_slice(&u.to_le_bytes());
        }
        r
    };
    let mut d = Vec::new();
    for (name, tail) in [("ToolpathType", "Pocket"), ("_pkpdToolpathName", "Poche 1")] {
        d.extend(text(name));
        d.extend_from_slice(&3u32.to_le_bytes());
        d.extend(text(tail));
    }
    d.extend_from_slice(&[0u8; 100]);
    d.extend(group(10.0));
    d.extend(group(30.0));
    let list = read_toolpaths(&d);
    assert_eq!(list.len(), 1, "{:?}", list.iter().map(|t| &t.name).collect::<Vec<_>>());
    let t = &list[0];
    assert_eq!((t.name.as_str(), t.kind.as_str()), ("Poche 1", "Pocket"));
    assert_eq!((t.safe_z, t.plunge_gap), (15.0, 2.0));
    let xs: Vec<f64> = t.moves.iter().map(|m| m.0[0]).collect();
    assert_eq!(xs, [0.0, 10.0, 10.0, 15.0, 15.0, 30.0, 30.0, 35.0, 35.0, 0.0], "no trip home between the two");
}

#[test]
fn damaged_toolpath_records_are_left_out_without_a_crash() {
    let good = toolpath_stream(&[1; 16]);
    for keep in (0..good.len()).step_by(37) {
        let _ = read_toolpaths(&good[..keep]);
    }
    let mut bad = good.clone();
    for b in bad.iter_mut().skip(150).step_by(11) {
        *b = 0xEE;
    }
    let _ = read_toolpaths(&bad);
    assert!(read_toolpaths(b"nothing here at all").is_empty());
}

#[test]
fn toolpath_notes_and_long_texts_are_read() {
    let long = "Climb, then clean the corners. ".repeat(12);
    assert!(long.encode_utf16().count() > 255);
    let mut d = text_bytes("ToolpathNotes");
    d.extend_from_slice(&3u32.to_le_bytes());
    d.extend(text_bytes(&long));
    d.extend(text_bytes("ToolpathName"));
    d.extend_from_slice(&3u32.to_le_bytes());
    d.extend(text_bytes("Pocket 1"));
    let settings = read_settings(&d);
    assert!(settings.contains(&("ToolpathNotes".to_string(), Setting::Text(long.clone()))));
    assert!(settings.contains(&("ToolpathName".to_string(), Setting::Text("Pocket 1".into()))));
    // As in the user's files: notes left empty.
    let mut e = text_bytes("ToolpathNotes");
    e.extend_from_slice(&3u32.to_le_bytes());
    e.extend_from_slice(&[0xFF, 0xFE, 0xFF, 0x00]);
    assert_eq!(read_settings(&e), vec![("ToolpathNotes".to_string(), Setting::Text(String::new()))]);
}

#[test]
fn no_settings_or_a_text_where_a_number_or_tick_belongs_leave_the_options_at_their_default() {
    for kind in ["Pocket", "Drill", "Profile On", "VCarveToolpath"] {
        assert_eq!(read_options(&[], kind), SavedOptions::default(), "{kind}");
        // Every name present, but holding a text where a number or a tick belongs.
        let wrong: Vec<(String, Setting)> =
            ["_ppdUseTabs", "_ppdTabLength", "tabsNumTabs", "_mcrdRampingType", "lpaAllowance", "_pkpdRasterAngle"]
                .iter()
                .map(|n| (n.to_string(), Setting::Text("x".into())))
                .collect();
        assert_eq!(read_options(&wrong, kind), SavedOptions::default(), "{kind}");
    }
}

#[test]
fn a_pocket_a_drill_and_a_profile_read_their_own_names() {
    let list = |items: Vec<(&str, Setting)>| -> Vec<(String, Setting)> { items.into_iter().map(|(n, v)| (n.to_string(), v)).collect() };
    let all = list(vec![
        ("_pkpdCutDirection", Setting::Whole(0)),
        ("_ppdCutDirection", Setting::Whole(1)),
        ("_pkpdDoRamping", Setting::Flag(true)),
        ("_pkpdRampDistance", Setting::Number(3.0)),
        ("_mcrdRampingDistance", Setting::Number(4.0)),
        ("_pkpdUseSelectionOrder", Setting::Flag(true)),
        ("_vcpdDoFlatBottom", Setting::Flag(true)),
        ("_vcpdFlatDepth", Setting::Number(0.7)),
    ]);
    let pocket = read_options(&all, "Pocket");
    assert_eq!((pocket.climb, pocket.ramp, pocket.ramp_distance, pocket.selection_order), (Some(true), true, Some(3.0), true));
    assert_eq!(pocket.flat_depth, None);
    let profile = read_options(&all, "Profile On");
    assert_eq!((profile.climb, profile.ramp, profile.ramp_distance, profile.selection_order), (Some(false), false, Some(4.0), false));
    assert_eq!(read_options(&all, "VCarveToolpath").flat_depth, Some(0.7));
    assert!(read_options(&list(vec![("_dpdUseSelectionOrder", Setting::Flag(true))]), "Drill").selection_order);
}

#[test]
fn line_breaks_in_saved_names_become_spaces() {
    let utf16 = |s: &str| -> Vec<u8> {
        let mut r = vec![0xFF, 0xFE, 0xFF, s.encode_utf16().count() as u8];
        r.extend(s.encode_utf16().flat_map(u16::to_le_bytes));
        r
    };
    let mut d = toolpath_stream(&[0x42; 16]);
    // The tool's name, as long as the sample's so the record stays whole.
    let at = d.windows(8).position(|w| w == b"Fraise 3").unwrap();
    d[at..at + 8].copy_from_slice(b"F\nG0 Z-9");
    // The toolpath's name, with breaks of several kinds.
    let (old, new) = (utf16("Contour \u{e9}"), utf16("Contour\r\nG0 Z-40\u{2028}x"));
    let at = d.windows(old.len()).position(|w| w == old.as_slice()).unwrap();
    d.splice(at..at + old.len(), new);
    let list = read_toolpaths(&d);
    let t = &list[0];
    assert_eq!(t.name, "Contour  G0 Z-40 x");
    assert_eq!(t.tool.as_ref().unwrap().name, "F G0 Z-9");
}
