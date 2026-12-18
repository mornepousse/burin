//! Tests of raster pockets: the rows, their joins, their outline pass.

use super::*;
use burin_geometry::geom::rect;

#[test]
fn raster_rows_ramp_in_when_asked_and_plunge_otherwise() {
    let mut o = op(OpKind::Pocket, vec![Path::closed(rect([5.0, 5.0], 3.0, 2.0, 0.0))]);
    o.raster = true;
    o.profile_pass = ProfilePass::None;
    let plain = generate(&o, M, &SHEET, None).unwrap();
    assert!(plunges(&plain) > 0);
    o.ramp = true;
    o.ramp_distance = 0.5;
    let ramped = generate(&o, M, &SHEET, None).unwrap();
    assert_eq!(plunges(&ramped), 0, "every depth comes down a slope");
    let lowest = |m: &[Move]| m.iter().map(|m| m.p[2]).fold(0.0, f64::min);
    assert!((lowest(&ramped) - lowest(&plain)).abs() < 1e-9);
    // The slope is no steeper than its length allows: one pass depth over half an inch.
    let mut deepest = 0.0f64;
    for w in ramped.windows(2).filter(|w| !w[1].rapid) {
        if w[1].p[2] < deepest - 1e-9 {
            let run = (w[1].p[0] - w[0].p[0]).hypot(w[1].p[1] - w[0].p[1]);
            assert!(run >= 0.5 - 1e-9, "a ramp {run} long");
        }
        deepest = deepest.min(w[1].p[2]);
    }
}

/// The second raster (`_pkpdDo2ndRaster`) cuts the rows again across the first, at the angle
/// plus 90 degrees, after them, at every depth.
#[test]
fn a_second_raster_crosses_the_first() {
    let shape = Path::closed(rect([5.0, 5.0], 3.0, 2.0, 0.0));
    let mut o = op(OpKind::Pocket, vec![shape.clone()]);
    o.raster = true;
    o.raster_angle = 0.0;
    o.profile_pass = ProfilePass::None;
    let once = generate(&o, M, &SHEET, None).unwrap();
    o.raster_second = true;
    let twice = generate(&o, M, &SHEET, None).unwrap();
    let long = |m: &[Move], along_x: bool| {
        m.windows(2)
            .filter(|w| {
                !w[1].rapid && w[1].p[2] < 0.0 && {
                    let (dx, dy) = ((w[1].p[0] - w[0].p[0]).abs(), (w[1].p[1] - w[0].p[1]).abs());
                    if along_x {
                        dx > 1.0 && dy < 1e-9
                    } else {
                        dy > 1.0 && dx < 1e-9
                    }
                }
            })
            .count()
    };
    assert_eq!(long(&once, false), 0, "one raster: rows along X only");
    assert!(long(&twice, false) >= 4, "the second raster runs along Y");
    assert_eq!(long(&twice, true), long(&once, true), "the first rows are unchanged");
    // Each depth: rows along X, then along Y.
    let z = twice.iter().filter(|m| !m.rapid).map(|m| m.p[2]).fold(0.0, f64::min);
    let at: Vec<&Move> = twice.iter().filter(|m| !m.rapid && (m.p[2] - z).abs() < 1e-9).collect();
    let last_x = at.windows(2).rposition(|w| (w[1].p[0] - w[0].p[0]).abs() > 1.0 && (w[1].p[1] - w[0].p[1]).abs() < 1e-9).unwrap();
    let first_y = at.windows(2).position(|w| (w[1].p[1] - w[0].p[1]).abs() > 1.0 && (w[1].p[0] - w[0].p[0]).abs() < 1e-9).unwrap();
    assert!(last_x < first_y, "the rows across come after the first rows");
    let r = o.tool.dia / 2.0;
    let over = |m: &[Move]| {
        m.iter()
            .filter(|m| !m.rapid && m.p[2] < 0.0)
            .map(|m| ((m.p[0] - 5.0).abs() - (1.5 - r)).max((m.p[1] - 5.0).abs() - (1.0 - r)))
            .fold(f64::MIN, f64::max)
    };
    assert!(over(&twice) <= over(&once).max(0.0) + 1e-6, "no closer to the wall than the first rows go");
}

