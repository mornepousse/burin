//! Tests of V-carving: depth from width, corners, wide shapes carved in passes, never through the material.

use super::*;
use burin_geometry::geom::{circle, rect};

/// A V-bit set to carve, at a wide place and with no flat depth.
fn wide_carving(paths: Vec<Path>, dia: f64, angle: f64) -> Op {
    let mut o = op(OpKind::VCarve, paths);
    (o.tool.kind, o.tool.dia, o.tool.angle, o.tool.pass_depth, o.tool.clear_step) = (ToolKind::VBit, dia, angle, 2.0, 0.794);
    o.flat_depth = 0.0;
    o
}

/// The same carving with this flat depth asked for, in material it can't reach the bottom of.
fn with_flat_depth(o: &Op, flat: f64) -> Vec<Move> {
    let mut asked = o.clone();
    asked.flat_depth = flat;
    let moves = generate(&asked, M, &THICK.with_thickness(1e6), None).unwrap();
    assert_eq!(carve_held(&asked, &moves, 1e6), None, "a depth the person asked for is nothing to tell them");
    assert_eq!(
        carve_below_point(&asked, &moves).is_some(),
        flat > asked.tool.dia / 2.0 / (asked.tool.angle.to_radians() / 2.0).tan() + 1e-6
    );
    moves
}

/// A V-bit carving a round hole wider than it, in passes, as in the person's saved test job
/// (a 3.8 mm hole, a 60 degree 3.175 mm V-bit, 2 mm passes, clearing stepover 0.794): rings at
/// 2, 4 and 6 mm from the edge ring inwards, then a plunge in the middle to 3.8 / tan 30.
#[test]
fn a_vbit_carves_a_wide_hole_in_passes_then_plunges_in_its_middle() {
    let mut o = op(OpKind::VCarve, vec![Path::closed(circle([10.0, 10.0], 3.8))]);
    o.tool.kind = ToolKind::VBit;
    o.tool.dia = 3.175;
    o.tool.angle = 60.0;
    o.tool.pass_depth = 2.0;
    o.tool.clear_step = 0.794;
    o.flat_depth = 0.0;
    let moves = generate(&o, M, &THICK, None).unwrap();
    let cuts: Vec<[f64; 3]> = moves.iter().filter(|m| !m.rapid && m.p[2] < 0.0).map(|m| m.p).collect();
    let r = |p: &[f64; 3]| (p[0] - 10.0).hypot(p[1] - 10.0);
    let at = |z: f64| cuts.iter().filter(|p| (p[2] + z).abs() < 1e-6).map(r).collect::<Vec<f64>>();
    let outer = |z: f64| at(z).into_iter().fold(0.0, f64::max);
    let half = 30f64.to_radians().tan();
    for z in [2.0, 4.0, 6.0] {
        assert!((outer(z) - (3.8 - z * half)).abs() < 0.1, "the edge ring at {z} mm: {}", outer(z));
    }
    // Inside the first pass's edge ring, rings a clearing step apart.
    let first = at(2.0);
    assert!(first.iter().any(|r| (r - (3.8 - 2.0 * half - 0.794)).abs() < 0.1), "a ring one step in");
    let deepest = cuts.iter().map(|p| p[2]).fold(0.0, f64::min);
    assert!((deepest + 3.8 / half).abs() < 0.15, "the plunge: {deepest}");
    let last = cuts.last().unwrap();
    assert!(r(last) < 0.1, "in the middle");
    // That is deeper than the 2.75 mm of the bit's cone, which is no limit: it is told of, and
    // the depth the program tells of is the depth cut, to the grid's fineness.
    let (depth, cone) = carve_below_point(&o, &moves).expect("deeper than the cone");
    assert!((depth + deepest).abs() < 1e-9 && (cone - 3.175 / 2.0 / half).abs() < 1e-9, "{depth} deep, a cone {cone} high");
    assert_eq!(carve_held(&o, &moves, THICK.thickness()), None, "the material didn't hold it back");
    assert!((deepest_cut(&o) + deepest).abs() < 0.05, "{} told, {deepest} cut", deepest_cut(&o));
}

