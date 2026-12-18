//! Tests of the helix an adaptive pocket comes down in.

use super::*;
use burin_geometry::geom::{circle, rect};

/// What an adaptive pocket coming down in a helix does wrong, in words; nothing when it is safe
/// to run and keeps off its walls and islands:
/// - everything `faults` looks for;
/// - the helix is the widest that fits where it is, measured on the shapes themselves, and the
///   toolpath comes down in it at every depth, or straight down when none fits (and in a slot so
///   tight that no point of the adaptive grid is in reach, which only the pass round the wall cuts);
/// - every cut of the helix leaves the tool's middle its radius and the allowance from every wall;
/// - every other cut does, within the toolpath's tolerance.
fn helix_faults(o: &Op) -> Vec<String> {
    let (d, clear) = (o.tool.dia, o.tool.dia / 2.0 + o.allowance);
    let (moves, mut out) = made_and_checked(o, M, &SHEET, None);
    let field = pocket_field(o);
    let (middle, r) = adaptive_helix(&field, &o.paths, d / 2.0, clear);
    let room = o.paths.iter().map(|s| distance_to_path(middle, s)).fold(f64::MAX, f64::min) - clear;
    if !burin_geometry::geom::inside_even_odd(&o.paths, middle) || r > room.max(0.0) + 1e-12 || r < room.min(d / 4.0) - 1e-12 {
        out.push(format!("a helix of {r} round {middle:?}, where there is room for one of {room}"));
    }
    let in_helix = |p: [f64; 3]| (p[0] - middle[0]).hypot(p[1] - middle[1]) <= r + 1e-9;
    let mut round = 0;
    for (i, w) in moves.windows(2).enumerate() {
        let (a, b) = (w[0].p, &w[1]);
        let down = b.p[2] < a[2] - 1e-9;
        let (limit, what) = if in_helix(a) && in_helix(b.p) { (1e-9, "in the helix") } else { (toolpath_tolerance(o), "elsewhere") };
        round += usize::from(!b.rapid && down && (b.p[0] - a[0]).hypot(b.p[1] - a[1]) > 1e-9);
        let short = wall_shortfall(a, b, &o.paths, clear);
        if short > limit {
            out.push(format!("move {}: the cut {what} from {a:?} to {:?} is {short} nearer a wall than it may be", i + 1, b.p));
        }
    }
    let depths = depths(o).len();
    let helix = r > field.cell && !adaptive_paths(&field, walls_of(o), d / 2.0, clear, step_of(o), o.climb, Some((middle, r))).is_empty();
    if helix && round < 12 * depths {
        out.push(format!("{round} moves down round a helix of {r}, at {depths} depths"));
    }
    if !helix && (round > 0 || plunges(&moves) < depths) {
        out.push(format!("no helix, yet {round} moves go down sideways and {} straight", plunges(&moves)));
    }
    out
}

/// A slot 12 long and `wide` across, level, with a nick `nick` deep under one end that the tool
/// can't enter. The grid of a pocket starts from the lowest point of its shapes, so the nick
/// moves the slot against the grid: a twelfth of the tool's size is one cell of the adaptive grid.
fn nicked_slot(wide: f64, nick: f64) -> Vec<P> {
    let (x0, x1, y0, y1) = (14.0, 26.0, 20.0 - wide / 2.0, 20.0 + wide / 2.0);
    if nick <= 0.0 {
        return vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
    }
    vec![[x0, y0], [x0 + 1.0, y0], [x0 + 1.0, y0 - nick], [x0 + 1.3, y0 - nick], [x0 + 1.3, y0], [x1, y0], [x1, y1], [x0, y1]]
}

/// The same slot with no nick, turned about its middle.
fn turned_slot(wide: f64, angle: f64) -> Vec<P> {
    let (s, c) = angle.sin_cos();
    nicked_slot(wide, 0.0)
        .iter()
        .map(|p| [20.0 + (p[0] - 20.0) * c - (p[1] - 20.0) * s, 20.0 + (p[0] - 20.0) * s + (p[1] - 20.0) * c])
        .collect()
}

