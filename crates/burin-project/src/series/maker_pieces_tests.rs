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
    assert_eq!(made.len(), 3);
    let boxes: Vec<(P, P)> = made.iter().map(|id| corners(&doc, *id)).collect();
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
    assert_eq!(made.len(), 3);
    let lows: Vec<P> = made.iter().map(|id| corners(&doc, *id).0).collect();
    assert!(lows[0] != lows[1] && lows[1] != lows[2], "each copy at a place of its own: {lows:?}");
}

#[test]
fn a_sheet_too_small_is_said() {
    let mut doc = sheet_mm(600.0, 400.0);
    let pieces = [Piece::new("Top", rect(800.0, 50.0))];
    let laid = MakerPieces::laid_out(&pieces, &Common::new(12.0, 6.0, 0.1), &doc);
    assert!(!laid.fits());
    let made = laid.add_to(&mut doc, "Made", false);
    assert_eq!(made.len(), 1, "laid all the same");
}

#[test]
fn inch_jobs_get_pieces_in_inches() {
    let mut doc = Doc::default();
    doc.job.units = Units::Inches;
    doc.job = doc.job.clone().with_size(24.0, 16.0, 0.5);
    let pieces = [Piece::new("Top", rect(25.4, 50.8)).with_drill([12.7, 25.4], 6.35)];
    let made = MakerPieces::laid_out(&pieces, &Common::new(12.7, 6.35, 0.1), &doc).add_to(&mut doc, "Made", false);
    let (lo, hi) = corners(&doc, made[0]);
    assert!((hi[0] - lo[0] - 1.0).abs() < 1e-9 && (hi[1] - lo[1] - 2.0).abs() < 1e-9, "{lo:?} {hi:?}");
    assert!((lo[0] - 0.5).abs() < 1e-9, "two cutters of 1/4 inch from the edge: {lo:?}");
    let hole = doc.vectors.iter().find(|v| matches!(v.prim(), Prim::Circle { .. })).unwrap();
    assert!(matches!(hole.prim(), Prim::Circle { r, .. } if (r - 0.125).abs() < 1e-9), "the diameter in inches");
    assert_eq!(layer_names(&doc, hole.id()), "Made: Holes 0.25 inches");
}

/// The name of the layer a shape is on.
fn layer_names(doc: &Doc, id: u64) -> &str {
    &doc.layers[shape(doc, id).layer].name
}

/// The shapes on the layer called `name`.
fn on_layer<'a>(doc: &'a Doc, name: &str) -> Vec<&'a Vector> {
    doc.vectors.iter().filter(|v| doc.layers[v.layer].name == name).collect()
}

/// A side with a cut, three holes of two sizes, two pockets of two depths and an engraved line.
fn side() -> Piece {
    Piece::new("Side", rect(100.0, 50.0))
        .with_cut(vec![[40.0, 20.0], [60.0, 20.0], [60.0, 30.0], [40.0, 30.0]])
        .with_drill([10.0, 10.0], 5.0)
        .with_drill([90.0, 10.0], 5.0)
        .with_drill([50.0, 40.0], 8.0)
        .with_pocket(rect(10.0, 10.0), 3.0)
        .with_pocket(vec![[80.0, 30.0], [90.0, 30.0], [90.0, 40.0], [80.0, 40.0]], 6.0)
        .with_engraving(vec![[5.0, 45.0], [95.0, 45.0]])
}

#[test]
fn each_piece_is_a_named_piece_and_each_kind_of_shape_is_on_its_layer() {
    let mut doc = sheet_mm(600.0, 400.0);
    let before = doc.active_layer;
    let made = MakerPieces::laid_out(&[side()], &Common::new(12.0, 6.0, 0.1), &doc).add_to(&mut doc, "Made", true);

    assert_eq!(doc.active_layer, before, "the layer worked on is left as it was");
    assert_eq!(made.len(), 1);
    assert_eq!(shape(&doc, made[0]).paths.len(), 2, "the cut is in the outline's shape");
    assert_eq!(layer_names(&doc, made[0]), "Made: Outlines");
    assert_eq!(on_layer(&doc, "Made: Holes 5.0 mm").len(), 2, "holes by diameter");
    assert_eq!(on_layer(&doc, "Made: Holes 8.0 mm").len(), 1);
    assert!(on_layer(&doc, "Made: Holes 5.0 mm").iter().all(|v| matches!(v.prim(), Prim::Circle { r, .. } if (r - 2.5).abs() < 1e-9)));
    assert_eq!(on_layer(&doc, "Made: Pockets 3.0 mm").len(), 1, "pockets by depth, the depth in the name");
    assert_eq!(on_layer(&doc, "Made: Pockets 6.0 mm").len(), 1);
    assert!(on_layer(&doc, "Made: Pockets 3.0 mm")[0].paths[0].closed, "a pocket is closed");
    let engraved = on_layer(&doc, "Made: Engraving");
    assert!(engraved.len() == 1 && !engraved[0].paths[0].closed, "an engraving is an open line");
    let names = on_layer(&doc, "Made: Names");
    assert!(names.len() == 1 && matches!(names[0].prim(), Prim::Text { text, .. } if text == "Side"));

    let rows = doc.pieces().rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name, "Side");
    // Outline, three holes, two pockets, one engraving and the label.
    assert_eq!(rows[0].shapes.len(), 8);
}

#[test]
fn in_an_inch_job_the_pockets_layers_say_their_depth_in_inches() {
    let mut doc = Doc::default();
    doc.job.units = Units::Inches;
    doc.job = doc.job.clone().with_size(24.0, 16.0, 0.5);
    let pieces = [Piece::new("Top", rect(101.6, 50.8)).with_pocket(rect(25.4, 25.4), 6.35)];
    MakerPieces::laid_out(&pieces, &Common::new(12.7, 6.35, 0.1), &doc).add_to(&mut doc, "Made", false);
    assert_eq!(on_layer(&doc, "Made: Pockets 0.25 inches").len(), 1);
}

#[test]
fn two_models_placed_have_layers_of_their_own() {
    let mut doc = sheet_mm(600.0, 400.0);
    let common = Common::new(12.0, 6.0, 0.1);
    MakerPieces::laid_out(&[side()], &common, &doc).add_to(&mut doc, "Tray", false);
    MakerPieces::laid_out(&[side()], &common, &doc).add_to(&mut doc, "Shelf", false);
    assert_eq!(on_layer(&doc, "Tray: Outlines").len(), 1);
    assert_eq!(on_layer(&doc, "Shelf: Outlines").len(), 1);
    assert_eq!(on_layer(&doc, "Shelf: Holes 5.0 mm").len(), 2);
}

#[test]
fn a_bare_piece_without_label_is_no_named_piece() {
    let mut doc = sheet_mm(600.0, 400.0);
    let pieces = [Piece::new("Side", rect(100.0, 50.0))];
    MakerPieces::laid_out(&pieces, &Common::new(12.0, 6.0, 0.1), &doc).add_to(&mut doc, "Made", false);
    assert!(doc.pieces().rows().is_empty());
}
