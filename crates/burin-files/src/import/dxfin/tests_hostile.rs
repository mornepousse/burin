//! Small DXF files made to fill the memory: they read quickly, within the allowance, and say what
//! they left out.

use super::*;
use crate::import::{Budget, LeftOut};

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
    let d = read(file.as_bytes(), true).unwrap();
    assert!(points(&d) <= 20_000_000, "{}", points(&d));
    assert!(!d.shapes.is_empty() && d.left_out.of(LeftOut::TooBig) > 0, "{:?}", d.left_out);
    // One kind says what was left out at the allowance.
    assert_eq!(d.left_out.of(LeftOut::TooMany), 0);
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

/// An empty block placed 100 × 100 times by blocks placed as often: its copies are not gone
/// through one by one, so little work is enough.
#[test]
fn copies_of_an_empty_block_are_not_gone_through() {
    let blocks = "0\nBLOCK\n2\nE\n10\n0\n20\n0\n0\nENDBLK\n\
                  0\nBLOCK\n2\nB\n10\n0\n20\n0\n0\nINSERT\n8\n0\n2\nE\n70\n100\n71\n100\n0\nENDBLK\n\
                  0\nBLOCK\n2\nC\n10\n0\n20\n0\n0\nINSERT\n8\n0\n2\nB\n70\n100\n71\n100\n0\nENDBLK\n";
    let little = Budget::with(1_000, 1_000).working(100_000_000);
    let d = read_within(dxf(blocks, "0\nINSERT\n8\n0\n2\nC\n70\n100\n71\n100\n").as_bytes(), true, little).unwrap();
    assert!(d.shapes.is_empty());
    assert_eq!(d.left_out.of(LeftOut::TooBig), 0, "{:?}", d.left_out);
}

/// A spline of a degree no drawing has: left out, not followed.
#[test]
fn a_spline_of_a_huge_degree_is_left_out() {
    let degree = 5000;
    let control = "10\n0\n20\n0\n".repeat(degree + 1);
    let knots = "40\n0\n".repeat(2 * degree + 2);
    let d = read(dxf("", &format!("0\nSPLINE\n8\n0\n71\n{degree}\n{knots}{control}")).as_bytes(), true).unwrap();
    assert!(d.shapes.is_empty());
    assert_eq!(d.left_out.of(LeftOut::Other), 1);
}

/// A spline of a degree no drawing has, but with the points it passes through: it is drawn
/// through them, its control points left aside.
#[test]
fn a_spline_of_a_huge_degree_with_points_to_pass_through_is_drawn_through_them() {
    let degree = 5000;
    let control = "10\n0\n20\n0\n".repeat(degree + 1);
    let knots = "40\n0\n".repeat(2 * degree + 2);
    let fit = "11\n0\n21\n0\n11\n10\n21\n5\n11\n20\n21\n0\n";
    for wanted in [format!("{knots}{control}{fit}"), fit.to_string()] {
        let d = read(dxf("", &format!("0\nSPLINE\n8\n0\n71\n{degree}\n{wanted}")).as_bytes(), true).unwrap();
        assert_eq!(d.shapes.len(), 1, "{:?}", d.left_out);
        let pts = &d.shapes[0].path.pts;
        assert!(pts.len() >= 3 && pts.iter().all(|p| p[0] >= -1.0 && p[0] <= 21.0), "{pts:?}");
    }
}

/// An entity of many pairs that draws nothing, copied a million times.
#[test]
fn copies_of_an_entity_of_many_pairs_stop_at_the_allowance() {
    let pairs = "999\nx\n".repeat(50_000);
    let blocks = format!(
        "0\nBLOCK\n2\nU\n10\n0\n20\n0\n0\nWHATEVER\n8\n0\n{pairs}0\nENDBLK\n\
         0\nBLOCK\n2\nB\n10\n0\n20\n0\n0\nINSERT\n8\n0\n2\nU\n70\n100\n71\n100\n0\nENDBLK\n"
    );
    let d = read(dxf(&blocks, "0\nINSERT\n8\n0\n2\nB\n70\n100\n").as_bytes(), true).unwrap();
    assert!(d.left_out.of(LeftOut::TooBig) > 0 && d.left_out.of(LeftOut::Other) < 1_000_000, "{:?}", d.left_out);
}

/// A line on a layer with a very long name, copied a million times: the name is cut, and the
/// copies stop at the allowance.
#[test]
fn copies_on_a_layer_of_a_very_long_name_stop_at_the_allowance() {
    let layer = "L".repeat(1_000_000);
    let blocks = format!(
        "0\nBLOCK\n2\nA\n10\n0\n20\n0\n0\nLINE\n8\n{layer}\n10\n0\n20\n0\n11\n1\n21\n0\n0\nENDBLK\n\
         0\nBLOCK\n2\nB\n10\n0\n20\n0\n0\nINSERT\n8\n0\n2\nA\n70\n100\n71\n100\n0\nENDBLK\n"
    );
    let d = read(dxf(&blocks, "0\nINSERT\n8\n0\n2\nB\n70\n100\n").as_bytes(), true).unwrap();
    assert!(!d.shapes.is_empty() && d.shapes.iter().all(|s| s.layer.len() <= 255));
    assert!(d.left_out.of(LeftOut::TooBig) > 0, "{:?}", d.left_out);
}

/// A large ordinary drawing: a block of twenty lines and circles placed 100 × 100 times, two
/// hundred thousand shapes. Nothing is left out.
#[test]
fn a_large_ordinary_drawing_is_read_whole() {
    let lines: String = (0..18).map(|k| format!("0\nLINE\n8\nCUT\n10\n{k}\n20\n0\n11\n{k}\n21\n5\n")).collect();
    let circles = "0\nCIRCLE\n8\nDRILL\n10\n2\n20\n2\n40\n1\n".repeat(2);
    let blocks = format!("0\nBLOCK\n2\nPART\n10\n0\n20\n0\n{lines}{circles}0\nENDBLK\n");
    let d = read(dxf(&blocks, "0\nINSERT\n8\n0\n2\nPART\n70\n100\n71\n100\n44\n30\n45\n30\n").as_bytes(), true).unwrap();
    assert_eq!(d.shapes.len(), 200_000);
    assert_eq!(d.left_out.sentence(), None);
}