/// In thin material the carving stops at its bottom, the wide parts cut flat there as with a
/// flat depth; a start depth leaves that much less to carve.
#[test]
fn a_v_carve_never_goes_through_the_material() {
    let o = wide_carving(vec![Path::closed(rect([15.0, 15.0], 10.0, 10.0, 0.0))], 12.0, 60.0);
    let thin = THICK.with_thickness(6.0);
    // Left alone it would go 5 / tan 30 = 8.66 deep.
    assert!((deepest_move(&generate(&o, M, &THICK, None).unwrap()) - 5.0 / 30f64.to_radians().tan()).abs() < 0.3);
    let moves = generate(&o, M, &thin, None).unwrap();
    assert!((deepest_move(&moves) - 6.0).abs() < 1e-9, "{}", deepest_move(&moves));
    assert_eq!((carve_held(&o, &moves, 6.0), carve_limit(&o, 6.0)), (Some(6.0), (6.0, CarveStop::Material)));
    assert!((carve_depth(&o, 6.0) - 6.0).abs() < 1e-9);
    assert!(moves == with_flat_depth(&o, 6.0), "cut as with that flat depth");
    // Into every corner still, up the slope.
    for c in [[10.0, 10.0], [20.0, 10.0], [20.0, 20.0], [10.0, 20.0]] {
        let near = cuts(&moves).iter().map(|p| (p[0] - c[0]).hypot(p[1] - c[1])).fold(f64::MAX, f64::min);
        assert!(near < 0.6, "into the corner {c:?}: {near}");
    }
    let mut lower = o.clone();
    lower.start_depth = 2.0;
    let moves = generate(&lower, M, &thin, None).unwrap();
    assert!((deepest_move(&moves) - 6.0).abs() < 1e-9, "from 2 down: {}", deepest_move(&moves));
    assert_eq!(carve_held(&lower, &moves, 6.0), Some(4.0));
    assert!(moves == with_flat_depth(&lower, 4.0), "cut as with a flat 4 below the start");
    // A flat depth asked for below the bottom is held there too, and said.
    let mut asked = o.clone();
    asked.flat_depth = 7.0;
    let moves = generate(&asked, M, &thin, None).unwrap();
    assert!((deepest_move(&moves) - 6.0).abs() < 1e-9);
    assert_eq!(carve_held(&asked, &moves, 6.0), Some(6.0));
    // Started below the bottom, there is nothing left to carve into.
    lower.start_depth = 7.0;
    assert!(generate(&lower, M, &thin, None).map_or(0.0, |m| deepest_move(&m)) <= 7.0 + 1e-9);
}

/// Shapes too narrow to reach the bottom are carved as they always were:
/// the same moves in thin material as in thick, as deep as their width asks.
#[test]
fn a_narrow_v_carve_is_left_as_it_was() {
    let shapes = vec![Path::closed(rect([15.0, 15.0], 4.0, 12.0, 0.0)), Path::closed(circle([30.0, 15.0], 3.0))];
    let o = wide_carving(shapes, 12.0, 60.0);
    let moves = generate(&o, M, &THICK.with_thickness(6.0), None).unwrap();
    assert!(moves == generate(&o, M, &THICK.with_thickness(1e6), None).unwrap());
    let deepest = deepest_move(&moves);
    assert!((deepest - 3.0 / 30f64.to_radians().tan()).abs() < 0.3, "{deepest}");
    assert_eq!(carve_held(&o, &moves, 6.0), None);
    assert!((deepest_cut(&o) - deepest).abs() < 0.3, "the depth told of: {}", deepest_cut(&o));
}