#[test]
fn adaptive_clearing_comes_down_in_a_helix_with_ramping_on() {
    let mut o = op(OpKind::Pocket, vec![Path::closed(rect([5.0, 5.0], 3.0, 2.0, 0.0))]);
    o.tool.dia = 0.25;
    o.adaptive = true;
    o.ramp = true;
    o.ramp_kind = RampKind::Spiral;
    let moves = generate(&o, M, &SHEET, None).unwrap().to_vec();
    // The first cut into the material, at each depth, goes down sideways round the helix.
    let downs: Vec<&[Move]> = moves.windows(2).filter(|w| !w[1].rapid && w[1].p[2] < w[0].p[2] - 1e-9 && w[1].p[2] < -1e-9).collect();
    let first = downs.first().unwrap();
    assert!((first[1].p[0] - first[0].p[0]).hypot(first[1].p[1] - first[0].p[1]) > 1e-6, "not a straight plunge");
    let sideways = downs.iter().filter(|w| (w[1].p[0] - w[0].p[0]).hypot(w[1].p[1] - w[0].p[1]) > 1e-6).count();
    assert!(sideways >= 48, "{sideways}");
}

/// Tight round its deepest point, a pocket's helix down is smaller than half the cutter's
/// radius, and with no room at all the tool comes straight down.
#[test]
fn an_adaptive_pocket_comes_down_in_a_smaller_helix_where_it_is_tight() {
    let mut o = op(OpKind::Pocket, vec![Path::closed(rect([5.0, 5.0], 3.0, 0.3, 0.0))]);
    (o.adaptive, o.ramp, o.tool.pass_depth, o.cut_depth) = (true, true, 10.0, 0.25);
    // 0.15 from each wall at the most, the cutter's middle 0.125 from them: 0.025 of room.
    let (middle, helix) = adaptive_helix(&pocket_field(&o), &o.paths, 0.125, 0.125);
    assert!((helix - 0.025).abs() < 1e-6 && (middle[1] - 5.0).abs() < 1e-6, "{helix} round {middle:?}");
    let moves = safe(&o);
    let down: Vec<[f64; 3]> = cuts(&moves).into_iter().take_while(|p| p[2] > -0.25 + 1e-9).collect();
    assert!(down.len() >= 12, "down round a helix: {} moves", down.len());
    assert!(
        down.windows(2).all(|w| w[1][2] < w[0][2] && (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]) > 1e-6),
        "going down sideways all the way"
    );
    let (lo, hi) = down.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p[1]), hi.max(p[1])));
    assert!((hi - lo - 2.0 * helix).abs() < 1e-3, "a circle of that radius: {} across", hi - lo);
    // A slot just the tool's width: no helix, a plunge.
    o.paths = vec![Path::closed(rect([5.0, 5.0], 3.0, 0.2505, 0.0))];
    assert!(adaptive_helix(&pocket_field(&o), &o.paths, 0.125, 0.125).1 < pocket_field(&o).cell);
    let moves = safe(&o);
    assert_eq!(plunges(&moves), 1, "straight down, once");
}

/// The helix down must leave the cutter clear of the walls like every other cut.
#[test]
fn an_adaptive_pocket_helix_stays_clear_of_the_walls() {
    let mut o = op(OpKind::Pocket, vec![Path::closed(rect([5.0, 5.0], 3.0, 0.3, 0.0))]);
    (o.adaptive, o.ramp, o.tool.pass_depth, o.cut_depth) = (true, true, 10.0, 0.25);
    for p in cuts(&safe(&o)).iter().filter(|p| p[2] < 0.0) {
        assert!((p[1] - 5.0).abs() <= 0.025 + 1e-3 && (p[0] - 5.0).abs() <= 1.375 + 1e-3, "{p:?} is nearer a wall than the tool's radius");
    }
}

