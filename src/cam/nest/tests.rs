//! Tests of nesting: in rows, in holes, in an outline and by shape.

use super::board::Board;
use super::cells::{cells_free, fill_cells};
use super::corner::Corner;
use super::inside::{box_fits_in, search_step};
use super::*;
use crate::geometry::geom::Path;

/// A rectangle from `lo` to `hi`, as a closed outline.
fn boxed(lo: P, hi: P) -> Path {
    Path::closed(vec![lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]])
}

fn part(lo: P, hi: P) -> BoxPart {
    BoxPart { lo, hi, fills: false }
}

fn sheet(w: f64, h: f64) -> Sheet {
    Sheet { w, h, there: Vec::new() }
}

/// From the bottom left corner, rows along X, no gaps, no turning.
fn plain() -> Settings {
    Settings {
        border: 0.0,
        clear: 0.0,
        from_right: false,
        from_top: false,
        along_x: true,
        turn_step: 0.0,
        mirror: false,
        part_in_part: false,
        resolution: 1.0,
    }
}

fn tos(found: &InRows) -> Vec<(P, usize)> {
    found.laid.iter().map(|l| (l.to, l.on)).collect()
}

#[test]
fn a_board_gives_the_first_free_place_past_what_is_taken() {
    let mut board = Board { run: 10.0, depth: 10.0, taken: Vec::new() };
    assert_eq!(board.spot(3.0, 2.0, 1.0), Some([0.0, 0.0]));
    board.taken.push(([0.0, 0.0], [4.0, 3.0]));
    assert_eq!(board.spot(3.0, 2.0, 1.0), Some([5.0, 0.0]));
    // Too long to go beside it: on the next row, the gap above it.
    assert_eq!(board.spot(8.0, 2.0, 1.0), Some([0.0, 4.0]));
    assert_eq!(board.spot(11.0, 2.0, 1.0), None);
}

#[test]
fn a_corner_turns_a_box_onto_its_board_and_back() {
    // From the top right, rows up the sheet, on a sheet 20 by 10 with a border of 1.
    let corner = Corner::new(20.0, 10.0, 1.0, (true, true), false);
    let (lo, hi) = corner.on_board([14.0, 6.0], [19.0, 9.0]);
    assert_eq!((lo, hi), ([0.0, 0.0], [3.0, 5.0]));
    assert_eq!(corner.on_sheet(lo, [5.0, 3.0]), [14.0, 6.0]);
    let board = corner.board(Vec::new());
    assert_eq!((board.run, board.depth), (8.0, 18.0));
}

#[test]
fn cells_are_taken_and_found_free_across_words() {
    let mut rows = vec![vec![0u64; 3]; 2];
    assert!(cells_free(&rows, 1, 0, 192));
    fill_cells(&mut rows, 1, 60, 70);
    assert!(cells_free(&rows, 1, 0, 60));
    assert!(!cells_free(&rows, 1, 59, 61));
    assert!(!cells_free(&rows, 1, 69, 130));
    assert!(cells_free(&rows, 1, 70, 192));
    assert!(cells_free(&rows, 0, 0, 192));
}

#[test]
fn a_point_turns_about_a_centre_after_mirroring() {
    let quarter = 90f64.to_radians().sin_cos();
    let p = turned([3.0, 1.0], [1.0, 1.0], false, quarter);
    assert!((p[0] - 1.0).abs() < 1e-12 && (p[1] - 3.0).abs() < 1e-12);
    let p = turned([3.0, 1.0], [1.0, 1.0], true, quarter);
    assert!((p[0] - 1.0).abs() < 1e-12 && (p[1] + 1.0).abs() < 1e-12);
    assert_eq!(turned([3.0, 2.0], [1.0, 1.0], true, (0.0, 1.0)), [-1.0, 2.0]);
}

#[test]
fn the_search_step_is_coarser_only_for_a_very_big_box() {
    assert_eq!(search_step([0.0, 0.0], [10.0, 10.0], 0.5), 0.5);
    // 400 by 400 at 0.5 is 640,000 places, 16 times too many: steps 4 times as long.
    assert_eq!(search_step([0.0, 0.0], [400.0, 400.0], 0.5), 2.0);
}

