//! Tests of the smaller toolpaths: flutes, chamfers, threads, engraving, prisms, textures.

use super::*;
use burin_geometry::geom::{circle, rect};

fn flute_op(ends: FluteEnds) -> Op {
    let mut o = blank_op(OpKind::Flute, "t".into(), tool("Ball Nose (0.25 inch)"), 0.2, vec![Path::open(vec![[1.0, 5.0], [9.0, 5.0]])]);
    o.tool.pass_depth = 1.0;
    o.flute_ends = ends;
    o.flute_ramp = 50.0;
    o
}

fn chamfer_op() -> Op {
    let mut t = tool("End Mill (0.25 inch)");
    t.kind = ToolKind::VBit;
    t.angle = 90.0;
    t.dia = 1.0;
    t.pass_depth = 10.0;
    let mut o = blank_op(OpKind::Chamfer, "t".into(), t, 0.5, vec![Path::closed(rect([5.0, 5.0], 2.0, 2.0, 0.0))]);
    o.chamfer_width = 0.2;
    o
}

#[test]
fn a_flute_eases_in_and_out_and_reaches_depth_in_the_middle() {
    let cut = cuts(&generate(&flute_op(FluteEnds::Both), M, &SHEET, None).unwrap());
    let depth_near = |x: f64| cut.iter().min_by(|a, b| (a[0] - x).abs().total_cmp(&(b[0] - x).abs())).unwrap()[2];
    assert!(depth_near(1.0).abs() < 1e-9, "starts at the surface: {}", depth_near(1.0));
    assert!(depth_near(9.0).abs() < 1e-9, "ends at the surface: {}", depth_near(9.0));
    assert!((depth_near(5.0) + 0.2).abs() < 1e-9, "full depth in the middle: {}", depth_near(5.0));
    // A ramp share of 50% is a quarter of the length at each end: x = 3 is full depth.
    assert!((depth_near(2.0) + 0.1).abs() < 0.01, "halfway down the ramp: {}", depth_near(2.0));
    assert!((depth_near(3.0) + 0.2).abs() < 0.01);
}

#[test]
fn a_flute_can_ramp_at_one_end_only() {
    let start = cuts(&generate(&flute_op(FluteEnds::Start), M, &SHEET, None).unwrap());
    assert!(start.first().unwrap()[2].abs() < 1e-9, "shallow at the start");
    assert!((start.last().unwrap()[2] + 0.2).abs() < 1e-9, "full depth at the end");
    let end = cuts(&generate(&flute_op(FluteEnds::End), M, &SHEET, None).unwrap());
    assert!((end.first().unwrap()[2] + 0.2).abs() < 1e-9, "full depth at the start");
    assert!(end.last().unwrap()[2].abs() < 1e-9, "shallow at the end");
}

#[test]
fn a_deep_flute_takes_several_passes() {
    let mut o = flute_op(FluteEnds::Both);
    o.tool.pass_depth = 0.1;
    let moves = generate(&o, M, &SHEET, None).unwrap();
    let lowest_per_pass: Vec<f64> =
        moves.split(|m| m.rapid).filter(|run| !run.is_empty()).map(|run| run.iter().map(|m| m.p[2]).fold(0.0, f64::min)).collect();
    assert_eq!(lowest_per_pass.len(), 2, "{lowest_per_pass:?}");
    assert!((lowest_per_pass[0] + 0.1).abs() < 1e-9 && (lowest_per_pass[1] + 0.2).abs() < 1e-9, "{lowest_per_pass:?}");
}

#[test]
fn flute_depth_must_go_down() {
    let mut o = flute_op(FluteEnds::Both);
    o.cut_depth = 0.0;
    assert!(generate(&o, M, &SHEET, None).unwrap_err().contains("deeper"));
}

