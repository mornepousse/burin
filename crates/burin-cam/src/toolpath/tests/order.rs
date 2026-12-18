//! Tests of the order shapes are cut in, and of where on a shape the cut starts.

use super::*;
use burin_geometry::geom::{circle, rect};

/// Small shapes scattered as drilled parts are: a block of them, then another far away.
fn scattered() -> Vec<Path> {
    let mut paths = Vec::new();
    for (cx, cy) in [(20.0, 20.0), (300.0, 40.0), (40.0, 300.0), (320.0, 310.0)] {
        for row in 0..4 {
            for col in 0..4 {
                paths.push(Path::closed(rect([cx + col as f64 * 12.0, cy + row as f64 * 12.0 + col as f64], 6.0, 6.0, 0.0)));
            }
        }
    }
    paths
}

fn rapid_travel(moves: &[Move]) -> f64 {
    moves.windows(2).filter(|w| w[1].rapid).map(|w| (w[1].p[0] - w[0].p[0]).hypot(w[1].p[1] - w[0].p[1])).sum()
}

#[test]
fn the_order_with_the_least_travel_of_those_ticked_is_used() {
    // A column of shapes: bottom to top wins over left to right, whatever order they came in.
    let mut o = op(OpKind::Profile, squares(&[[2.0, 8.0], [2.02, 2.0], [1.98, 5.0]]));
    o.cut_depth = 0.1;
    o.side = Side::On;
    o.order_choices = Some(OrderChoices { selection: false, left_to_right: true, bottom_to_top: true, grid: false, shortest: false });
    let order = |o: &Op| -> Vec<i64> {
        let c = cuts(&generate(o, M, &SHEET, None).unwrap());
        let mut out: Vec<i64> = Vec::new();
        for p in c {
            let row = (p[1] / 3.0).round() as i64;
            if out.last() != Some(&row) {
                out.push(row);
            }
        }
        out
    };
    assert_eq!(order(&o), [1, 2, 3], "bottom to top");
    o.order_choices = Some(OrderChoices { selection: true, left_to_right: false, bottom_to_top: false, grid: false, shortest: false });
    assert_eq!(order(&o), [3, 1, 2], "as they were selected");
}

#[test]
fn nothing_ticked_tries_the_same_three_as_the_default() {
    let shapes = squares(&[[2.0, 8.0], [8.0, 2.0], [5.0, 5.0], [2.0, 2.0], [8.0, 8.0]]);
    let mut o = op(OpKind::Profile, shapes);
    o.cut_depth = 0.1;
    o.side = Side::On;
    o.order_choices = Some(OrderChoices::default());
    let usual = cuts(&generate(&o, M, &SHEET, None).unwrap());
    o.order_choices = Some(OrderChoices { selection: false, left_to_right: false, bottom_to_top: false, grid: false, shortest: false });
    assert_eq!(cuts(&generate(&o, M, &SHEET, None).unwrap()), usual);
}

#[test]
fn cells_are_a_size_worked_out_from_the_typical_shape() {
    let box_at = |x: f64, y: f64, size: f64| Placed { start: [x, y], end: [x, y], lo: [x, y], hi: [x + size, y + size] };
    // Fewer than four: all in one.
    let few = [box_at(0.0, 0.0, 1.0), box_at(9.0, 9.0, 1.0)];
    assert_eq!(cell_counts(&few, &[0, 1], 30.0, 30.0), (1, 1));
    // Twenty shapes of size 2, with one huge and one tiny that don't count: cells of 1.5 x 2.
    let mut many: Vec<Placed> = (0..18).map(|i| box_at(i as f64, 0.0, 2.0)).collect();
    many.push(box_at(0.0, 0.0, 500.0));
    many.push(box_at(0.0, 0.0, 0.001));
    let all: Vec<usize> = (0..many.len()).collect();
    assert_eq!(cell_counts(&many, &all, 30.0, 15.0), (10, 5));
    // No size to go by, and no more than the most there can be.
    let points: Vec<Placed> = (0..5).map(|i| box_at(i as f64, 0.0, 0.0)).collect();
    assert_eq!(cell_counts(&points, &[0, 1, 2, 3, 4], 30.0, 30.0), (20, 20));
    assert_eq!(cell_counts(&many, &all, 3000.0, 15.0), (200, 5));
}