#[test]
fn a_box_fits_in_a_hole_only_wholly_inside() {
    let hole = boxed([0.0, 0.0], [10.0, 10.0]);
    assert!(box_fits_in(&hole, [1.0, 1.0], [9.0, 9.0], 1.0));
    assert!(!box_fits_in(&hole, [1.0, 1.0], [9.0, 9.0], 1.5));
    assert!(!box_fits_in(&hole, [8.0, 8.0], [11.0, 9.0], 0.0));
    // An L: the box's corners are all inside, but the inner corner of the L is in the box.
    let l = Path::closed(vec![[0.0, 0.0], [10.0, 0.0], [10.0, 4.0], [4.0, 4.0], [4.0, 10.0], [0.0, 10.0]]);
    assert!(box_fits_in(&l, [1.0, 1.0], [3.0, 9.0], 0.0));
    assert!(!box_fits_in(&l, [1.0, 1.0], [5.0, 5.0], 0.0));
}

#[test]
fn the_tallest_parts_come_first_and_equal_ones_keep_their_order() {
    let mut parts = vec![(0, [2.0, 3.0]), (1, [5.0, 1.0]), (2, [1.0, 3.0]), (3, [4.0, 4.0])];
    sort_tallest_first(&mut parts, true, |p| ([0.0, 0.0], p.1));
    assert_eq!(parts.iter().map(|p| p.0).collect::<Vec<_>>(), [3, 0, 2, 1]);
    sort_tallest_first(&mut parts, false, |p| ([0.0, 0.0], p.1));
    assert_eq!(parts.iter().map(|p| p.0).collect::<Vec<_>>(), [1, 3, 0, 2]);
}

#[test]
fn rows_start_a_new_row_when_the_sheet_is_full_across() {
    let parts = [part([3.0, 3.0], [7.0, 6.0]), part([0.0, 0.0], [4.0, 2.0]), part([5.0, 5.0], [9.0, 7.0])];
    let found = in_rows(&parts, &sheet(10.0, 10.0), &plain());
    assert_eq!(tos(&found), [([0.0, 0.0], 0), ([4.0, 0.0], 0), ([0.0, 3.0], 0)]);
    assert!(found.laid.iter().all(|l| l.whole));
    assert!(found.copies.is_empty() && !found.over);
    // With a gap of 1 between parts and a border of 0.5.
    let set = Settings { border: 0.5, clear: 1.0, ..plain() };
    assert_eq!(tos(&in_rows(&parts, &sheet(10.0, 10.0), &set)), [([0.5, 0.5], 0), ([5.5, 0.5], 0), ([0.5, 4.5], 0)]);
}

#[test]
fn rows_run_from_the_chosen_corner_and_along_the_chosen_side() {
    let parts = [part([0.0, 0.0], [4.0, 3.0]), part([0.0, 0.0], [4.0, 2.0]), part([0.0, 0.0], [4.0, 2.0])];
    let set = Settings { from_right: true, from_top: true, ..plain() };
    assert_eq!(tos(&in_rows(&parts, &sheet(10.0, 10.0), &set)), [([6.0, 7.0], 0), ([2.0, 8.0], 0), ([6.0, 5.0], 0)]);
    // Up the sheet: the three don't fit in a height of 6, so the third starts the next column.
    let set = Settings { along_x: false, ..plain() };
    assert_eq!(tos(&in_rows(&parts, &sheet(10.0, 6.0), &set)), [([0.0, 0.0], 0), ([0.0, 3.0], 0), ([4.0, 0.0], 0)]);
}

#[test]
fn rows_go_on_to_a_new_sheet_and_say_when_they_run_past() {
    let parts = [part([0.0, 0.0], [6.0, 6.0]), part([0.0, 0.0], [6.0, 6.0])];
    let found = in_rows(&parts, &sheet(10.0, 10.0), &plain());
    assert_eq!(tos(&found), [([0.0, 0.0], 0), ([0.0, 0.0], 1)]);
    assert!(!found.over);
    // A part taller than the sheet is laid all the same, and doesn't count as placed.
    let found = in_rows(&[part([0.0, 0.0], [4.0, 12.0])], &sheet(10.0, 10.0), &plain());
    assert_eq!(tos(&found), [([0.0, 0.0], 0)]);
    assert!(found.over && !found.laid[0].whole);
}

#[test]
fn rows_go_around_what_is_on_the_sheet() {
    let there = Sheet { w: 10.0, h: 10.0, there: vec![boxed([0.0, 0.0], [4.0, 4.0])] };
    let set = Settings { clear: 1.0, ..plain() };
    let found = in_rows(&[part([0.0, 0.0], [3.0, 3.0]), part([0.0, 0.0], [7.0, 2.0])], &there, &set);
    assert_eq!(tos(&found), [([5.0, 0.0], 0), ([0.0, 5.0], 0)]);
}

