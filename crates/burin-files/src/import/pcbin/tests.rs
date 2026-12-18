//! Tests of the board files' reader.

use super::*;
use burin_geometry::geom::signed_area;
use std::f64::consts::PI;

fn area(b: &Board) -> f64 {
    b.objects.iter().flat_map(|o| o.1.iter()).map(|p| signed_area(&p.pts)).sum()
}

#[test]
fn numbers_read_with_their_zeros_left_out() {
    assert!((coordinate("-007112", 3, 3, true).unwrap() + 7.112).abs() < 1e-9);
    assert!((coordinate("15", 3, 3, true).unwrap() - 0.015).abs() < 1e-9);
    assert!((coordinate("015", 3, 3, false).unwrap() - 15.0).abs() < 1e-9);
    assert!((coordinate("15", 3, 3, false).unwrap() - 150.0).abs() < 1e-9);
    assert!((coordinate("1.5", 3, 3, false).unwrap() - 1.5).abs() < 1e-9);
}

#[test]
fn drill_holes_come_as_circles_on_a_layer_per_size() {
    let text =
        "M48\nMETRIC,TZ\nT1C0.800\nT2C3.0\n%\nG90\nG05\nT1\nX010000Y010000\nX020000Y010000\nT2\nX5.0Y5.0\nX1.0Y1.0G85X6.0Y1.0\nM30\n";
    let b = read("plate.drl", text, 1.0);
    assert_eq!(b.objects.len(), 4);
    let layers: Vec<&str> = b.objects.iter().map(|o| o.0.as_str()).collect();
    assert_eq!(layers.iter().filter(|l| l.contains("Ø0.80 mm")).count(), 2);
    let c = &b.objects[0].1[0].pts;
    let (lo, hi) = burin_geometry::geom::bbox(&b.objects[0].1).unwrap();
    assert!(((hi[0] - lo[0]) - 0.8).abs() < 0.01 && ((lo[0] + hi[0]) / 2.0 - 10.0).abs() < 1e-6, "{lo:?} {hi:?} {}", c.len());
    // The slot: 5 long between centres, 3 wide.
    let slot = b.objects.iter().find(|o| o.0.contains("slots")).unwrap();
    let (lo, hi) = burin_geometry::geom::bbox(&slot.1).unwrap();
    assert!(((hi[0] - lo[0]) - 8.0).abs() < 0.01 && ((hi[1] - lo[1]) - 3.0).abs() < 0.01);
}

#[test]
fn inch_drill_files_are_scaled() {
    let text = "M48\nINCH,LZ\nT1C0.0400\n%\nT1\nX01Y01\nM30\n";
    let b = read("x.drl", text, 1.0);
    let (lo, hi) = burin_geometry::geom::bbox(&b.objects[0].1).unwrap();
    assert!(((lo[0] + hi[0]) / 2.0 - 25.4).abs() < 1e-6 && ((hi[0] - lo[0]) - 1.016).abs() < 0.01);
}

#[test]
fn gerber_tracks_and_pads_merge_into_copper() {
    let text = "%FSLAX46Y46*%\n%MOMM*%\n%ADD10C,1.000000*%\n%ADD11R,2.000000X2.000000*%\nD10*\nX0Y0D02*\nX10000000Y0D01*\nD11*\nX10000000Y0D03*\nX30000000Y0D03*\nM02*\n";
    let b = read("board-F_Cu.gbr", text, 1.0);
    // The track and the first pad make one piece, the other pad another.
    assert_eq!(b.objects.len(), 2, "{:?}", b.objects.iter().map(|o| o.1.len()).collect::<Vec<_>>());
    let expected = 10.0 * 1.0 + PI * 0.25 / 2.0 + 4.0 - 1.0 * 1.0 + 4.0;
    assert!((area(&b) - expected).abs() < 0.05, "{}", area(&b));
}

#[test]
fn gerber_regions_and_clear_polarity() {
    let text = "%FSLAX24Y24*%\n%MOIN*%\nG36*\nX0Y0D02*\nX10000Y0D01*\nX10000Y10000D01*\nX0Y10000D01*\nX0Y0D01*\nG37*\n%LPC*%\n%ADD10C,0.5*%\nD10*\nX5000Y5000D03*\nM02*\n";
    let b = read("pour.gbr", text, 1.0 / 25.4);
    let expected = 1.0 - PI * 0.0625;
    assert!((area(&b) - expected).abs() < 0.002, "{}", area(&b));
    assert_eq!(b.objects.len(), 1);
    assert_eq!(b.objects[0].1.len(), 2);
}