/// The same in inches: a half inch 90 degree bit in a shape 1.2 wide goes 0.6 deep, past the
/// quarter inch of its cone, in material thick enough; material half an inch thick stops it
/// there, and less under a start depth.
#[test]
fn a_v_carve_in_inches_keeps_to_its_material() {
    let mut o = op(OpKind::VCarve, vec![Path::closed(rect([5.0, 5.0], 2.0, 1.2, 0.0))]);
    o.tool = tool_near(ToolKind::VBit, 0.5, false);
    o.tool.angle = 90.0;
    o.flat_depth = 0.0;
    assert!(!o.tool.metric);
    let thick = J.with_thickness(0.75);
    let moves = generate(&o, M, &thick, None).unwrap();
    assert!((deepest_move(&moves) - 0.6).abs() < 0.01, "{}", deepest_move(&moves));
    assert_eq!(carve_held(&o, &moves, 0.75), None);
    assert!(carve_below_point(&o, &moves).is_some_and(|(_, cone)| (cone - 0.25).abs() < 1e-9));
    let moves = generate(&o, M, &SHEET, None).unwrap();
    assert!((deepest_move(&moves) - 0.5).abs() < 1e-9, "{}", deepest_move(&moves));
    assert_eq!(carve_held(&o, &moves, 0.5), Some(0.5));
    assert!((deepest_cut_in(&o, 0.5) - 0.5).abs() < 1e-9 && deepest_cut(&o) > 0.55);
    let mut asked = o.clone();
    asked.flat_depth = 0.5;
    assert!(moves == generate(&asked, M, &thick, None).unwrap(), "cut as with that flat depth");
    o.start_depth = 0.1;
    let moves = generate(&o, M, &SHEET, None).unwrap();
    assert!((deepest_move(&moves) - 0.5).abs() < 1e-9, "from 0.1 down: {}", deepest_move(&moves));
    assert_eq!(carve_held(&o, &moves, 0.5), Some(0.4));
}

/// With a clearing tool for the flats, a flat depth below the bottom of the material is held
/// at the bottom: the V-bit cuts what it would with that flat depth.
#[test]
fn a_v_carve_with_a_clearing_tool_never_goes_through_the_material() {
    let outer = Path::closed(rect([50.0, 50.0], 40.0, 30.0, 0.0));
    let hole = Path::closed(rect([50.0, 50.0], 10.0, 8.0, 0.0));
    let mut o = wide_carving(vec![outer, hole], 22.0, 90.0);
    (o.tool.stepover, o.tool.pass_depth, o.tool.clear_step) = (0.04, 1.0, 0.0);
    o.flat_depth = 5.0;
    let mut clear = o.tool.clone();
    (clear.kind, clear.angle, clear.dia) = (ToolKind::EndMill, 0.0, 3.175);
    o.clearance_tool = Some(clear);
    let moves = generate(&o, M, &THICK.with_thickness(3.0), None).unwrap();
    assert!((deepest_move(&moves) - 3.0).abs() < 1e-9, "{}", deepest_move(&moves));
    assert_eq!(carve_held(&o, &moves, 3.0), Some(3.0));
    assert!(moves == with_flat_depth(&o, 3.0), "cut as with that flat depth");
}

/// An end mill in a V-Carve toolpath stops at the bottom of the material too.
#[test]
fn a_v_carve_with_an_end_mill_never_goes_through_the_material() {
    let mut o = op(OpKind::VCarve, vec![Path::closed(rect([5.0, 5.0], 2.0, 1.0, 0.0))]);
    o.flat_depth = 0.8;
    let moves = generate(&o, M, &SHEET, None).unwrap();
    assert!((deepest_move(&moves) - 0.5).abs() < 1e-9, "{}", deepest_move(&moves));
    assert_eq!(carve_held(&o, &moves, 0.5), Some(0.5));
    assert!((carve_depth(&o, 0.5) - 0.5).abs() < 1e-9 && (deepest_cut(&o) - 0.8).abs() < 1e-9);
}