#[test]
fn copies_fill_the_room_left_in_the_rows() {
    let parts = [BoxPart { lo: [2.0, 2.0], hi: [7.0, 7.0], fills: true }];
    let found = in_rows(&parts, &sheet(10.0, 10.0), &plain());
    assert_eq!(tos(&found), [([0.0, 0.0], 0)]);
    let copies: Vec<(usize, P, usize)> = found.copies.iter().map(|c| (c.part, c.to, c.sheet)).collect();
    assert_eq!(copies, [(0, [5.0, 0.0], 0), (0, [0.0, 5.0], 0), (0, [5.0, 5.0], 0)]);
}

#[test]
fn a_part_turns_to_the_shallowest_row_that_fits() {
    let bar = |w: f64, h: f64| vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]];
    let set = Settings { turn_step: 90.0, ..plain() };
    // Standing, it lies down for a shallower row; lying, it stays.
    assert_eq!(row_turn(&bar(10.0, 30.0), [5.0, 15.0], &sheet(100.0, 100.0), &set), Some(90.0));
    assert_eq!(row_turn(&bar(30.0, 10.0), [15.0, 5.0], &sheet(100.0, 100.0), &set), None);
    // Too long to lie across the sheet, it stands.
    assert_eq!(row_turn(&bar(30.0, 10.0), [15.0, 5.0], &sheet(20.0, 100.0), &set), Some(90.0));
    // No turning: it stays as it lies.
    assert_eq!(row_turn(&bar(10.0, 30.0), [5.0, 15.0], &sheet(100.0, 100.0), &plain()), None);
}

#[test]
fn the_holes_of_a_part_are_its_outlines_smaller_than_the_biggest() {
    let (outer, hole) = (boxed([0.0, 0.0], [10.0, 10.0]), boxed([2.0, 2.0], [8.0, 8.0]));
    assert_eq!(holes_among(vec![hole.clone(), outer.clone()]), vec![hole]);
    assert!(holes_among(vec![outer]).is_empty());
    assert!(holes_among(Vec::new()).is_empty());
}

#[test]
fn a_small_part_goes_into_the_hole_of_a_bigger_one() {
    let parts = [part([20.0, 0.0], [22.0, 2.0]), part([0.0, 0.0], [10.0, 10.0]), part([30.0, 0.0], [37.0, 3.0])];
    let holes = [Vec::new(), vec![boxed([2.0, 2.0], [8.0, 8.0])], Vec::new()];
    let set = Settings { clear: 1.0, ..plain() };
    let found = in_holes(&parts, &holes, &set);
    // The 2 by 2 goes in, the gap from the hole's side; the 7 by 3 has no room there.
    assert_eq!(found.guests, [Guest { part: 0, host: 0, at: [3.0, 3.0] }]);
    assert_eq!(found.order, [1, 2]);
    // What fills the room left stays out of holes.
    let filling = [BoxPart { fills: true, ..parts[0] }, parts[1], parts[2]];
    let found = in_holes(&filling, &holes, &set);
    assert!(found.guests.is_empty());
    assert_eq!(found.order, [1, 2, 0]);
}

#[test]
fn an_outline_is_filled_biggest_first_from_the_corner() {
    let outline = boxed([0.0, 0.0], [10.0, 10.0]);
    let parts = [part([50.0, 50.0], [52.0, 52.0]), part([60.0, 60.0], [63.0, 63.0]), part([0.0, 0.0], [20.0, 2.0])];
    let set = Settings { border: 1.0, ..plain() };
    let found = in_outline(&parts, &outline, &set).unwrap();
    assert_eq!(found, [(2, vec![]), (1, vec![[1.0, 1.0]]), (0, vec![[4.0, 1.0]])]);
    let set = Settings { border: 1.0, from_right: true, from_top: true, along_x: false, ..plain() };
    let found = in_outline(&parts[..2], &outline, &set).unwrap();
    assert_eq!(found, [(1, vec![[6.0, 6.0]]), (0, vec![[7.0, 4.0]])]);
    assert_eq!(in_outline(&parts, &Path::closed(Vec::new()), &set), None);
}

#[test]
fn copies_fill_the_room_left_in_an_outline() {
    let outline = boxed([0.0, 0.0], [10.0, 10.0]);
    let parts = [BoxPart { lo: [0.0, 0.0], hi: [4.0, 4.0], fills: true }];
    let set = Settings { border: 1.0, ..plain() };
    let found = in_outline(&parts, &outline, &set).unwrap();
    assert_eq!(found, [(0, vec![[1.0, 1.0], [5.0, 1.0], [1.0, 5.0], [5.0, 5.0]])]);
}