#[test]
fn a_chamfer_goes_as_deep_as_the_v_bit_needs_for_its_width() {
    let o = chamfer_op();
    // A 90 degree bit is as deep as it is wide on each side.
    assert!((chamfer_depth(&o) - 0.2).abs() < 1e-9);
    let cut = cuts(&generate(&o, M, &SHEET, None).unwrap());
    let low = cut.iter().map(|p| p[2]).fold(0.0, f64::min);
    assert!((low + 0.2).abs() < 1e-9, "{low}");
    // The tip stays on the line.
    for p in cut.iter().filter(|p| p[2] < 0.0) {
        let on_side = ((p[0] - 5.0).abs() - 1.0).abs() < 1e-6 || ((p[1] - 5.0).abs() - 1.0).abs() < 1e-6;
        assert!(on_side, "{p:?}");
    }
    let mut sixty = chamfer_op();
    sixty.tool.angle = 60.0;
    assert!((chamfer_depth(&sixty) - 0.2 / (30.0_f64).to_radians().tan()).abs() < 1e-9);
}

#[test]
fn a_chamfer_refuses_what_it_cannot_cut() {
    let mut flat = chamfer_op();
    flat.tool.kind = ToolKind::EndMill;
    assert!(generate(&flat, M, &SHEET, None).unwrap_err().contains("V-bit"));
    let mut wide = chamfer_op();
    wide.chamfer_width = 0.6;
    assert!(generate(&wide, M, &SHEET, None).unwrap_err().contains("at most"));
    let mut none = chamfer_op();
    none.chamfer_width = 0.0;
    assert!(generate(&none, M, &SHEET, None).unwrap_err().contains("above zero"));
}

#[test]
fn a_chamfer_deeper_than_one_pass_steps_down() {
    let mut o = chamfer_op();
    o.tool.pass_depth = 0.1;
    let cut = cuts(&generate(&o, M, &SHEET, None).unwrap());
    assert!(cut.iter().any(|p| (p[2] + 0.1).abs() < 1e-9));
    assert!(cut.iter().any(|p| (p[2] + 0.2).abs() < 1e-9));
}

/// A chamfer goes round each edge the chosen way: climbing, an outer edge clockwise (as a
/// profile outside it) and a hole counterclockwise; conventional, the other way.
#[test]
fn a_chamfer_goes_round_its_edges_the_chosen_way() {
    let outer = Path::closed(rect([5.0, 5.0], 4.0, 4.0, 0.0));
    let mut hole = rect([5.0, 5.0], 1.0, 1.0, 0.0);
    hole.reverse();
    let mut o = chamfer_op();
    o.paths = vec![outer, Path::closed(hole)];
    let turning = |o: &Op| -> Vec<f64> {
        let moves = generate(o, M, &SHEET, None).unwrap();
        let mut loops: Vec<Vec<P>> = Vec::new();
        for m in moves.iter() {
            if m.rapid {
                loops.push(Vec::new());
            } else if let Some(l) = loops.last_mut() {
                l.push([m.p[0], m.p[1]]);
            }
        }
        loops.into_iter().filter(|l| l.len() > 3).map(|l| signed_area(&l)).collect()
    };
    o.climb = true;
    let climb = turning(&o);
    // The outer edge (area 16) clockwise, the hole (area 1) counterclockwise.
    assert!(climb.iter().any(|a| *a < -10.0) && climb.iter().any(|a| *a > 0.5 && *a < 2.0), "{climb:?}");
    o.climb = false;
    let conventional = turning(&o);
    assert!(conventional.iter().any(|a| *a > 10.0) && conventional.iter().any(|a| *a < -0.5 && *a > -2.0), "{conventional:?}");
}