#[test]
fn an_outline_file_comes_as_its_lines() {
    let text = "%FSLAX46Y46*%\n%MOMM*%\n%TF.FileFunction,Profile,NP*%\n%ADD10C,0.05*%\nD10*\nX0Y0D02*\nX20000000Y0D01*\nX20000000Y10000000D02*\nX20000000Y0D01*\nX20000000Y10000000D02*\nG75*\nG03*\nX10000000Y20000000I-10000000J0D01*\nG01*\nX0Y20000000D01*\nX0Y0D01*\nM02*\n";
    let b = read("board.gbr", text, 1.0);
    assert_eq!(b.objects.len(), 1);
    let p = &b.objects[0].1[0];
    assert!(p.closed);
    let expected = 20.0 * 10.0 + 10.0 * 10.0 + PI * 100.0 / 4.0;
    assert!((signed_area(&p.pts).abs() - expected).abs() < 0.1, "{}", signed_area(&p.pts));
}

#[test]
fn an_outline_drawn_twice_in_places_still_closes() {
    let text = "%FSLAX46Y46*%\n%MOMM*%\n%ADD10C,0.2*%\nD10*\nX0Y0D02*\nX10000000Y0D01*\nX10000000Y0D02*\nX10000000Y5000000D01*\nX0Y0D02*\nX10000000Y0D01*\nX10000000Y5000000D02*\nX0Y5000000D01*\nX0Y0D01*\nM02*\n";
    let b = read("plate.gko", text, 1.0);
    assert_eq!(b.objects.len(), 1);
    assert!(b.objects[0].1[0].closed);
    assert!((signed_area(&b.objects[0].1[0].pts).abs() - 50.0).abs() < 1e-6);
}

#[test]
fn aperture_macros_are_drawn() {
    let text = "%FSLAX46Y46*%\n%MOMM*%\n%AMRoundRect*\n0 Rectangle with rounded corners*\n0 $1 Rounding radius*\n4,1,4,$2,$3,$4,$5,$6,$7,$8,$9,$2,$3,0*\n1,1,$1+$1,$2,$3*\n1,1,$1+$1,$4,$5*\n1,1,$1+$1,$6,$7*\n1,1,$1+$1,$8,$9*\n20,1,$1+$1,$2,$3,$4,$5,0*\n20,1,$1+$1,$4,$5,$6,$7,0*\n20,1,$1+$1,$6,$7,$8,$9,0*\n20,1,$1+$1,$8,$9,$2,$3,0*%\n%ADD10RoundRect,0.25X-0.75X-0.5X0.75X-0.5X0.75X0.5X-0.75X0.5X0*%\nD10*\nX0Y0D03*\nM02*\n";
    let b = read("pads.gbr", text, 1.0);
    let (lo, hi) = burin_geometry::geom::bbox(&b.objects[0].1).unwrap();
    assert!(((hi[0] - lo[0]) - 2.0).abs() < 0.01 && ((hi[1] - lo[1]) - 1.5).abs() < 0.01, "{lo:?} {hi:?}");
    let expected = 2.0 * 1.5 - (4.0 - PI) * 0.0625;
    assert!((area(&b) - expected).abs() < 0.01, "{}", area(&b));
}