#[test]
fn left_to_right_goes_up_one_column_and_down_the_next() {
    let spots: Vec<Placed> = [[1.0, 1.0], [1.0, 9.0], [9.0, 9.0], [9.0, 1.0], [5.0, 1.0], [5.0, 9.0]]
        .iter()
        .map(|s: &P| Placed { start: *s, end: *s, lo: *s, hi: [s[0] + 2.5, s[1] + 2.5] })
        .collect();
    let level: Vec<usize> = (0..spots.len()).collect();
    assert_eq!(swept(&spots, &level, Sweep::LeftToRight, [0.0, 0.0]), [0, 1, 5, 4, 3, 2]);
    // The row between them has nothing in it, so the top row goes the same way as the bottom.
    assert_eq!(swept(&spots, &level, Sweep::BottomToTop, [0.0, 0.0]), [0, 4, 3, 1, 5, 2]);
}

#[test]
fn a_grid_goes_on_to_the_nearest_cell_each_time() {
    // The rows are further apart than the columns, so it goes along one and back along the next.
    let mut o = op(OpKind::Profile, squares(&[[2.0, 2.0], [4.0, 2.0], [6.0, 2.0], [2.0, 5.0], [4.0, 5.0], [6.0, 5.0]]));
    o.cut_depth = 0.1;
    o.side = Side::On;
    o.order_choices = Some(OrderChoices { selection: false, left_to_right: false, bottom_to_top: false, grid: true, shortest: false });
    let c = cuts(&generate(&o, M, &SHEET, None).unwrap());
    let mut seq: Vec<(i64, i64)> = Vec::new();
    for p in c {
        let k = ((p[0] / 2.0).round() as i64, (p[1] / 2.5).round() as i64);
        if seq.last() != Some(&k) {
            seq.push(k);
        }
    }
    assert_eq!(seq, [(1, 1), (2, 1), (3, 1), (3, 2), (2, 2), (1, 2)]);
}

#[test]
fn the_start_can_go_to_any_point_on_a_loop() {
    let path = rect([5.0, 5.0], 4.0, 2.0, 0.0);
    let mut near = path.clone();
    start_loop_near_point(&mut near, spot_on_box(&path, 0).unwrap());
    assert_eq!(near[0], [3.0, 6.0], "top left");
    let mut mid = path.clone();
    start_loop_near_point(&mut mid, spot_on_box(&path, 5).unwrap());
    assert_eq!(mid[0], [5.0, 4.0], "middle of the bottom, a new point on the side");
    assert_eq!(mid.len(), 5);
}

#[test]
fn a_worked_out_loop_starts_level_with_the_start_of_its_shape() {
    // A shape drawn from the middle of its right side, cut outside it.
    let mut shape = rect([50.0, 50.0], 40.0, 40.0, 0.0);
    start_loop_near_point(&mut shape, [70.0, 50.0]);
    assert_eq!(shape[0], [70.0, 50.0]);
    let mut o = op(OpKind::Profile, vec![Path::closed(shape)]);
    o.tool.pass_depth = 10.0;
    o.cut_depth = 0.1;
    o.side = Side::Outside;
    o.start_at = StartAt::Keep;
    let first = cuts(&generate(&o, M, &SHEET, None).unwrap())[0];
    assert!((first[0] - 70.125).abs() < 0.01 && (first[1] - 50.0).abs() < 1e-6, "{first:?}");
}

