//! Tests of the pieces of a maker laid on the sheet.

use super::maker_pieces::MakerPieces;
use crate::{Doc, Prim, Units, Vector};
use burin_geometry::geom::{self, P};
use burin_geometry::makers::{Common, Piece};

/// A rectangle from the origin, in mm.
fn rect(w: f64, h: f64) -> Vec<P> {
    vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]]
}

/// A job in millimetres of this width and height.
fn sheet_mm(width: f64, height: f64) -> Doc {
    let mut doc = Doc::default();
    doc.job.units = Units::Mm;
    doc.job = doc.job.clone().with_size(width, height, 12.0);
    doc
}

fn shape(doc: &Doc, id: u64) -> &Vector {
    doc.vectors.iter().find(|v| v.id() == id).unwrap()
}

/// The lower and upper corners of a shape's drawing.
fn corners(doc: &Doc, id: u64) -> (P, P) {
    geom::bbox(&shape(doc, id).paths).unwrap()
}

#[test]
fn pieces_are_laid_in_rows_inside_the_sheet() {
    let mut doc = sheet_mm(600.0, 400.0);
    let common = Common::new(12.0, 6.0, 0.1);
    let pieces = vec![Piece::new("Side", rect(100.0, 50.0)); 3];
    let laid = MakerPieces::laid_out(&pieces, &common, &doc);
    assert!(laid.fits());
    let made = laid.add_to(&mut doc, "Made", false);
    assert_eq!(made.outlines.len(), 3);
    let boxes: Vec<(P, P)> = made.outlines.iter().map(|id| corners(&doc, *id)).collect();
    for (lo, hi) in &boxes {
        assert!(lo[0] >= 0.0 && lo[1] >= 0.0 && hi[0] <= 600.0 && hi[1] <= 400.0, "{lo:?} {hi:?}");
        assert!((hi[0] - lo[0] - 100.0).abs() < 1e-9 && (hi[1] - lo[1] - 50.0).abs() < 1e-9);
    }
    for (i, a) in boxes.iter().enumerate() {
        for b in &boxes[i + 1..] {
            let apart_x = (b.0[0] - a.1[0]).max(a.0[0] - b.1[0]);
            let apart_y = (b.0[1] - a.1[1]).max(a.0[1] - b.1[1]);
            assert!(apart_x.max(apart_y) >= 12.0 - 1e-9, "pieces closer than two cutters: {a:?} {b:?}");
        }
    }
}

#[test]
fn copies_are_each_laid() {
    let mut doc = sheet_mm(600.0, 400.0);
    let pieces = [Piece::new("Shelf", rect(100.0, 50.0)).copies(3)];
    let made = MakerPieces::laid_out(&pieces, &Common::new(12.0, 6.0, 0.1), &doc).add_to(&mut doc, "Made", false);
    assert_eq!(made.outlines.len(), 3);
    let lows: Vec<P> = made.outlines.iter().map(|id| corners(&doc, *id).0).collect();
    assert!(lows[0] != lows[1] && lows[1] != lows[2], "each copy at a place of its own: {lows:?}");
}

#[test]
fn a_sheet_too_small_is_said() {
    let mut doc = sheet_mm(600.0, 400.0);
    let pieces = [Piece::new("Top", rect(800.0, 50.0))];
    let laid = MakerPieces::laid_out(&pieces, &Common::new(12.0, 6.0, 0.1), &doc);
    assert!(!laid.fits());
    let made = laid.add_to(&mut doc, "Made", false);
    assert_eq!(made.outlines.len(), 1, "laid all the same");
}

#[test]
fn inch_jobs_get_pieces_in_inches() {
    let mut doc = Doc::default();
    doc.job.units = Units::Inches;
    doc.job = doc.job.clone().with_size(24.0, 16.0, 0.5);
    let pieces = [Piece::new("Top", rect(25.4, 50.8)).with_drill([12.7, 25.4], 6.35)];
    let made = MakerPieces::laid_out(&pieces, &Common::new(12.7, 6.35, 0.1), &doc).add_to(&mut doc, "Made", false);
    let (lo, hi) = corners(&doc, made.outlines[0]);
    assert!((hi[0] - lo[0] - 1.0).abs() < 1e-9 && (hi[1] - lo[1] - 2.0).abs() < 1e-9, "{lo:?} {hi:?}");
    assert!((lo[0] - 0.5).abs() < 1e-9, "two cutters of 1/4 inch from the edge: {lo:?}");
    assert_eq!(made.drills.len(), 1);
    assert!((made.drills[0].0 - 0.25).abs() < 1e-9, "the diameter in inches");
}

#[test]
fn each_piece_is_a_named_piece_on_its_layer() {
    let mut doc = sheet_mm(600.0, 400.0);
    let before = doc.active_layer;
    let side = Piece::new("Side", rect(100.0, 50.0))
        .with_cut(vec![[40.0, 20.0], [60.0, 20.0], [60.0, 30.0], [40.0, 30.0]])
        .with_drill([10.0, 10.0], 5.0)
        .with_drill([90.0, 10.0], 5.0)
        .with_drill([50.0, 40.0], 8.0)
        .with_pocket(rect(10.0, 10.0), 3.0)
        .with_pocket(vec![[80.0, 30.0], [90.0, 30.0], [90.0, 40.0], [80.0, 40.0]], 6.0)
        .with_engraving(vec![[5.0, 45.0], [95.0, 45.0]]);
    let made = MakerPieces::laid_out(&[side], &Common::new(12.0, 6.0, 0.1), &doc).add_to(&mut doc, "Made", true);

    let layer = doc.layer_called(&["Made"]);
    assert_eq!(doc.active_layer, before, "the layer worked on is left as it was");
    assert_eq!(made.outlines.len(), 1);
    assert_eq!(shape(&doc, made.outlines[0]).paths.len(), 2, "the cut is in the outline's shape");
    let sizes: Vec<(f64, usize)> = made.drills.iter().map(|(d, ids)| (*d, ids.len())).collect();
    assert_eq!(sizes, [(5.0, 2), (8.0, 1)], "drills by diameter");
    let depths: Vec<(f64, usize)> = made.pockets.iter().map(|(d, ids)| (*d, ids.len())).collect();
    assert_eq!(depths, [(3.0, 1), (6.0, 1)], "pockets by depth");
    assert_eq!(made.engravings.len(), 1);
    assert!(!shape(&doc, made.engravings[0]).paths[0].closed, "an engraving is an open line");
    assert!(shape(&doc, made.pockets[0].1[0]).paths[0].closed, "a pocket is closed");
    assert!(matches!(shape(&doc, made.drills[0].1[0]).prim(), Prim::Circle { r, .. } if (r - 2.5).abs() < 1e-9));

    let rows = doc.pieces().rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name, "Side");
    // Outline, three holes, two pockets, one engraving and the label.
    assert_eq!(rows[0].shapes.len(), 8);
    assert!(rows[0].shapes.iter().all(|id| shape(&doc, *id).layer == layer));
    assert!(rows[0].shapes.iter().any(|id| matches!(shape(&doc, *id).prim(), Prim::Text { text, .. } if text == "Side")));
}

#[test]
fn a_bare_piece_without_label_is_no_named_piece() {
    let mut doc = sheet_mm(600.0, 400.0);
    let pieces = [Piece::new("Side", rect(100.0, 50.0))];
    MakerPieces::laid_out(&pieces, &Common::new(12.0, 6.0, 0.1), &doc).add_to(&mut doc, "Made", false);
    assert!(doc.pieces().rows().is_empty());
}