/// The board files in essais/pcb, when they are there.
#[test]
#[ignore = "reads local files: the boards in essais/pcb; BURIN_PCB_SVG=<folder> draws them there"]
fn try_boards() {
    let Some(dir) = crate::import::crv3d::tests::local_job("pcb") else { return };
    let entries = std::fs::read_dir(&dir).unwrap();
    let mut names: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    names.sort();
    for path in names {
        let name = path.to_string_lossy().to_string();
        let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).to_string();
        let started = std::time::Instant::now();
        let b = read(&name, &text, 1.0);
        let paths: Vec<Path> = b.objects.iter().flat_map(|o| o.1.clone()).collect();
        let mut layers: Vec<&str> = b.objects.iter().map(|o| o.0.as_str()).collect();
        layers.dedup();
        if let (Ok(out), Some((lo, hi))) = (std::env::var("BURIN_PCB_SVG"), burin_geometry::geom::bbox(&paths)) {
            let mut svg = format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='{} {} {} {}' width='1200'><rect x='{}' y='{}' width='100%' height='100%' fill='white'/><g fill='#b33' fill-rule='evenodd' stroke='black' stroke-width='0.05' transform='scale(1,-1)'>", lo[0] - 1.0, -hi[1] - 1.0, hi[0] - lo[0] + 2.0, hi[1] - lo[1] + 2.0, lo[0] - 1.0, -hi[1] - 1.0);
            for o in &b.objects {
                svg += "<path d='";
                for p in &o.1 {
                    for (k, q) in p.pts.iter().enumerate() {
                        svg += &format!("{}{:.4},{:.4} ", if k == 0 { "M" } else { "L" }, q[0], q[1]);
                    }
                    if p.closed {
                        svg += "Z ";
                    }
                }
                svg += if o.1.iter().all(|p| p.closed) { "'/>" } else { "' fill='none'/>" };
            }
            svg += "</g></svg>";
            std::fs::write(format!("{out}/{}.svg", path.file_name().unwrap().to_string_lossy()), svg).unwrap();
        }
        println!(
            "{}: {} objects, {} loops, layers {:?}, box {:?}, {:?}, {:?}",
            path.file_name().unwrap().to_string_lossy(),
            b.objects.len(),
            paths.len(),
            &layers[..layers.len().min(6)],
            burin_geometry::geom::bbox(&paths),
            started.elapsed(),
            b.notes
        );
    }
}

/// The middles of a drill file's holes, in millimetres.
fn middles(body: &str) -> Vec<[f64; 2]> {
    let b = read("plate.drl", &format!("M48\nMETRIC,TZ\nT1C1.0\n%\nT1\n{body}M30\n"), 1.0);
    let middle = |paths: &Vec<Path>| {
        let (lo, hi) = burin_geometry::geom::bbox(paths).unwrap();
        [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0].map(|v| (v * 1000.0).round() / 1000.0)
    };
    b.objects.iter().map(|o| middle(&o.1)).collect()
}

#[test]
fn holes_drilled_again_are_where_they_should_be() {
    assert_eq!(middles("X1.0Y2.0\nR3X2.0\n"), [[1.0, 2.0], [3.0, 2.0], [5.0, 2.0], [7.0, 2.0]]);
    assert_eq!(middles("M25\nX1.0Y1.0\nX2.0\nM01\nM02X10.0\nM02Y5.0\nM08\n").len(), 6);
    assert_eq!(middles("M25\nX1.0Y1.0\nM01\nM02X10.0\nM02Y5.0\nM08\nX0Y0\n"), [[1.0, 1.0], [11.0, 1.0], [11.0, 6.0], [0.0, 0.0]]);
}

#[test]
fn holes_counted_from_the_last_or_from_another_zero() {
    assert_eq!(middles("G91\nX1.0Y2.0\nX1.0\nG90\nX9.0Y9.0\n"), [[1.0, 2.0], [2.0, 2.0], [9.0, 9.0]]);
    assert_eq!(middles("G93X10.0Y20.0\nX1.0Y2.0\n"), [[11.0, 22.0]]);
    // Words drilled in the board aren't a hole.
    assert_eq!(middles("M97,REV A\nX1.0Y2.0\nX3.0Y3.0\n"), [[3.0, 3.0]]);
}

#[test]
fn a_slot_routed_round_an_arc_is_round() {
    let slot = |arc: &str| {
        let text = format!("M48\nMETRIC\nT1C1.0\n%\nT1\nG00X0.0Y0.0\nM15\n{arc}\nM16\nM30\n");
        burin_geometry::geom::bbox(&read("plate.drl", &text, 1.0).objects[0].1).unwrap()
    };
    // Half a turn of radius 5, below or above the line.
    for (arc, low, high) in [("G03X10.0Y0.0A5.0", -5.5, 0.6), ("G02X10.0Y0.0I5.0J0.0", -0.6, 5.5)] {
        let (lo, hi) = slot(arc);
        assert!((lo[1] - low).abs() < 0.11 && (hi[1] - high).abs() < 0.11, "{arc} {lo:?} {hi:?}");
    }
}

