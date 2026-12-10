//! Tests of the DXF reader.

use super::*;

fn dxf(blocks: &str, entities: &str) -> String {
    format!("0\nSECTION\n2\nBLOCKS\n{blocks}0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{entities}0\nENDSEC\n0\nEOF\n")
}

/// A block of a 10 × 5 rectangle inserted twice, once moved, once turned a quarter and doubled;
/// its layer-0 lines take each INSERT's layer.
#[test]
fn blocks_are_placed_where_they_are_inserted() {
    let block = "0\nBLOCK\n8\n0\n2\nPLATE\n10\n0\n20\n0\n0\nLWPOLYLINE\n8\n0\n90\n4\n70\n1\n10\n0\n20\n0\n10\n10\n20\n0\n10\n10\n20\n5\n10\n0\n20\n5\n0\nENDBLK\n";
    let inserts = "0\nINSERT\n8\nCUT\n2\nPLATE\n10\n100\n20\n50\n0\nINSERT\n8\nENGRAVE\n2\nPLATE\n10\n0\n20\n0\n41\n2\n42\n2\n50\n90\n";
    let shapes = read(&dxf(block, inserts), crate::geom::ARC_SAG_MM);
    assert_eq!(shapes.len(), 2);
    assert_eq!(shapes[0].layer, "CUT");
    let (lo, hi) = crate::geom::bbox(std::slice::from_ref(&shapes[0].path)).unwrap();
    assert!((lo[0] - 100.0).abs() < 1e-9 && (hi[0] - 110.0).abs() < 1e-9 && (hi[1] - 55.0).abs() < 1e-9);
    assert_eq!(shapes[1].layer, "ENGRAVE");
    let (lo, hi) = crate::geom::bbox(std::slice::from_ref(&shapes[1].path)).unwrap();
    // Turned a quarter: 20 wide becomes 20 high, going left.
    assert!((lo[0] + 10.0).abs() < 1e-9 && (hi[1] - 20.0).abs() < 1e-9 && hi[0].abs() < 1e-9, "{lo:?} {hi:?}");
}

/// An ellipse 20 across and 10 up, whole; half of one; and a circle drawn seen from below.
#[test]
fn ellipses_and_mirrored_arcs() {
    let e = "0\nELLIPSE\n8\nA\n10\n50\n20\n50\n11\n10\n21\n0\n40\n0.5\n41\n0\n42\n6.283185307179586\n0\nELLIPSE\n8\nA\n10\n0\n20\n0\n11\n10\n21\n0\n40\n0.5\n41\n0\n42\n3.141592653589793\n0\nCIRCLE\n8\nB\n10\n30\n20\n0\n40\n5\n230\n-1\n";
    let shapes = read(&dxf("", e), crate::geom::ARC_SAG_MM);
    assert_eq!(shapes.len(), 3);
    let (lo, hi) = crate::geom::bbox(std::slice::from_ref(&shapes[0].path)).unwrap();
    assert!(shapes[0].path.closed && (hi[0] - lo[0] - 20.0).abs() < 1e-6 && (hi[1] - lo[1] - 10.0).abs() < 1e-3, "{lo:?} {hi:?}");
    let half = &shapes[1].path;
    assert!(!half.closed && half.pts.iter().all(|p| p[1] >= -1e-9), "the upper half");
    let (lo, _) = crate::geom::bbox(std::slice::from_ref(&shapes[2].path)).unwrap();
    assert!((lo[0] + 35.0).abs() < 1e-6, "mirrored to x = -30: {lo:?}");
    assert_eq!(shapes[2].layer, "B");
}
