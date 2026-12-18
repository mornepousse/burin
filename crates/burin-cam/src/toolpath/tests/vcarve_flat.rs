//! Tests of V-carving with a flat depth: with an end mill, with a clearing tool, rings on the flat.

use super::*;
use burin_geometry::geom::{circle, rect};

/// An end mill in a V-Carve toolpath follows each shape once, its radius inside, at the flat
/// depth, as in the saved jobs; it doesn't sweep the whole shape with rings.
#[test]
fn vcarve_with_an_end_mill_follows_the_outline_once_at_the_flat_depth() {
    let mut o = op(OpKind::VCarve, vec![Path::closed(rect([5.0, 5.0], 2.0, 1.0, 0.0))]);
    assert!(o.tool.angle < FLAT_TOOL_ANGLE);
    o.flat_depth = 0.1;
    let m = generate(&o, M, &SHEET, None).unwrap();
    let cut: Vec<[f64; 3]> = m.iter().filter(|m| !m.rapid && m.p[2] < 0.0).map(|m| m.p).collect();
    assert!(!cut.is_empty());
    assert!(cut.iter().all(|p| (p[2] + 0.1).abs() < 1e-9), "all at the flat depth");
    let r = o.tool.dia / 2.0;
    // On the ring one radius inside the rectangle.
    assert!(
        cut.iter().all(|p| {
            let (dx, dy) = ((p[0] - 5.0).abs(), (p[1] - 5.0).abs());

            ((dx - (1.0 - r)).abs() < 0.01 && dy <= 0.5 - r + 0.01) || ((dy - (0.5 - r)).abs() < 0.01 && dx <= 1.0 - r + 0.01)
        }),
        "on the ring a radius inside"
    );
    assert_eq!(m.windows(2).filter(|w| w[1].rapid && !w[0].rapid).count(), 1, "one trace, one lift");
}

/// With a clearing tool, the end mill adds a ring one stepover further in only where the shape
/// is too narrow for that tool: none in a wide disc, one in a narrow strip.
#[test]
fn vcarve_end_mill_adds_rings_only_where_the_clearing_tool_cannot_go() {
    let lifts = |paths: Vec<Path>| {
        let mut o = op(OpKind::VCarve, paths);
        o.flat_depth = 0.1;
        let mut ct = o.tool.clone();
        ct.dia = o.tool.dia * 1.6;
        o.clearance_tool = Some(ct);
        generate(&o, M, &SHEET, None).unwrap().windows(2).filter(|w| w[1].rapid && !w[0].rapid).count()
    };
    let o = op(OpKind::VCarve, vec![]);
    let (r, step) = (o.tool.dia / 2.0, o.tool.dia * o.tool.stepover);
    // Wide and round: the middle is far from every point, so the clearing tool reaches
    // everywhere past the first ring. (Corners are different: next to one the middle line is
    // near, so a small loop is cut there too, as the corner edges aren't skipped.)
    assert_eq!(lifts(vec![Path::closed(circle([5.0, 5.0], 3.0))]), 1);
    // A strip whose half width lies between L + step and L + the clearing radius.
    let half = r + step + 0.3 * (o.tool.dia * 0.8 - step);
    assert_eq!(lifts(vec![Path::closed(rect([5.0, 5.0], 2.0 * half, 6.0, 0.0))]), 2);
}

/// Asked for, the end mill clears the whole flat inside its first ring, a ring every stepover;
/// left off, it cuts the one ring.
#[test]
fn vcarve_with_an_end_mill_clears_the_flat_when_asked() {
    let mut o = op(OpKind::VCarve, vec![Path::closed(rect([5.0, 5.0], 4.0, 4.0, 0.0))]);
    o.flat_depth = 0.1;
    let lifts = |o: &Op| generate(o, M, &SHEET, None).unwrap().windows(2).filter(|w| w[1].rapid && !w[0].rapid).count();
    assert_eq!(lifts(&o), 1);
    o.clear_flat = true;
    let moves = generate(&o, M, &SHEET, None).unwrap();
    let rings = moves.windows(2).filter(|w| w[1].rapid && !w[0].rapid).count();
    let step = o.tool.dia * o.tool.stepover;
    let expected = ((2.0 - o.tool.dia / 2.0) / step).ceil() as usize;
    assert!(rings >= expected.max(2) - 1 && rings <= expected + 1, "{rings} rings, about {expected}");
    // The innermost cut comes within a stepover of the middle.
    let nearest =
        moves.iter().filter(|m| !m.rapid && m.p[2] < 0.0).map(|m| (m.p[0] - 5.0).abs().max((m.p[1] - 5.0).abs())).fold(f64::MAX, f64::min);
    assert!(nearest <= step + 1e-6, "{nearest}");
}