/// The area a Gerber file in millimetres fills.
fn copper(body: &str) -> f64 {
    area(&read("top.gbr", &format!("%FSLAX33Y33*%\n%MOMM*%\n{body}\nM02*\n"), 1.0))
}

#[test]
fn boards_repeated_on_a_panel_all_come_in() {
    let pad = "%ADD10R,2.0X1.0*%\nD10*\n%SRX3Y2I10.0J5.0*%\nX0Y0D03*\n%LPC*%\n%LPD*%\n%SR*%\nX0Y90000D03*";
    assert!((copper(pad) - 7.0 * 2.0).abs() < 1e-6, "{}", copper(pad));
    // An aperture that is a drawing of its own, put down twice.
    let block = "%ADD10R,2.0X1.0*%\n%ABD12*%\nD10*\nX0Y0D03*\nX5000Y0D03*\n%AB*%\nD12*\nX0Y0D03*\nX0Y10000D03*";
    assert!((copper(block) - 4.0 * 2.0).abs() < 1e-6, "{}", copper(block));
}

#[test]
fn a_square_pen_leaves_a_square_ended_line() {
    // 10 long, 1 high, and half the pen's 2 at each end.
    let line = "%ADD10R,2.0X1.0*%\nD10*\nX0Y0D02*\nX10000Y0D01*\nX0Y20000D03*";
    assert!((copper(line) - (12.0 + 2.0)).abs() < 1e-6, "{}", copper(line));
}

#[test]
fn pads_turned_holed_and_unknown() {
    let turned = read("top.gbr", "%FSLAX33Y33*%\n%MOMM*%\n%ADD10R,2.0X1.0*%\nD10*\n%LR90*%\n%LS2*%\nX0Y0D03*\nM02*\n", 1.0);
    let (lo, hi) = burin_geometry::geom::bbox(&turned.objects[0].1).unwrap();
    assert!((hi[0] - lo[0] - 2.0).abs() < 1e-6 && (hi[1] - lo[1] - 4.0).abs() < 1e-6);
    let holed = copper("%ADD10C,2.0X1.0*%\nD10*\nX0Y0D03*");
    assert!((holed - PI * 0.75).abs() < 0.02, "{holed}");
    let thermal = copper("%AMT*7,0,0,4,2,1,0*%\n%ADD10T*%\nD10*\nX0Y0D03*");
    assert!(thermal > 4.0 && thermal < PI * 3.0 - 2.5, "{thermal}");
    let unknown = read("top.gbr", "%FSLAX33Y33*%\n%MOMM*%\nD77*\nX0Y0D03*\nM02*\n", 1.0);
    assert!(unknown.objects.is_empty() && unknown.notes.len() == 1);
}

#[test]
fn drill_files_are_known_by_what_is_in_them() {
    assert!(is_drill_text("; made by hand\nM48\nMETRIC\n") && !is_drill_text("G21\nM48\n"));
}

#[test]
fn a_drill_file_in_the_code_of_punched_tapes_is_read() {
    // "M48", "T2C0.1", "%", "T2", "X-100Y200" (inches and ten-thousandths of one).
    let tape = [
        &[0, 0, 0x54, 0x04, 0x08, 0x80, 0x23, 0x02, 0x73, 0x20, 0x6B, 0x01, 0x80, 0x0B, 0x80, 0x23, 0x02, 0x80][..],
        &[0x37, 0x40, 0x01, 0x20, 0x20, 0x38, 0x02, 0x20, 0x20, 0x80],
    ];
    let text = text_of(&tape.concat());
    assert_eq!(text, "M48\nT2C0.1\n%\nT2\nX-100Y200\n");
    let board = read("plate.drl", &text, 1.0);
    let (lo, hi) = burin_geometry::geom::bbox(&board.objects[0].1).unwrap();
    assert!(((lo[0] + hi[0]) / 2.0 + 0.254).abs() < 1e-3 && ((lo[1] + hi[1]) / 2.0 - 0.508).abs() < 1e-3, "{lo:?} {hi:?}");
    // A plain file is left as it is.
    assert_eq!(text_of(b"M48\nMETRIC\n"), "M48\nMETRIC\n");
}