#[test]
fn holes_are_cut_before_the_part_around_them() {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([5.0, 5.0], 6.0, 6.0, 0.0)), Path::closed(rect([5.0, 5.0], 1.0, 1.0, 0.0))]);
    o.tool.pass_depth = 10.0;
    o.cut_depth = 0.25;
    o.side = Side::On;
    let c = cuts(&generate(&o, M, &SHEET, None).unwrap());
    let near_middle = |p: &[f64; 3]| (p[0] - 5.0).abs() < 1.0 && (p[1] - 5.0).abs() < 1.0;
    assert!(near_middle(&c[0]), "the hole first: {:?}", c[0]);
    assert!(!near_middle(c.last().unwrap()));
    // Whatever order the shapes are chosen in.
    o.order_choices = Some(OrderChoices { selection: true, left_to_right: false, bottom_to_top: false, grid: false, shortest: false });
    let c = cuts(&generate(&o, M, &SHEET, None).unwrap());
    assert!(near_middle(&c[0]));
}

#[test]
fn worked_out_outlines_follow_the_order_shapes_were_clicked() {
    let mut o = op(OpKind::Profile, squares(&[[8.0, 5.0], [2.0, 5.0], [5.0, 5.0]]));
    o.tool.pass_depth = 10.0;
    o.cut_depth = 0.25;
    o.side = Side::Outside;
    o.order_choices = Some(OrderChoices { selection: true, left_to_right: false, bottom_to_top: false, grid: false, shortest: false });
    let c = cuts(&generate(&o, M, &SHEET, None).unwrap());
    let mut seq: Vec<i64> = Vec::new();
    for p in c {
        let k = (p[0] / 3.0).round() as i64;
        if seq.last() != Some(&k) {
            seq.push(k);
        }
    }
    assert_eq!(seq, [3, 1, 2]);
}

#[test]
fn with_several_orders_ticked_the_travel_is_short() {
    let mut o = op(OpKind::Profile, scattered());
    o.tool.dia = 2.0;
    o.tool.pass_depth = 10.0;
    o.cut_depth = 1.0;
    o.side = Side::On;
    o.order_choices = Some(OrderChoices { selection: false, left_to_right: true, bottom_to_top: false, grid: false, shortest: false });
    let left_to_right = rapid_travel(&generate(&o, M, &SHEET, None).unwrap());
    o.order_choices = Some(OrderChoices::default());
    let several = rapid_travel(&generate(&o, M, &SHEET, None).unwrap());
    assert!(several < left_to_right * 0.6, "{several} against {left_to_right}");
    // Each block is finished before going on to the next, near enough a tour of the four.
    assert!(several < 1900.0, "{several}");
}

#[test]
fn a_single_order_ticked_is_kept_to() {
    let mut o = op(OpKind::Profile, scattered());
    o.tool.dia = 2.0;
    o.tool.pass_depth = 10.0;
    o.cut_depth = 1.0;
    o.side = Side::On;
    o.order_choices = Some(OrderChoices { selection: false, left_to_right: true, bottom_to_top: false, grid: false, shortest: false });
    let starts: Vec<f64> =
        generate(&o, M, &SHEET, None).unwrap().windows(2).filter(|w| w[0].rapid && !w[1].rapid).map(|w| w[1].p[0]).collect();
    assert!(starts.windows(2).all(|w| w[1] >= w[0] - 6.1), "left to right, whatever the travel: {starts:?}");
}

