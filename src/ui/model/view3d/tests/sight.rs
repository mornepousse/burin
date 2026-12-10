//! Tests of what a line of sight meets.

use super::*;

#[test]
fn the_modeling_plane_tints_only_where_the_model_is_empty() {
    // A raised square in the middle of an empty model.
    let baked = surface(40_000, |x, y| inside(x, y, 4.0, 6.0).then_some(0.2));
    let mut s = scene(&baked);
    let empty = Hit { p: [2.0, 2.0, 0.0], side: None };
    let raised = Hit { p: [5.0, 5.0, 0.2], side: None };
    let (plain_empty, plain_raised) = (s.colour(empty), s.colour(raised));
    s.plane = Some(0.0);
    let (tinted, still) = (s.colour(empty), s.colour(raised));
    let whiter = plain_empty[0] + (255.0 - plain_empty[0]) * MODELING_PLANE_OPACITY;
    assert!((tinted[0] - whiter).abs() < 0.5, "{plain_empty:?} -> {tinted:?}");
    assert_eq!(still, plain_raised, "the model above it isn't covered");
}

#[test]
fn a_line_of_sight_lands_where_the_screen_point_was_projected_from() {
    let baked = surface(40_000, |_, _| None);
    let s = scene(&baked);
    for (x, y) in [(5.0, 5.0), (1.0, 9.0), (9.0, 1.0), (0.3, 0.3)] {
        let hit = s.trace(s.proj.project(x, y, 0.0)).expect("on the board");
        assert!((hit.p[0] - x).abs() < 0.02 && (hit.p[1] - y).abs() < 0.02, "{x},{y} -> {hit:?}");
        assert!(hit.p[2].abs() < 1e-3 && hit.side.is_none());
    }
}

#[test]
fn beside_the_board_there_is_nothing() {
    let baked = surface(40_000, |_, _| None);
    assert!(scene(&baked).trace(pos2(5.0, 5.0)).is_none());
}

#[test]
fn the_outer_sides_of_the_board_are_seen_and_are_darker_than_its_top() {
    let baked = surface(40_000, |_, _| None);
    let s = scene(&baked);
    let hit = s.trace(s.proj.project(5.0, 0.0, -0.25)).expect("the near side");
    assert!(hit.side.is_some(), "{hit:?}");
    assert!((hit.p[2] + 0.25).abs() < 0.01 && hit.p[1].abs() < 0.01, "{hit:?}");
    let top = s.colour(s.trace(s.proj.project(5.0, 5.0, 0.0)).unwrap());
    assert!(s.colour(hit)[0] < top[0], "side {:?} top {top:?}", s.colour(hit));
}

#[test]
fn a_cut_right_through_shows_what_is_behind_the_board() {
    let baked = surface(250_000, |x, y| inside(x, y, 4.0, 6.0).then_some(-0.5));
    let s = scene(&baked);
    // Through the middle of the hole, the near wall doesn't reach this far up the sight line.
    assert!(s.trace(s.proj.project(5.0, 5.2, -0.5)).is_none());
    assert!(s.trace(s.proj.project(2.0, 2.0, 0.0)).is_some());
}

#[test]
fn a_pocket_floor_is_found_at_its_depth() {
    let baked = surface(250_000, |x, y| inside(x, y, 3.0, 7.0).then_some(-0.2));
    let s = scene(&baked);
    let hit = s.trace(s.proj.project(5.0, 5.0, -0.2)).expect("the floor");
    assert!((hit.p[2] + 0.2).abs() < 1e-3 && (hit.p[0] - 5.0).abs() < 0.02, "{hit:?}");
}

#[test]
fn a_nearer_wall_hides_what_is_behind_it() {
    // A pocket: its floor just behind the side closest to the viewer is hidden by that side.
    let baked = surface(250_000, |x, y| inside(x, y, 3.0, 7.0).then_some(-0.4));
    let s = scene(&baked);
    let behind = s.proj.project(5.0, 3.02, -0.4);
    let hit = s.trace(behind).expect("something is in the way");
    assert!(hit.p[2] > -0.39, "the wall or the rim comes first: {hit:?}");
    // And walls show: part of the sight lines stop between top and floor.
    let far_wall = s.trace(s.proj.project(5.0, 7.0, -0.2)).expect("the far wall");
    assert!(far_wall.p[2] < -0.02 && far_wall.p[2] > -0.38, "{far_wall:?}");
}