#[test]
fn a_drill_file_with_no_number_format_says_so() {
    let file = |header: &str, at: &str| format!("M48\n{header}\nT1C1.0\n%\nT1\n{at}\nM30\n");
    let doubt = |header: &str, at: &str| read("plate.drl", &file(header, at), 1.0).size_doubt;
    assert!(doubt("METRIC,TZ", "X1000Y2000").is_some_and(|d| d.said.contains("3 digits")));
    assert!(doubt("INCH", "X1000Y2000").is_some_and(|d| d.said.contains("4 digits")));
    for said in ["METRIC,LZ,000.000", ";FILE_FORMAT=3:3\nMETRIC", "; FORMAT={3:3/ absolute / metric / suppress leading zeros}\nMETRIC"] {
        assert_eq!(doubt(said, "X1000Y2000"), None, "{said}");
    }
    assert_eq!(doubt("METRIC", "X1.0Y2.0"), None, "with points there is nothing to guess");
    // Read with another: ten times off, the holes as big, whichever zeros are left out.
    for zeros in ["METRIC,TZ", "METRIC,LZ"] {
        let box_of = |choice| {
            let b = read_drill_again("plate.drl", &file(zeros, "X010000Y020000"), 1.0, choice);
            assert_eq!(b.size_doubt.unwrap().taken(), choice);
            burin_geometry::geom::bbox(&b.objects[0].1).unwrap()
        };
        for (choice, middle) in [(0, 10.0), (1, 100.0), (2, 1.0)] {
            let (lo, hi) = box_of(choice);
            assert!(((lo[0] + hi[0]) / 2.0 - middle).abs() < 0.01 && (hi[0] - lo[0] - 1.0).abs() < 0.02, "{zeros} {lo:?} {hi:?}");
        }
    }
}

/// How many points a board holds, all its objects together.
fn points_of(b: &Board) -> usize {
    b.objects.iter().flat_map(|o| o.1.iter()).map(|p| p.pts.len()).sum()
}

#[test]
fn an_outline_of_endless_round_arcs_stops_at_the_point_limit() {
    // Each whole circle of a metre is drawn in 256 steps from a command of about 20 bytes.
    let arcs = "X0Y0I1000000000J0D01*\n".repeat(6_000);
    let text = format!("%FSLAX46Y46*%\n%MOMM*%\n%ADD10C,0.1*%\nD10*\nG75*\nG03*\nX0Y0D02*\n{arcs}M02*\n");
    let started = std::time::Instant::now();
    let b = read("plate.gko", &text, 1.0);
    assert!(points_of(&b) <= crate::import::budget::POINTS_ONLY_ALLOWANCE, "{}", points_of(&b));
    assert!(!b.notes.is_empty(), "what was left out is said");
    assert!(started.elapsed().as_secs() < 10, "{:?}", started.elapsed());
}

#[test]
fn a_drill_file_with_endless_digits_or_drill_sizes_stays_quick() {
    // A number format of more digits than any number has.
    let text = ";FILE_FORMAT=18446744073709551615:18446744073709551615\nM48\nMETRIC\nT1C0.8\n%\nT1\nX1Y1\nM30\n";
    let _ = read("x.drl", text, 1.0);
    // Every hole drilled with a drill of its own: each size looked again through every hole.
    let tools: String = (1..=60_000).map(|t| format!("T{t}C0.1\n")).collect();
    let holes: String = (1..=60_000).map(|t| format!("T{t}\nX{t}Y1\n")).collect();
    let text = format!("M48\nMETRIC,TZ\n{tools}%\n{holes}M30\n");
    let started = std::time::Instant::now();
    let b = read("x.drl", &text, 1.0);
    assert_eq!(b.objects.len(), 60_000);
    assert!(started.elapsed().as_secs() < 2, "{:?}", started.elapsed());
}

#[test]
fn a_drill_file_of_huge_holes_stops_at_the_point_limit() {
    // A drill a kilometre wide: each hole is a circle of 256 points.
    let holes: String = (0..5_000).map(|k| format!("X{k}Y1\n")).collect();
    let text = format!("M48\nMETRIC,TZ\nT1C1000000.0\n%\nT1\n{holes}M30\n");
    let b = read("x.drl", &text, 1.0);
    assert!(points_of(&b) <= 1_000_000, "{}", points_of(&b));
    assert!(!b.notes.is_empty(), "what was left out is said");
}