#[test]
fn the_shortest_path_is_the_best_loop_back_to_the_start() {
    let length = |list: &[usize], spots: &[P], from: P| {
        let mut at = from;
        let mut sum = 0.0;
        for k in list {
            sum += (spots[*k][0] - at[0]).hypot(spots[*k][1] - at[1]);
            at = spots[*k];
        }
        sum + (from[0] - at[0]).hypot(from[1] - at[1])
    };
    // Along a line and back.
    let line: Vec<P> = [10.0, -11.0, 22.0, -24.0, 40.0, -44.0, 70.0, -80.0].iter().map(|x: &f64| [*x, 0.0]).collect();
    let way = shortest_tour(&line, [0.0, 0.0]);
    assert!((length(&way, &line, [0.0, 0.0]) - 300.0).abs() < 1e-6, "{way:?}");
    // Round a ring, however the spots were listed.
    let ring: Vec<P> =
        (0..60).map(|i| (i * 37 % 60) as f64 * std::f64::consts::TAU / 60.0).map(|a: f64| [100.0 * a.cos(), 100.0 * a.sin()]).collect();
    let way = shortest_tour(&ring, [100.0, 0.0]);
    let mut seen = way.clone();
    seen.sort();
    assert_eq!(seen, (0..60).collect::<Vec<_>>());
    assert!(length(&way, &ring, [100.0, 0.0]) < std::f64::consts::TAU * 100.0 * 1.001);
    // Fewer than three are left as they came.
    assert_eq!(shortest_tour(&[[9.0, 9.0], [1.0, 1.0]], [0.0, 0.0]), [0, 1]);
}

#[test]
fn the_way_back_counts_when_choosing_between_orders() {
    // Four on a line, and the tool in line with them.
    let spots: Vec<Placed> =
        [[5.0, 0.0], [1.0, 0.0], [3.0, 0.0], [7.0, 0.0]].iter().map(|s: &P| Placed { start: *s, end: *s, lo: *s, hi: *s }).collect();
    let level = [0, 1, 2, 3];
    let selection = OrderChoices { selection: true, left_to_right: false, bottom_to_top: false, grid: false, shortest: true };
    // As chosen: 5 + 4 + 2 + 4 + 7 = 22; the best loop there and back is 14.
    assert_eq!(order_level(&spots, &level, selection, [0.0, 0.0]).len(), 4);
    assert_ne!(order_level(&spots, &level, selection, [0.0, 0.0]), level);
}

#[test]
fn deeper_shapes_are_ordered_from_a_fixed_point_with_the_inside_cut_first() {
    // A plate holding a frame holding two holes.
    let shape = |c: P, side: f64| (rect(c, side, side, 0.0), true);
    let items = vec![shape([50.0, 50.0], 90.0), shape([50.0, 50.0], 40.0), shape([45.0, 50.0], 4.0), shape([55.0, 50.0], 4.0)];
    let order = sequence_order(&items, OrderChoices::default(), [0.0, 0.0, 0.0]);
    assert_eq!(order[2..], [1, 0], "each after what it holds");
    assert!(order[..2].contains(&2) && order[..2].contains(&3));
}

#[test]
fn crossings_are_undone_in_the_way_round() {
    // Nearest-first alone goes along a line and has to come all the way back.
    let spots: Vec<(Vec<P>, bool)> =
        [10.0, -11.0, 22.0, -24.0, 40.0, -44.0, 70.0, -80.0].iter().map(|x: &f64| (vec![[*x, 0.0]], false)).collect();
    let way = shortest_way(spots, [0.0, 0.0]);
    let travel = way.windows(2).map(|w| (w[1].0[0][0] - end_of(&w[0])[0]).hypot(w[1].0[0][1] - end_of(&w[0])[1])).sum::<f64>();
    // The best goes all the way to one end and back to the other.
    assert!(travel <= 70.0 * 2.0 + 80.0 + 1e-6, "{travel}");
}

#[test]
fn what_is_inside_another_stays_first_however_short_the_way() {
    let mut paths = scattered();
    let plate = Path::closed(rect([35.0, 35.0], 70.0, 70.0, 0.0));
    paths.push(plate);
    let mut o = op(OpKind::Profile, paths);
    o.tool.dia = 2.0;
    o.tool.pass_depth = 10.0;
    o.cut_depth = 1.0;
    o.side = Side::On;
    let moves = generate(&o, M, &SHEET, None).unwrap();
    let starts: Vec<[f64; 3]> = moves.windows(2).filter(|w| w[0].rapid && !w[1].rapid).map(|w| w[1].p).collect();
    // The plate's outline is cut after all sixteen squares it holds.
    let plate_at = starts.iter().position(|p| (p[0] - 35.0).abs() > 34.9 || (p[1] - 35.0).abs() > 34.9).unwrap();
    let held_before = starts[..plate_at].iter().filter(|p| p[0] < 70.0 && p[1] < 70.0).count();
    assert_eq!(held_before, 16);
}

