//! Tests of shapes outside the material: left out of the cut, and said.

use super::*;
use burin_geometry::geom::{circle, rect};

/// Material 10 by 10, thick enough for a carving never to reach its bottom.
const TEN_THICK: JobSize = JobSize::new(10.0, 10.0, 50.0);

/// Every cutting move lies within `r` of the point `c`.
fn all_near(moves: &[Move], c: P, r: f64) -> bool {
    cuts(moves).iter().all(|p| (p[0] - c[0]).hypot(p[1] - c[1]) <= r)
}

/// A circle inside the 10 by 10 material, one past its right edge: only the inside one is cut, and
/// the note says one was left out.
#[test]
fn a_shape_outside_the_material_is_left_out() {
    for kind in [OpKind::Profile, OpKind::Pocket, OpKind::Drill, OpKind::Engrave, OpKind::VCarve] {
        let mut o = op(kind, vec![Path::closed(circle([3.0, 5.0], 1.0)), Path::closed(circle([10.5, 5.0], 1.0))]);
        if kind == OpKind::VCarve {
            o.tool = tool("V-Bit (90° 1.25 inch)");
        }
        let moves = generate(&o, M, &TEN_THICK, None).unwrap();
        assert!(!cuts(&moves).is_empty(), "{kind:?}");
        assert!(all_near(&moves, [3.0, 5.0], 1.5), "{kind:?} cuts only the shape inside");
        assert_eq!(shapes_outside(&o, &TEN_THICK), vec![1], "{kind:?}");
        assert_eq!(left_out_note(&o, &TEN_THICK).as_deref(), Some("1 shape outside the material is left out."));
        assert_eq!(o.paths.len(), 2, "the toolpath keeps both shapes");
    }
}

/// With every shape outside, no toolpath is made, and it says why.
#[test]
fn with_every_shape_outside_no_toolpath_is_made() {
    let o = op(OpKind::Profile, vec![Path::closed(circle([-3.0, 5.0], 1.0)), Path::closed(circle([5.0, 12.0], 1.0))]);
    let why = generate(&o, M, &J, None).unwrap_err();
    assert!(why.contains("outside the material"), "{why}");
    assert_eq!(left_out_note(&o, &J).as_deref(), Some(why.as_str()));
    // A texture with no shapes in the material doesn't spread over all of it instead.
    let mut t = op(OpKind::Texture, vec![Path::closed(rect([15.0, 5.0], 4.0, 4.0, 0.0))]);
    t.tool = tool("Ball Nose (0.25 inch)");
    assert!(generate(&t, M, &J, None).unwrap_err().contains("outside the material"));
}

/// A shape drawn right on the edge of the material is in it, and a profile around it still cuts,
/// its cutter going past the edge by its radius.
#[test]
fn a_shape_on_the_edge_stays() {
    let square = Path::closed(rect([2.0, 2.0], 4.0, 4.0, 0.0));
    let o = op(OpKind::Profile, vec![square]);
    assert!(shapes_outside(&o, &J).is_empty());
    assert_eq!(left_out_note(&o, &J), None);
    let moves = generate(&o, M, &J, None).unwrap();
    assert!(cuts(&moves).iter().any(|p| p[0] < 0.0), "the cutter goes past the edge, outside the shape");
}

/// The shapes stay on the toolpath: once the material is big enough, the one left out is cut again.
#[test]
fn a_bigger_material_takes_the_shape_back() {
    let o = op(OpKind::Profile, vec![Path::closed(circle([3.0, 5.0], 1.0)), Path::closed(circle([12.0, 5.0], 1.0))]);
    let small = generate(&o, M, &J, None).unwrap();
    assert!(all_near(&small, [3.0, 5.0], 1.5));
    let wide = JobSize::new(20.0, 10.0, 0.5);
    let big = generate(&o, M, &wide, None).unwrap();
    assert!(cuts(&big).iter().any(|p| (p[0] - 12.0).hypot(p[1] - 5.0) <= 1.5), "the shape is cut again");
    assert_eq!(left_out_note(&o, &wide), None);
}

/// A hole of a shape left out goes with it, rather than being cut alone.
#[test]
fn the_holes_of_a_shape_left_out_go_with_it() {
    let ring = vec![Path::closed(circle([9.5, 5.0], 2.0)), Path::closed(circle([8.5, 5.0], 0.5)), Path::closed(circle([3.0, 5.0], 1.0))];
    let o = op(OpKind::Pocket, ring);
    assert_eq!(shapes_outside(&o, &J), vec![0]);
    let moves = generate(&o, M, &J, None).unwrap();
    assert!(all_near(&moves, [3.0, 5.0], 1.5), "the hole is not pocketed on its own");
}