/// A ball nose carves no deeper than its radius (the ball-nose profile): a shape wider than it is cleared at that depth by rings its stepover apart,
/// and its corners are carved up the ball's curve, as in the person's saved job (2 mm ball,
/// stepover 0.2: rings 0.2 apart at 1.0 mm).
#[test]
fn a_ball_nose_carves_down_to_its_radius_and_clears_the_rest_there() {
    let mut o = op(OpKind::VCarve, vec![Path::closed(rect([15.0, 15.0], 6.0, 6.0, 0.0))]);
    o.tool.kind = ToolKind::BallNose;
    o.tool.dia = 2.0;
    o.tool.angle = 0.0;
    o.tool.stepover = 0.1;
    o.tool.clear_step = 0.4;
    o.tool.pass_depth = 1.5;
    o.flat_depth = 0.0;
    let cuts: Vec<[f64; 3]> = generate(&o, M, &THICK, None).unwrap().iter().filter(|m| !m.rapid && m.p[2] < 0.0).map(|m| m.p).collect();
    let deepest = cuts.iter().map(|p| p[2]).fold(0.0, f64::min);
    assert!((deepest + 1.0).abs() < 1e-6, "no deeper than the ball: {deepest}");
    assert_eq!(carve_limit(&o, THICK.thickness()), (1.0, CarveStop::Ball));
    // Rings 0.2 apart at the full depth: a square ring a step inside the first.
    let ring = |inset: f64| {
        cuts.iter().any(|p| (p[2] + 1.0).abs() < 1e-6 && ((p[0] - 15.0).abs().max((p[1] - 15.0).abs()) - (3.0 - inset)).abs() < 0.05)
    };
    assert!(ring(1.0) && ring(1.2) && ring(1.4), "rings at 1.0, 1.2, 1.4 in");
    // Into the corners, coming up the ball's curve.
    let corner = cuts.iter().map(|p| (p[0] - 12.0).hypot(p[1] - 12.0)).fold(f64::MAX, f64::min);
    assert!(corner < 0.6, "into the corner: {corner}");
}

/// The middle line of a square is its two diagonals: a V-bit goes deepest in the middle and
/// into every corner, coming up as the corner closes in.
#[test]
fn a_vbit_follows_the_middle_line_into_every_corner() {
    let mut o = op(OpKind::VCarve, vec![Path::closed(rect([15.0, 15.0], 10.0, 10.0, 0.0))]);
    o.tool.kind = ToolKind::VBit;
    o.tool.dia = 12.0;
    o.tool.angle = 60.0;
    o.tool.pass_depth = 20.0;
    o.flat_depth = 0.0;
    let cuts: Vec<[f64; 3]> = generate(&o, M, &SHEET, None).unwrap().iter().filter(|m| !m.rapid && m.p[2] < 0.0).map(|m| m.p).collect();
    for c in [[10.0, 10.0], [20.0, 10.0], [20.0, 20.0], [10.0, 20.0]] {
        let near = cuts.iter().map(|p| (p[0] - c[0]).hypot(p[1] - c[1])).fold(f64::MAX, f64::min);
        assert!(near < 0.6, "into the corner {c:?}: {near}");
    }
    // Every cut on a diagonal, as deep as its distance from the sides allows.
    let half = 30f64.to_radians().tan();
    for p in &cuts {
        let off = ((p[0] - 15.0).abs() - (p[1] - 15.0).abs()).abs();
        assert!(off < 0.3, "on a diagonal: {p:?}");
        let inside = (p[0] - 10.0).min(20.0 - p[0]).min(p[1] - 10.0).min(20.0 - p[1]);
        assert!((-p[2] - inside / half).abs() < 0.3, "its depth: {p:?}");
    }
}

#[test]
fn vcarve_depth_follows_the_width_of_the_shape() {
    let mut o = op(OpKind::VCarve, vec![Path::closed(rect([5.0, 5.0], 0.4, 4.0, 0.0))]);
    o.tool = tool("V-Bit (90° 1.25 inch)");
    let cut = cuts(&generate(&o, M, &SHEET, None).unwrap());
    let lowest = cut.iter().map(|p| p[2]).fold(0.0, f64::min);
    // A 90 degree bit reaches half the 0.4 wide shape: 0.2 deep.
    assert!(lowest < -0.15 && lowest > -0.21, "{lowest}");
}