#[test]
fn an_optimised_start_is_the_point_of_the_loop_nearest_the_tool() {
    // The corners, not a point part way along a side.
    let mut pts = rect([50.0, 50.0], 80.0, 20.0, 0.0);
    start_near(&mut pts, [100.0, 0.0]);
    assert_eq!(pts[0], [90.0, 40.0]);
    let mut pts = rect([50.0, 50.0], 80.0, 20.0, 0.0);
    start_near(&mut pts, [0.0, 100.0]);
    assert_eq!(pts[0], [10.0, 60.0]);
    // On a round shape, whichever of its quarter points is nearest.
    let mut round = circle([50.0, 50.0], 10.0);
    start_near(&mut round, [200.0, 50.0]);
    assert!((round[0][0] - 60.0).abs() < 1e-9 && (round[0][1] - 50.0).abs() < 1e-9, "{:?}", round[0]);
    let mut round = circle([50.0, 50.0], 10.0);
    start_near(&mut round, [0.0, 70.0]);
    assert!((round[0][0] - 40.0).abs() < 1e-9 && (round[0][1] - 50.0).abs() < 1e-9, "the left one, not the nearest point: {:?}", round[0]);
}

#[test]
fn each_chosen_point_moves_the_start_of_a_shape() {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([50.0, 50.0], 80.0, 20.0, 0.0))]);
    o.tool.pass_depth = 10.0;
    o.cut_depth = 0.1;
    o.side = Side::On;
    let spots = [[10.0, 60.0], [50.0, 60.0], [90.0, 60.0], [90.0, 50.0], [90.0, 40.0], [50.0, 40.0], [10.0, 40.0], [10.0, 50.0]];
    for (i, spot) in spots.iter().enumerate() {
        o.start_at = StartAt::Near(i as u8);
        let first = cuts(&generate(&o, M, &SHEET, None).unwrap())[0];
        assert!((first[0] - spot[0]).abs() < 1e-6 && (first[1] - spot[1]).abs() < 1e-6, "{i}: {first:?}");
    }
}

#[test]
fn an_open_line_starts_from_the_end_nearer_the_chosen_point() {
    let mut o = op(OpKind::Profile, vec![Path { pts: vec![[10.0, 10.0], [90.0, 10.0]], closed: false }]);
    o.tool.pass_depth = 10.0;
    o.cut_depth = 0.1;
    o.side = Side::On;
    o.start_at = StartAt::Near(7);
    assert!((cuts(&generate(&o, M, &SHEET, None).unwrap())[0][0] - 10.0).abs() < 1e-6, "left");
    o.start_at = StartAt::Near(3);
    assert!((cuts(&generate(&o, M, &SHEET, None).unwrap())[0][0] - 90.0).abs() < 1e-6, "right");
}

#[test]
fn leads_leave_the_start_where_it_is_unless_a_point_is_chosen() {
    let path = rect([50.0, 50.0], 80.0, 20.0, 0.0);
    let mut o = op(OpKind::Profile, vec![Path::closed(path.clone())]);
    o.tool.pass_depth = 10.0;
    o.cut_depth = 0.1;
    o.side = Side::On;
    o.lead = true;
    o.lead_distance = 1.0;
    o.start_at = StartAt::Optimize;
    let optimised = generate(&o, M, &SHEET, None).unwrap();
    o.start_at = StartAt::Keep;
    assert_eq!(cuts(&optimised), cuts(&generate(&o, M, &SHEET, None).unwrap()));
    o.start_at = StartAt::Near(5);
    assert_ne!(cuts(&optimised), cuts(&generate(&o, M, &SHEET, None).unwrap()));
}