/// A V-bit V-carve with a flat depth and a clearing tool: the ring where the V meets the flat
/// goes round the shape and round its hole too, and the flat itself is left to the clearing
/// tool, as on the person's plates (a 90 degree V-bit, 1 mm flat: 28 traces, 1,766 mm, against
/// 31 and 1,765 saved, where Burin swept in levels before: 361 and 37.9 m).
#[test]
fn a_v_bit_with_a_clearing_tool_rings_the_flat_and_its_holes() {
    let outer = Path::closed(rect([50.0, 50.0], 40.0, 30.0, 0.0));
    let hole = Path::closed(rect([50.0, 50.0], 10.0, 8.0, 0.0));
    let mut o = op(OpKind::VCarve, vec![outer, hole]);
    o.tool.kind = ToolKind::VBit;
    o.tool.angle = 90.0;
    o.tool.dia = 22.0;
    o.tool.stepover = 0.04;
    o.tool.pass_depth = 1.0;
    o.flat_depth = 1.0;
    let mut clear = o.tool.clone();
    clear.kind = ToolKind::EndMill;
    clear.angle = 0.0;
    clear.dia = 3.175;
    o.clearance_tool = Some(clear);
    let moves = generate(&o, M, &THICK, None).unwrap();
    let cut: Vec<&Move> = moves.iter().filter(|m| !m.rapid).collect();
    // Round the hole, 1 mm out from it (the V's offset at the flat depth).
    let passes_by = |q: P| {
        moves.windows(2).any(|w| {
            !w[1].rapid
                && (w[1].p[2] + 1.0).abs() < 1e-6
                && burin_geometry::geom::dist2_seg(q, [w[0].p[0], w[0].p[1]], [w[1].p[0], w[1].p[1]]) < 0.05 * 0.05
        })
    };
    assert!(passes_by([44.0, 50.0]), "no ring round the hole");
    // Nothing in the middle of the flat, which is the clearing tool's.
    assert!(!cut.iter().any(|m| (m.p[0] - 37.0).abs() < 1.0 && (m.p[1] - 50.0).abs() < 1.0), "the flat was swept");
}

/// The person's flat V-Carve test (a 90° V-bit, a flat bottom, no clearing tool): the outer ring
/// is cut at the flat and the trips up into the corners as one cut, the tool going
/// out along the middle line and back onto the ring without lifting. The flat is still ringed
/// all the way in.
#[test]
fn a_flat_v_carve_goes_into_the_corners_from_its_outer_ring() {
    let outer = Path::closed(rect([50.0, 50.0], 40.0, 30.0, 0.0));
    let mut o = op(OpKind::VCarve, vec![outer]);
    o.tool.kind = ToolKind::VBit;
    o.tool.angle = 90.0;
    o.tool.dia = 31.75;
    o.tool.stepover = 0.4 / 31.75;
    o.tool.pass_depth = 12.7;
    o.flat_depth = 5.0;
    let moves = generate(&o, M, &THICK, None).unwrap();
    let mut traces: Vec<Vec<[f64; 3]>> = Vec::new();
    for w in moves.windows(2) {
        if w[1].rapid {
            continue;
        }
        if w[0].rapid || traces.is_empty() {
            traces.push(vec![w[0].p]);
        }
        traces.last_mut().unwrap().push(w[1].p);
    }
    let flat = |p: &[f64; 3]| (p[2] + 5.0).abs() < 1e-6;
    // Each corner is reached (nearly to the outline, so nearly to the top)...
    for c in [[30.0, 35.0], [70.0, 35.0], [70.0, 65.0], [30.0, 65.0]] {
        assert!(moves.iter().any(|m| !m.rapid && (m.p[0] - c[0]).hypot(m.p[1] - c[1]) < 1.0 && m.p[2] > -1.0), "corner {c:?} not reached");
    }
    // ...from a cut that also runs along the flat: no corner trip is a cut of its own.
    for t in &traces {
        if t.iter().any(|p| p[2] > -1.0) {
            assert!(t.iter().filter(|p| flat(p)).count() > 10, "a corner trip on its own");
        }
    }
    // The middle of the flat is cut.
    assert!(
        moves.windows(2).any(|w| !w[1].rapid
            && flat(&w[0].p)
            && flat(&w[1].p)
            && burin_geometry::geom::dist2_seg([50.0, 50.0], [w[0].p[0], w[0].p[1]], [w[1].p[0], w[1].p[1]]) < 1.0),
        "the middle of the flat was left"
    );
}