#[test]
fn parts_nest_by_shape_side_by_side_from_the_corner() {
    // Cells of 0.5: a part takes the cells its material touches, so a 20 by 20 square takes
    // 42 cells each way, and the sheet's first cell, half over its side, is never used.
    let square = |x: f64| Shape { outlines: vec![boxed([x, 40.0], [x + 20.0, 60.0])], may_turn: true, fills: false };
    let found = by_shape(&[square(40.0), square(70.0)], &sheet(100.0, 100.0), None, &plain());
    assert_eq!((found.left_out, found.sheets), (0, 1));
    assert_eq!(found.laid.len(), 2);
    assert_eq!((found.laid[0].part, found.laid[0].centre), (0, [50.0, 50.0]));
    assert_eq!(found.laid[0].places, [ShapePlace { sheet: 0, turn: 0.0, flip: false, shift: [-39.0, -39.0] }]);
    assert_eq!((found.laid[1].part, found.laid[1].centre), (1, [80.0, 50.0]));
    assert_eq!(found.laid[1].places, [ShapePlace { sheet: 0, turn: 0.0, flip: false, shift: [-48.0, -39.0] }]);
}

#[test]
fn by_shape_a_part_turns_to_fit_and_goes_on_a_new_sheet_or_is_left_out() {
    let bar = Shape { outlines: vec![boxed([0.0, 0.0], [30.0, 10.0])], may_turn: true, fills: false };
    let set = Settings { turn_step: 90.0, ..plain() };
    // Too long to lie across a sheet 20 wide: it stands.
    let found = by_shape(std::slice::from_ref(&bar), &sheet(20.0, 100.0), None, &set);
    assert_eq!(found.laid[0].places.iter().map(|p| p.turn).collect::<Vec<_>>(), [90.0]);
    // One that may not turn has no place: none on a new sheet either, so it is left out.
    let fixed = Shape { may_turn: false, ..bar.clone() };
    let found = by_shape(&[fixed], &sheet(20.0, 100.0), None, &set);
    assert_eq!((found.laid.len(), found.left_out, found.sheets), (0, 1, 1));
    // Two that fill the sheet one each: the second starts a new sheet.
    let big = Shape { outlines: vec![boxed([0.0, 0.0], [60.0, 60.0])], may_turn: false, fills: false };
    let found = by_shape(&[big.clone(), big.clone()], &sheet(100.0, 100.0), None, &plain());
    assert_eq!(found.laid.iter().map(|l| l.places[0].sheet).collect::<Vec<_>>(), [0, 1]);
    assert_eq!(found.sheets, 2);
    // In an outline there is no new sheet: the second is left out.
    let outline = boxed([0.0, 0.0], [100.0, 100.0]);
    let found = by_shape(&[big.clone(), big], &sheet(200.0, 200.0), Some(&outline), &plain());
    assert_eq!((found.laid.len(), found.left_out, found.sheets), (1, 1, 1));
    // A part with nothing closed is left alone.
    let found = by_shape(&[Shape::default()], &sheet(100.0, 100.0), None, &plain());
    assert_eq!((found.laid.len(), found.left_out), (0, 0));
}

#[test]
fn by_shape_a_part_goes_into_the_hole_of_another_only_with_part_in_part() {
    let ring = Shape { outlines: vec![boxed([0.0, 0.0], [60.0, 60.0]), boxed([10.0, 10.0], [50.0, 50.0])], may_turn: false, fills: false };
    let small = Shape { outlines: vec![boxed([0.0, 0.0], [20.0, 20.0])], may_turn: false, fills: false };
    // Both start at the origin, so each one's shift is where it lands.
    let inside = |found: &ByShape| {
        let s = found.laid[1].places[0].shift;
        let r = found.laid[0].places[0].shift;
        s[0] > r[0] + 10.0 && s[0] + 20.0 < r[0] + 50.0 && s[1] > r[1] + 10.0 && s[1] + 20.0 < r[1] + 50.0
    };
    // No room beside the ring on a sheet 70 wide: in its hole, or else above it.
    let set = Settings { part_in_part: true, ..plain() };
    assert!(inside(&by_shape(&[ring.clone(), small.clone()], &sheet(70.0, 100.0), None, &set)));
    assert!(!inside(&by_shape(&[ring, small], &sheet(70.0, 100.0), None, &plain())));
}
