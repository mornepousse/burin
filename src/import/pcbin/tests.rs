//! Tests of the board files' reader.

use super::*;
use crate::geom::signed_area;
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
    let (lo, hi) = crate::geom::bbox(&b.objects[0].1).unwrap();
    assert!(((hi[0] - lo[0]) - 0.8).abs() < 0.01 && ((lo[0] + hi[0]) / 2.0 - 10.0).abs() < 1e-6, "{lo:?} {hi:?} {}", c.len());
    // The slot: 5 long between centres, 3 wide.
    let slot = b.objects.iter().find(|o| o.0.contains("slots")).unwrap();
    let (lo, hi) = crate::geom::bbox(&slot.1).unwrap();
    assert!(((hi[0] - lo[0]) - 8.0).abs() < 0.01 && ((hi[1] - lo[1]) - 3.0).abs() < 0.01);
}

#[test]
fn inch_drill_files_are_scaled() {
    let text = "M48\nINCH,LZ\nT1C0.0400\n%\nT1\nX01Y01\nM30\n";
    let b = read("x.drl", text, 1.0);
    let (lo, hi) = crate::geom::bbox(&b.objects[0].1).unwrap();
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
    let (lo, hi) = crate::geom::bbox(&b.objects[0].1).unwrap();
    assert!(((hi[0] - lo[0]) - 2.0).abs() < 0.01 && ((hi[1] - lo[1]) - 1.5).abs() < 0.01, "{lo:?} {hi:?}");
    let expected = 2.0 * 1.5 - (4.0 - PI) * 0.0625;
    assert!((area(&b) - expected).abs() < 0.01, "{}", area(&b));
}

/// The board files in essais/pcb, when they are there.
#[test]
#[ignore = "reads local files: the boards in essais/pcb; BURIN_PCB_SVG=<folder> draws them there"]
fn try_boards() {
    let Some(dir) = crate::model3d::crv3d::tests::local_job("pcb") else { return };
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
        if let (Ok(out), Some((lo, hi))) = (std::env::var("BURIN_PCB_SVG"), crate::geom::bbox(&paths)) {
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
            crate::geom::bbox(&paths),
            started.elapsed(),
            b.notes
        );
    }
}