#[test]
fn a_tie_between_ways_round_goes_to_the_one_starting_nearest_the_tool() {
    // Four shapes one above the other, the tool above them: the same loop either way round.
    let shapes: Vec<(Vec<P>, bool)> = (0..4).map(|k| (rect([700.0, 550.0 + 180.0 * k as f64], 400.0, 170.0, 0.0), true)).collect();
    let choices = OrderChoices { selection: false, left_to_right: true, bottom_to_top: true, grid: true, shortest: false };
    let order = sequence_order(&shapes, choices, [940.0, 1240.0, 50.0]);
    assert_eq!(order, vec![3, 2, 1, 0], "from the top, nearest the tool");
}

#[test]
fn a_kept_start_point_stays_kept() {
    let path = rect([50.0, 50.0], 80.0, 20.0, 0.0);
    let mut o = op(OpKind::Profile, vec![Path::closed(path.clone())]);
    o.tool.pass_depth = 10.0;
    o.cut_depth = 0.1;
    o.side = Side::On;
    o.start_at = StartAt::Keep;
    let first = cuts(&generate(&o, M, &SHEET, None).unwrap())[0];
    assert!(path.iter().any(|p| (p[0] - first[0]).abs() < 1e-9 && (p[1] - first[1]).abs() < 1e-9), "{first:?}");
}

#[test]
fn open_lines_start_from_the_nearer_end_when_either_way_is_ticked() {
    let lines = vec![Path::open(vec![[1.0, 1.0], [4.0, 1.0]]), Path::open(vec![[8.0, 2.0], [4.0, 2.0]])];
    let mut o = op(OpKind::Profile, lines);
    o.side = Side::On;
    o.order = Order::AsDrawn;
    o.order_choices = None;
    o.tool.pass_depth = 10.0;
    // Between the lines: the trips out from home and back left out.
    let travel = |o: &Op| rapid_travel(working_moves(&generate(o, M, &SHEET, None).unwrap()));
    let drawn = travel(&o);
    o.open_either_way = true;
    let moves = generate(&o, M, &SHEET, None).unwrap();
    let second_start = moves.iter().filter(|m| !m.rapid && m.p[2] < 0.0 && (m.p[1] - 2.0).abs() < 1e-9).map(|m| m.p[0]).next().unwrap();
    assert!((second_start - 4.0).abs() < 1e-9, "the second line from its end at x = 4, not 8: {second_start}");
    assert!(travel(&o) < drawn - 3.0, "{} against {drawn}", travel(&o));
    // Off, nothing changes: the second line from where it was drawn to start.
    o.open_either_way = false;
    assert!((travel(&o) - drawn).abs() < 1e-12);
}

/// Separate pockets with no order ticked: the nearest to the tool first, or as drawn.
#[test]
fn separate_pockets_are_cleared_nearest_first_or_as_drawn() {
    let centres = [[8.0, 8.0], [2.0, 2.0], [5.0, 5.0]];
    let mut o = op(OpKind::Pocket, centres.iter().map(|c| Path::closed(rect(*c, 1.0, 1.0, 0.0))).collect());
    (o.tool.pass_depth, o.order_choices) = (10.0, None);
    let visits = |o: &Op| -> Vec<usize> {
        let mut seen = Vec::new();
        for p in cuts(&safe(o)) {
            let k = centres.iter().position(|c| (p[0] - c[0]).abs() < 0.5 && (p[1] - c[1]).abs() < 0.5).expect("inside one of the pockets");
            if seen.last() != Some(&k) {
                seen.push(k);
            }
        }
        seen
    };
    // From home at the corner: the pockets in order of how far they are.
    assert_eq!(visits(&o), vec![1, 2, 0]);
    o.order = Order::AsDrawn;
    assert_eq!(visits(&o), vec![0, 1, 2]);
    // As drawn wins over the orders ticked in the form, unless picking order is one of them.
    o.order_choices = Some(OrderChoices { selection: false, left_to_right: true, bottom_to_top: false, grid: false, shortest: false });
    assert_eq!(visits(&o), vec![0, 1, 2]);
}