#[test]
fn pocket_raster_at_an_angle_stays_in_the_shape() {
    let mut o = op(OpKind::Pocket, vec![Path::closed(rect([5.0, 5.0], 3.0, 3.0, 0.0))]);
    o.raster = true;
    o.raster_angle = 45.0;
    o.profile_pass = ProfilePass::None;
    let cut = cuts(&generate(&o, M, &SHEET, None).unwrap());
    assert!(cut.iter().filter(|p| p[2] < 0.0).all(|p| (p[0] - 5.0).abs() < 1.38 && (p[1] - 5.0).abs() < 1.38));
    let near_middle = cut.windows(2).any(|w| {
        w[0][2] < 0.0 && w[1][2] < 0.0 && burin_geometry::geom::dist2_seg([5.0, 5.0], [w[0][0], w[0][1]], [w[1][0], w[1][1]]) < 0.04
    });
    assert!(near_middle, "a raster row crosses the middle");
}

/// Going on to the next raster row without lifting is a join, as in the saved jobs:
/// at cutting speed, at one depth, between two cuts.
#[test]
fn raster_rows_are_linked_by_joins() {
    let mut o = op(OpKind::Pocket, vec![Path::closed(rect([5.0, 5.0], 3.0, 3.0, 0.0))]);
    o.raster = true;
    o.profile_pass = ProfilePass::None;
    let m = generate(&o, M, &SHEET, None).unwrap();
    let joins: Vec<usize> = (1..m.len()).filter(|&i| m[i].join).collect();
    assert!(joins.len() >= 3, "{} joins", joins.len());
    for i in joins {
        assert!(!m[i].rapid && (m[i].p[2] - m[i - 1].p[2]).abs() < 1e-9, "across at one depth");
        assert_eq!(move_kind(m[i - 1].p, &m[i]), MoveKind::Join);
    }
    // Without them a fast move takes their place, or a cut: nothing else is marked.
    let plain = generate(&op(OpKind::Profile, vec![Path::closed(rect([5.0, 5.0], 3.0, 3.0, 0.0))]), M, &SHEET, None).unwrap();
    assert!(plain.iter().all(|m| !m.join));
}

/// Raster rows go on to the next one along the pocket's edge,
/// however far that is, never coming closer to a wall than the tool's radius.
/// In a U, each prong is cleared on its own, so the rows lift once per depth, into the second prong.
#[test]
fn raster_rows_follow_the_edge_to_the_next_row() {
    let u = vec![[0.0, 0.0], [6.0, 0.0], [6.0, 5.0], [4.0, 5.0], [4.0, 1.5], [2.0, 1.5], [2.0, 5.0], [0.0, 5.0]];
    let mut o = op(OpKind::Pocket, vec![Path::closed(u.clone())]);
    o.raster = true;
    o.raster_angle = 0.0;
    o.profile_pass = ProfilePass::None;
    let m = generate(&o, M, &SHEET, None).unwrap();
    let radius = o.tool.dia / 2.0;
    let wall = |p: [f64; 3]| {
        (0..u.len())
            .map(|i| {
                let (a, b) = (u[i], u[(i + 1) % u.len()]);
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                (a[0] + dx * t - p[0]).hypot(a[1] + dy * t - p[1])
            })
            .fold(f64::MAX, f64::min)
    };
    let mut joins = 0;
    for i in 1..m.len() {
        if m[i].join {
            joins += 1;
            for k in 0..=10 {
                let t = k as f64 / 10.0;
                let q = [m[i - 1].p[0] + (m[i].p[0] - m[i - 1].p[0]) * t, m[i - 1].p[1] + (m[i].p[1] - m[i - 1].p[1]) * t, 0.0];
                assert!(wall(q) >= radius - 0.02, "a link comes {} from a wall at {q:?}", wall(q));
            }
        }
    }
    let rows = (5.0 / (o.tool.dia * o.tool.stepover)).floor() as usize;
    let lifts = m.windows(2).filter(|w| w[1].rapid && w[1].p[2] > w[0].p[2] + 1e-9).count();
    assert!(joins >= rows, "{joins} links for about {rows} rows");
    let mut levels: Vec<f64> = m.iter().filter(|x| !x.rapid && x.p[2] < -1e-9).map(|x| x.p[2]).collect();
    levels.sort_by(|a, b| a.total_cmp(b));
    levels.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    // Per depth: one lift into the second prong, the corner clean-up after the rows, and the way
    // down to the next depth. Row by row across both prongs it was 145.
    assert!(lifts <= 5 * levels.len(), "{lifts} lifts over {} levels", levels.len());
}