/// Slots from just wider than the tool to wide enough for the whole helix, level and turned,
/// wherever they lie on the grid, in inches and in millimetres, with and without an allowance:
/// the helix down is on the slot's middle line and as wide as the slot leaves room for, and no
/// cut of it comes nearer a wall than the tool's radius and the allowance.
#[test]
fn an_adaptive_pocket_helix_fits_slots_of_any_width_anywhere_on_the_grid() {
    let mut off_the_middle = 0.0f64;
    for metric in [false, true] {
        for (wide, leave) in [(1.03, 0.0), (1.08, 0.0), (1.2, 0.0), (1.45, 0.0), (1.7, 0.0), (1.1, 0.04), (1.3, 0.05)] {
            for part in [0.0, 0.3, 0.55, 0.8] {
                let level = helix_pocket(metric, leave, &[nicked_slot(wide, part / 12.0)]);
                let found = helix_faults(&level);
                assert!(found.is_empty(), "metric {metric}, {wide} wide, leaving {leave}, nick {part}: {}", found[0]);
                // On the middle line, with the room there is across the slot; over the nick there
                // is a little more, when the helix happens to be there.
                let d = level.tool.dia;
                let field = pocket_field(&level);
                let (middle, r) = adaptive_helix(&field, &level.paths, d / 2.0, d / 2.0 + leave * d);
                let fits = ((wide - 1.0) / 2.0 - leave).min(0.25) * d;
                let over_the_nick = part > 0.0 && (middle[0] - 15.15 * d).abs() < 0.5 * d;
                assert!(r > fits - 1e-5 * d, "metric {metric}, {wide} wide, nick {part}: a helix of {r}, {fits} fits");
                assert!(over_the_nick || r < fits + 1e-9 * d, "metric {metric}, {wide} wide, nick {part}: a helix of {r}, {fits} fits");
                assert!(over_the_nick || fits >= 0.25 * d || (middle[1] - 20.0 * d).abs() < 1e-5 * d, "{middle:?} is off the middle line");
                // Where the grid alone would have put it.
                if let Some((grid, _)) =
                    adaptive_paths(&field, walls_of(&level), d / 2.0, d / 2.0 + leave * d, step_of(&level), true, None).first()
                {
                    off_the_middle = off_the_middle.max((grid[0][1] - 20.0 * d).abs() / d);
                }
            }
            for angle in [0.4, 1.1] {
                let found = helix_faults(&helix_pocket(metric, leave, &[turned_slot(wide, angle)]));
                assert!(found.is_empty(), "metric {metric}, {wide} wide, leaving {leave}, turned {angle}: {}", found[0]);
            }
        }
    }
    // The slots tried do lie off the grid: its deepest point is up to half a cell from the middle.
    assert!(off_the_middle > 0.03, "the grid's deepest point is {off_the_middle} of the tool's size off the middle at most");
}

/// The same round an island: a channel of one width all round a rectangle and round a circle.
#[test]
fn an_adaptive_pocket_helix_stays_clear_of_an_island() {
    for metric in [false, true] {
        for (wide, leave) in [(1.08, 0.0), (1.2, 0.0), (1.6, 0.0), (1.3, 0.05)] {
            for part in [0.0, 0.4] {
                let grow = part / 12.0;
                let boxed = [rect([20.0, 20.0], 8.0 + grow, 6.0, 0.0), rect([20.0, 20.0], 8.0 + grow - 2.0 * wide, 6.0 - 2.0 * wide, 0.0)];
                let ring = [circle([20.0, 20.0], 3.0 + grow), circle([20.0, 20.0], 3.0 + grow - wide)];
                for (name, shapes) in [("a rectangle", boxed), ("a circle", ring)] {
                    let found = helix_faults(&helix_pocket(metric, leave, &shapes));
                    assert!(found.is_empty(), "metric {metric}, {wide} round {name}, leaving {leave}, grown {part}: {}", found[0]);
                }
            }
        }
    }
}