#[test]
fn vcarve_reaches_the_middle_of_a_thin_stroke() {
    let mut o = op(OpKind::VCarve, vec![Path::closed(rect([5.0, 5.0], 0.07, 3.0, 0.0))]);
    o.tool = tool("V-Bit (60° 0.5 inch)");
    let cut = cuts(&generate(&o, M, &SHEET, None).unwrap());
    let lowest = cut.iter().map(|p| p[2]).fold(0.0, f64::min);
    // A 60 degree bit in a 0.07 wide stroke: 0.035 / tan(30 degrees) = 0.06 deep.
    assert!(lowest < -0.045 && lowest > -0.0615, "{lowest}");
}

/// A V-carve with no flat depth goes as deep as the width of its shapes asks of the bit's
/// angle, and no deeper than the material is thick. Here a star and a 60 degree bit 12 mm wide
/// in 12 mm material: the carving goes down 11.99 mm, past the 10.39 mm of the bit's own cone,
/// which is told of and no limit; in material 8 mm thick it stops at the bottom. (The 6 mm these
/// invented toolpaths carry as a cut depth is no limit: the V-carve form has no such field, so
/// nobody asked for it.)
#[test]
fn a_v_carve_with_no_flat_depth_keeps_to_its_material() {
    let job = invented_jobs().into_iter().find(|j| j.name == "carving").unwrap();
    let o = &job.ops[0];
    assert!(o.kind == OpKind::VCarve && o.flat_depth == 0.0);
    let moves = generate(o, job.machine, &job.size, None).unwrap();
    let deepest = deepest_move(&moves);
    let cone = o.tool.dia / 2.0 / (o.tool.angle.to_radians() / 2.0).tan();
    assert!(deepest <= job.size.thickness() + 1e-6, "{deepest} deep in material {} thick", job.size.thickness());
    // To the grid's fineness: the widest place lies between the points the tool walks through.
    let told = deepest_cut_in(o, job.size.thickness());
    assert!(told >= deepest && told - deepest < 0.05 && told <= job.size.thickness(), "the depth the program tells of is {told}");
    assert_eq!(carve_held(o, &moves, job.size.thickness()), None);
    assert!(carve_below_point(o, &moves).is_some_and(|(d, c)| d == deepest && (c - cone).abs() < 1e-9), "past the cone, {cone} high");
    let thin = job.size.with_thickness(8.0);
    let moves = generate(o, job.machine, &thin, None).unwrap();
    assert!((deepest_move(&moves) - 8.0).abs() < 1e-6, "{} deep in material 8 thick", deepest_move(&moves));
    assert!((deepest_cut_in(o, 8.0) - 8.0).abs() < 1e-9);
    assert_eq!((carve_held(o, &moves, 8.0), carve_below_point(o, &moves)), (Some(8.0), None));
}

/// A ball nose stopped at a flat depth above its own radius touches the outline where the ball
/// is that wide: 0.6 in for a 2 mm ball 0.2 deep, and cuts no deeper anywhere.
#[test]
fn a_ball_nose_stopped_short_of_its_radius_keeps_to_the_flat_depth() {
    let mut o = op(OpKind::VCarve, vec![Path::closed(rect([15.0, 15.0], 6.0, 6.0, 0.0))]);
    (o.tool.kind, o.tool.dia, o.tool.angle, o.tool.stepover, o.tool.pass_depth) = (ToolKind::BallNose, 2.0, 0.0, 0.1, 1.5);
    o.flat_depth = 0.2;
    let moves = safe(&o);
    assert!((deepest_move(&moves) - 0.2).abs() < 1e-6, "{}", deepest_move(&moves));
    let at_depth: Vec<[f64; 3]> = cuts(&moves).into_iter().filter(|p| (p[2] + 0.2).abs() < 1e-6).collect();
    let inset = |p: &[f64; 3]| 3.0 - (p[0] - 15.0).abs().max((p[1] - 15.0).abs());
    let nearest = at_depth.iter().map(inset).fold(f64::MAX, f64::min);
    // sqrt(2 * 1.0 * 0.2 - 0.2 * 0.2) = 0.6
    assert!((nearest - 0.6).abs() < 0.03, "the ring nearest the outline is {nearest} in");
    assert!(at_depth.iter().any(|p| inset(p) > 2.5), "the flat is cleared to its middle");
}