/// Raster rows end right on the outline they're clipped to, the tool's radius and the raster
/// allowance in, as the saved raster pockets' do, not up to a grid cell short or past it.
#[test]
fn raster_rows_end_exactly_on_their_outline() {
    let mut o = pocket_of(vec![Path::closed(rect([50.0, 50.0], 40.0, 30.0, 0.0))], 3.175, 0.88);
    o.raster = true;
    o.profile_pass = ProfilePass::Last;
    o.raster_allowance = 0.56;
    let moves = generate(&o, M, &SHEET, None).unwrap();
    let clear = 3.175 / 2.0 + 0.56;
    let (left, right) = (30.0 + clear, 70.0 - clear);
    // Every end of a row across (a cut along x at depth) on the left or right of the clipped box.
    let mut ends = 0;
    // (The last pass round the wall, the tool's radius in, isn't a row.)
    let wall = |y: f64| (y - (35.0 + 3.175 / 2.0)).abs() < 1e-6 || (y - (65.0 - 3.175 / 2.0)).abs() < 1e-6;
    for w in moves.windows(2).filter(|w| {
        !w[1].rapid && (w[0].p[1] - w[1].p[1]).abs() < 1e-9 && !wall(w[0].p[1]) && (w[1].p[0] - w[0].p[0]).abs() > 5.0 && w[1].p[2] < 0.0
    }) {
        for x in [w[0].p[0], w[1].p[0]] {
            assert!((x - left).abs() < 2e-3 || (x - right).abs() < 2e-3, "a row ends at {x:.4}, not {left:.4} or {right:.4}");
            ends += 1;
        }
    }
    assert!(ends >= 8, "{ends}");
}

#[test]
fn a_raster_pocket_goes_row_to_row_without_lifting() {
    let mut o = op(OpKind::Pocket, vec![Path::closed(rect([20.0, 20.0], 30.0, 30.0, 0.0))]);
    o.tool.pass_depth = 10.0;
    o.cut_depth = 0.25;
    o.raster = true;
    o.raster_angle = 0.0;
    o.profile_pass = ProfilePass::None;
    let moves = generate(&o, M, &SHEET, None).unwrap();
    let cut_rows: Vec<&Move> = moves.iter().filter(|m| !m.rapid).collect();
    let first_cut = moves.iter().position(|m| !m.rapid).unwrap();
    let first_lift = moves[first_cut..].iter().position(|m| m.rapid).unwrap() + first_cut;
    // Every row on the way, in one go down.
    let ys: std::collections::BTreeSet<i64> = moves[first_cut..first_lift].iter().map(|m| (m.p[1] * 1000.0).round() as i64).collect();
    assert!(ys.len() > 10, "{} rows before lifting, of {} cuts", ys.len(), cut_rows.len());
    // Nothing cut is closer to the wall than the tool's radius.
    let r = o.tool.dia / 2.0;
    assert!(moves[first_cut..first_lift]
        .iter()
        .all(|m| m.p[0] >= 5.0 + r - 0.05 && m.p[0] <= 35.0 - r + 0.05 && m.p[1] >= 5.0 + r - 0.05 && m.p[1] <= 35.0 - r + 0.05));
}