/// Without a clearing tool the flat of a letter is ringed in one go: from ring to ring the tool
/// stays down while the way stays in the flat (the person's test: 14 cuts for "test").
/// An L shape's two arms meet at a corner where the rings split.
#[test]
fn a_flat_v_carve_rings_its_flat_without_lifting() {
    let l = Path::closed(vec![[20.0, 20.0], [100.0, 20.0], [100.0, 50.0], [50.0, 50.0], [50.0, 100.0], [20.0, 100.0]]);
    let mut o = op(OpKind::VCarve, vec![l]);
    o.tool.kind = ToolKind::VBit;
    o.tool.angle = 90.0;
    o.tool.dia = 31.75;
    o.tool.stepover = 1.0 / 31.75;
    o.tool.pass_depth = 12.7;
    o.flat_depth = 5.0;
    let moves = generate(&o, M, &THICK, None).unwrap();
    let lifts = moves.windows(2).filter(|w| w[1].rapid && !w[0].rapid).count();
    let flat_cut: f64 = moves
        .windows(2)
        .filter(|w| !w[1].rapid && (w[0].p[2] + 5.0).abs() < 1e-6 && (w[1].p[2] + 5.0).abs() < 1e-6)
        .map(|w| (w[1].p[0] - w[0].p[0]).hypot(w[1].p[1] - w[0].p[1]))
        .sum();
    assert!(flat_cut > 500.0, "{flat_cut}");
    assert!(lifts <= 3, "{lifts} lifts");
}

/// A waist between two holes of a letter, narrower than the flat's ring (the person's 80 cm plates'
/// 8-like letters): the walk goes through it, above the flat, though it never reaches the
/// letter's outer outline; with a clearing tool the corners still aren't walked.
#[test]
fn a_waist_between_two_holes_is_carved() {
    let outer = Path::closed(rect([50.0, 50.0], 30.0, 50.0, 0.0));
    let low = Path::closed(rect([50.0, 39.3], 14.0, 20.0, 0.0));
    let high = Path::closed(rect([50.0, 60.7], 14.0, 20.0, 0.0));
    let mut o = op(OpKind::VCarve, vec![outer, low, high]);
    o.tool.kind = ToolKind::VBit;
    o.tool.angle = 90.0;
    o.tool.dia = 22.0;
    o.tool.stepover = 0.04;
    o.tool.pass_depth = 3.0;
    o.flat_depth = 1.0;
    let mut clear = o.tool.clone();
    clear.kind = ToolKind::EndMill;
    clear.angle = 0.0;
    clear.dia = 3.175;
    o.clearance_tool = Some(clear);
    let moves = generate(&o, M, &THICK, None).unwrap();
    // The holes are 1.4 apart: the waist's middle is 0.7 from each, so cut 0.7 deep there.
    assert!(
        moves.iter().any(|m| !m.rapid && (m.p[1] - 50.0).abs() < 0.3 && (m.p[0] - 50.0).abs() < 5.0 && m.p[2] > -0.99),
        "the waist wasn't carved"
    );
    // No trip into the outer corners.
    assert!(!moves.iter().any(|m| !m.rapid && (m.p[0] - 35.0).abs() < 0.8 && (m.p[1] - 25.0).abs() < 0.8), "a corner was walked");
}