/// Thread milling in a half inch hole: helices a pitch a turn from the bottom to the top, the
/// last pass with the tool's edge at the outside diameter; right-hand counterclockwise going up.
#[test]
fn a_thread_is_milled_a_pitch_a_turn() {
    let mut o = blank_op(OpKind::Thread, "t".into(), tool("End Mill (0.125 inch)"), 0.25, vec![Path::closed(circle([5.0, 5.0], 0.25))]);
    o.tool.dia = 0.2;
    (o.thread_pitch, o.thread_passes, o.thread_inside) = (1.0 / 16.0, 2, true);
    let moves = generate(&o, M, &SHEET, None).unwrap();
    let cut: Vec<[f64; 3]> = moves.iter().filter(|m| !m.rapid).map(|m| m.p).collect();
    let dist = |p: &[f64; 3]| (p[0] - 5.0).hypot(p[1] - 5.0);
    let outermost = cut.iter().map(dist).fold(0.0, f64::max);
    assert!((outermost - (0.25 - 0.1)).abs() < 1e-9, "the last pass reaches the outside diameter: {outermost}");
    let lowest = cut.iter().map(|p| p[2]).fold(0.0, f64::min);
    assert!((lowest + 0.25).abs() < 1e-9);
    // Along the last helix: up a pitch for each turn, counterclockwise.
    let helix: Vec<&[f64; 3]> = cut.iter().filter(|p| (dist(p) - 0.15).abs() < 1e-9).collect();
    let (a, b) = (helix[0], helix[18]);
    let turned = ((b[1] - 5.0).atan2(b[0] - 5.0) - (a[1] - 5.0).atan2(a[0] - 5.0)).rem_euclid(std::f64::consts::TAU);
    assert!((turned - std::f64::consts::FRAC_PI_2).abs() < 1e-6, "a quarter turn counterclockwise: {turned}");
    assert!(((b[2] - a[2]) - o.thread_pitch / 4.0).abs() < 1e-9, "up a quarter of the pitch");
    // Left-hand: the other way round.
    o.thread_left = true;
    let left: Vec<[f64; 3]> =
        generate(&o, M, &SHEET, None).unwrap().iter().filter(|m| !m.rapid && (dist(&m.p) - 0.15).abs() < 1e-9).map(|m| m.p).collect();
    let turned =
        ((left[18][1] - 5.0).atan2(left[18][0] - 5.0) - (left[0][1] - 5.0).atan2(left[0][0] - 5.0)).rem_euclid(std::f64::consts::TAU);
    assert!((turned - 3.0 * std::f64::consts::FRAC_PI_2).abs() < 1e-6, "clockwise: {turned}");
    // A tool too wide for the hole is refused with the size it needs.
    o.tool.dia = 0.5;
    assert!(generate(&o, M, &SHEET, None).unwrap_err().contains("too wide"));
}

#[test]
fn engrave_fill_hatches_inside_the_shape() {
    let mut o = op(OpKind::Engrave, vec![Path::closed(rect([5.0, 5.0], 2.0, 2.0, 0.0))]);
    o.cut_depth = 0.01;
    o.stepover = 0.1;
    o.fill = true;
    o.hatch = true;
    o.cross_hatch = true;
    let cut = cuts(&generate(&o, M, &SHEET, None).unwrap());
    assert!(cut.len() > 40);
    assert!(cut.iter().all(|p| (p[0] - 5.0).abs() <= 1.01 && (p[1] - 5.0).abs() <= 1.01));
    assert!(cut.iter().all(|p| (p[2] + 0.01).abs() < 1e-9));
}

#[test]
fn prism_reaches_its_depth_limit_and_full_depth_is_computed() {
    let shape = vec![Path::closed(rect([5.0, 5.0], 2.0, 2.0, 0.0))];
    let mut o = op(OpKind::Prism, shape.clone());
    o.tool = tool("V-Bit (90° 1.25 inch)");
    o.cut_depth = 0.3;
    let lowest = cuts(&generate(&o, M, &SHEET, None).unwrap()).iter().map(|p| p[2]).fold(0.0, f64::min);
    assert!((lowest + 0.3).abs() < 1e-6, "{lowest}");
    assert!((widest_inside(&shape) - 1.0).abs() < 0.02);
}

#[test]
fn texture_makes_shallow_strokes_inside_its_depth_range() {
    let mut o = op(OpKind::Texture, vec![Path::closed(rect([5.0, 5.0], 4.0, 4.0, 0.0))]);
    o.tool = tool("Ball Nose (0.25 inch)");
    o.stepover = 0.1;
    let cut = cuts(&generate(&o, M, &SHEET, None).unwrap());
    let lowest = cut.iter().map(|p| p[2]).fold(0.0, f64::min);
    assert!(lowest < -0.05 && lowest >= -o.tex_cut[1] - 1e-9, "{lowest}");
    assert!(cut.iter().all(|p| (p[0] - 5.0).abs() <= 2.0 && (p[1] - 5.0).abs() <= 2.0));
}