#[test]
fn pocket_rows_cover_the_box_from_below_its_corner() {
    let rows = pocket_rows([0.0, 0.0], [30.0, 40.0], 0.0, 2.0);
    // Half the diagonal is 25, and they reach 5% past that all round.
    let reach = 25.0 * 1.05;
    // Half a step in: the middle of the first band.
    assert!((rows[0].0[0] - (15.0 - reach)).abs() < 1e-9 && (rows[0].0[1] - (20.0 - reach + 1.0)).abs() < 1e-9);
    assert_eq!(rows[0].1, [1.0, 0.0]);
    assert_eq!(rows.len(), 27);
    assert!((rows[1].0[1] - rows[0].0[1] - 2.0).abs() < 1e-9);
    assert!(rows.last().unwrap().0[1] >= 40.0, "up past the top");
}

#[test]
fn raster_rows_stop_short_of_the_outline_pass_by_the_allowance() {
    let extent = |allowance: f64, pass: ProfilePass| {
        let mut o = op(OpKind::Pocket, vec![Path::closed(rect([20.0, 20.0], 30.0, 30.0, 0.0))]);
        o.tool.pass_depth = 10.0;
        o.cut_depth = 0.25;
        o.raster = true;
        o.raster_angle = 0.0;
        o.profile_pass = pass;
        o.raster_allowance = allowance;
        let moves = generate(&o, M, &SHEET, None).unwrap();
        // The first cut along a row, before any outline.
        let w =
            moves.windows(2).find(|w| !w[1].rapid && (w[1].p[0] - w[0].p[0]).abs() > 1.0 && (w[1].p[1] - w[0].p[1]).abs() < 1e-9).unwrap();
        w[0].p[0].min(w[1].p[0])
    };
    let none = extent(0.0, ProfilePass::None);
    assert!((extent(1.0, ProfilePass::Last) - none - 1.0).abs() < 0.1, "stops 1 further in");
    assert!((extent(1.0, ProfilePass::None) - none).abs() < 1e-6, "with no outline to finish, it goes to the wall");
}

#[test]
fn a_raster_pocket_lifts_rather_than_cross_an_island() {
    let mut o =
        op(OpKind::Pocket, vec![Path::closed(rect([20.0, 20.0], 30.0, 30.0, 0.0)), Path::closed(rect([20.0, 20.0], 10.0, 10.0, 0.0))]);
    o.tool.pass_depth = 10.0;
    o.cut_depth = 0.25;
    o.raster = true;
    o.raster_angle = 0.0;
    o.profile_pass = ProfilePass::None;
    let moves = generate(&o, M, &SHEET, None).unwrap();
    let r = o.tool.dia / 2.0;
    let in_island = |p: [f64; 3]| (p[0] - 20.0).abs() < 5.0 + r - 0.05 && (p[1] - 20.0).abs() < 5.0 + r - 0.05;
    for w in moves.windows(2).filter(|w| !w[1].rapid && w[1].p[2] < 0.0) {
        for k in 0..=20 {
            let t = k as f64 / 20.0;
            let q = [w[0].p[0] + (w[1].p[0] - w[0].p[0]) * t, w[0].p[1] + (w[1].p[1] - w[0].p[1]) * t, 0.0];
            assert!(!in_island(q), "{:?} to {:?}", w[0].p, w[1].p);
        }
    }
}

/// A stray open line among a raster pocket's shapes: the rows still stop the tool's radius
/// short of the walls, and reach both sides of the pocket.
#[test]
fn a_raster_pocket_with_an_open_line_among_its_shapes_keeps_off_the_walls() {
    let shapes = vec![Path::closed(rect([5.0, 5.0], 4.0, 2.0, 0.0)), Path::open(vec![[1.0, 9.0], [2.0, 9.5]])];
    let mut o = op(OpKind::Pocket, shapes);
    (o.raster, o.tool.pass_depth) = (true, 10.0);
    let cut = cuts(&safe(&o));
    let inside: Vec<&[f64; 3]> = cut.iter().filter(|p| p[2] < 0.0).collect();
    assert!(inside.iter().all(|p| (p[0] - 5.0).abs() <= 1.875 + 0.01 && (p[1] - 5.0).abs() <= 0.875 + 0.01), "within the walls");
    assert!(inside.iter().any(|p| p[0] < 3.2) && inside.iter().any(|p| p[0] > 6.8), "from side to side");
    assert!(inside.iter().any(|p| p[1] < 4.2) && inside.iter().any(|p| p[1] > 5.8), "from bottom to top");
}
