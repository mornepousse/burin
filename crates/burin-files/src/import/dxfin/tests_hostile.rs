//! Small DXF files made to fill the memory: they read quickly, within the allowance, and say what
//! they left out.

use super::*;
use crate::import::{Budget, LeftOut};
use std::time::{Duration, Instant};

/// The longest a hostile file may take to read.
const QUICK: Duration = Duration::from_secs(30);

fn dxf(blocks: &str, entities: &str) -> String {
    format!("0\nSECTION\n2\nBLOCKS\n{blocks}0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{entities}0\nENDSEC\n0\nEOF\n")
}

fn points(d: &Drawing) -> usize {
    d.shapes.iter().map(|s| s.path.pts.len()).sum()
}

/// A wide circle in a block, placed 100 × 100 times by a block placed 100 times: a million
/// circles of thousands of points each from a file of a few hundred bytes.
#[test]
fn nested_copies_of_a_wide_circle_stop_at_the_allowance() {
    let blocks = "0\nBLOCK\n2\nA\n10\n0\n20\n0\n0\nCIRCLE\n8\n0\n10\n0\n20\n0\n40\n20000\n0\nENDBLK\n\
                  0\nBLOCK\n2\nB\n10\n0\n20\n0\n0\nINSERT\n8\n0\n2\nA\n70\n100\n71\n100\n0\nENDBLK\n";
    let file = dxf(blocks, "0\nINSERT\n8\n0\n2\nB\n70\n100\n");
    assert!(file.len() < 1000);
    let start = Instant::now();
    let d = read(file.as_bytes(), true).unwrap();
    assert!(start.elapsed() < QUICK, "{:?}", start.elapsed());
    assert!(points(&d) <= 20_000_000, "{}", points(&d));
    assert!(!d.shapes.is_empty() && d.left_out.of(LeftOut::TooBig) > 0, "{:?}", d.left_out);
}

/// One polyline whose every side bows round half a wide circle: thousands of points a side.
#[test]
fn one_polyline_of_wide_bows_is_left_out_whole() {
    let corners: String = (0..200).map(|i| format!("10\n{}\n20\n0\n42\n1\n", i * 1_000_000)).collect();
    let file = dxf("", &format!("0\nLWPOLYLINE\n8\nCUT\n90\n200\n70\n0\n{corners}0\nLINE\n8\nCUT\n10\n0\n20\n0\n11\n1\n21\n1\n"));
    let d = read_within(file.as_bytes(), true, Budget::with(100_000, 1_000_000)).unwrap();
    assert!(d.shapes.is_empty(), "nothing is drawn past the allowance");
    assert_eq!(d.left_out.of(LeftOut::TooBig), 2);
}

/// A long paragraph in a block copied ten thousand times.
#[test]
fn copies_of_a_long_text_stop_at_the_allowance() {
    let words = "word ".repeat(2000);
    let blocks = format!(
        "0\nBLOCK\n2\nT\n10\n0\n20\n0\n0\nMTEXT\n8\n0\n10\n0\n20\n0\n40\n5\n1\n{words}\n0\nENDBLK\n\
         0\nBLOCK\n2\nB\n10\n0\n20\n0\n0\nINSERT\n8\n0\n2\nT\n70\n100\n71\n100\n0\nENDBLK\n"
    );
    let d = read_within(dxf(&blocks, "0\nINSERT\n8\n0\n2\nB\n").as_bytes(), true, Budget::with(1_000_000, 1_000_000)).unwrap();
    let bytes: usize = d.texts.iter().map(|t| t.words.len() + t.layer.len()).sum();
    assert!(!d.texts.is_empty() && bytes <= 1_000_000, "{bytes}");
    assert!(d.left_out.of(LeftOut::TooBig) > 0);
}