/// A flute round a closed shape goes once round it and back to where it began, easing in from
/// the surface and out to it.
#[test]
fn a_flute_round_a_closed_shape_comes_back_to_its_start() {
    let mut o = flute_op(FluteEnds::Both);
    o.paths = vec![Path::closed(circle([5.0, 5.0], 2.0)), Path::open(vec![[1.0, 1.0], [1.0, 1.0]])];
    let moves = safe(&o);
    let passes = runs(&moves);
    assert_eq!(passes.len(), 1, "the line with no length is left out");
    let c = &passes[0];
    let (first, last) = (c[0], c[c.len() - 1]);
    assert!((first[0] - last[0]).hypot(first[1] - last[1]) < 1e-9, "{first:?} {last:?}");
    assert!(first[2].abs() < 1e-9 && last[2].abs() < 1e-9, "at the surface at both ends");
    assert!((c.iter().map(|p| p[2]).fold(0.0, f64::min) + 0.2).abs() < 1e-9);
    assert!(c.iter().all(|p| ((p[0] - 5.0).hypot(p[1] - 5.0) - 2.0).abs() < 0.01), "on the circle");
    // Half way round it is at full depth.
    let opposite =
        c.iter().max_by(|a, b| (a[0] - first[0]).hypot(a[1] - first[1]).total_cmp(&(b[0] - first[0]).hypot(b[1] - first[1]))).unwrap();
    assert!((opposite[2] + 0.2).abs() < 1e-9, "{opposite:?}");
}

/// A thread's depth across can be given rather than worked out from the pitch: in a hole the
/// first pass then starts that far inside the outside diameter.
#[test]
fn a_thread_can_be_given_its_depth_across() {
    let mut o = blank_op(OpKind::Thread, "t".into(), tool("End Mill (0.125 inch)"), 0.25, vec![Path::closed(circle([5.0, 5.0], 0.25))]);
    o.tool.dia = 0.2;
    (o.thread_pitch, o.thread_passes, o.thread_inside) = (1.0 / 16.0, 2, true);
    assert!((thread_depth(&o) - 0.6134 / 16.0).abs() < 1e-12);
    o.thread_depth = 0.02;
    assert_eq!(thread_depth(&o), 0.02);
    let moves = safe(&o);
    let passes = runs(&moves);
    assert_eq!(passes.len(), 2);
    let widest = |run: &Vec<[f64; 3]>| run.iter().map(|p| (p[0] - 5.0).hypot(p[1] - 5.0)).fold(0.0, f64::max);
    // The outside diameter less the tool's radius, the first pass half the depth short of it.
    assert!((widest(&passes[0]) - (0.25 - 0.1 - 0.01)).abs() < 1e-9, "{}", widest(&passes[0]));
    assert!((widest(&passes[1]) - (0.25 - 0.1)).abs() < 1e-9, "{}", widest(&passes[1]));
}

/// Engraving filled without hatching: rings a stepover apart inside the shape, then its outline.
#[test]
fn an_engraving_can_be_filled_with_rings() {
    let mut o =
        blank_op(OpKind::Engrave, "t".into(), tool("End Mill (0.125 inch)"), 0.01, vec![Path::closed(rect([5.0, 5.0], 2.0, 1.0, 0.0))]);
    (o.fill, o.hatch, o.stepover) = (true, false, 0.1);
    let moves = safe(&o);
    let passes = runs(&moves);
    // Half the short side is 0.5: rings at 0.1, 0.2, 0.3, 0.4 inside, and the outline.
    assert_eq!(passes.len(), 5, "{}", passes.len());
    for (k, run) in passes[..4].iter().enumerate() {
        let inset = 0.1 * (k + 1) as f64;
        for p in run {
            let inside = (1.0 - (p[0] - 5.0).abs()).min(0.5 - (p[1] - 5.0).abs());
            assert!((inside - inset).abs() < 0.01 && (p[2] + 0.01).abs() < 1e-9, "ring {k}: {p:?} is {inside} inside");
        }
    }
    let outline = &passes[4];
    assert!(outline.iter().all(|p| ((1.0 - (p[0] - 5.0).abs()).min(0.5 - (p[1] - 5.0).abs())).abs() < 1e-9), "the outline last");
}
