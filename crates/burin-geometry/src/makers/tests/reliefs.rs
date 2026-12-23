//! The dog-bones in the inside corners of jointed models, on by default and left out when the Assembly asks for
//! sharp corners.

use crate::boxes::{BoxSpec, Lid, Measured};
use crate::geom::P;
use crate::makers::joints::narrowest_finger;
use crate::makers::{catalogue, find, Assembly, Common, Maker, Piece, Values};

/// The cutter the tests take, in mm.
const CUTTER: f64 = 6.0;

fn common(assembly: Assembly) -> Common {
    Common::new(18.0, CUTTER, 0.1).with_assembly(assembly)
}

fn open_box(assembly: Assembly) -> Vec<Piece> {
    let Some(maker) = find("open_box") else { panic!("no open box") };
    maker.pieces(&Values::starting(maker.settings), &common(assembly)).unwrap()
}

/// Whether every side of the closed outline runs straight along x or along y: no arc of a relief in it.
fn all_square(outline: &[P]) -> bool {
    let n = outline.len();
    (0..n).all(|i| {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        (a[0] - b[0]).abs() < 1e-9 || (a[1] - b[1]).abs() < 1e-9
    })
}

#[test]
fn the_corners_are_relieved_unless_asked_otherwise() {
    assert!(Assembly::glued().reliefs() && Assembly::default().reliefs());
    assert!(!Assembly::glued().with_reliefs(false).reliefs());
    assert!(common(Assembly::glued()).relief() > CUTTER / 2.0);
    assert_eq!(common(Assembly::glued().with_reliefs(false)).relief(), 0.0);
}

/// The base of the open box has a gap at each end of its back edge: with reliefs, a round dog-bone at the inside
/// corners of every gap; without, every side of every outline runs square, and there are fewer points.
#[test]
fn without_reliefs_every_inside_corner_of_the_open_box_is_left_sharp() {
    let relieved = open_box(Assembly::glued());
    let sharp = open_box(Assembly::glued().with_reliefs(false));
    assert_eq!(relieved.len(), sharp.len());
    for (r, s) in relieved.iter().zip(&sharp) {
        assert!(!all_square(r.outline()), "{} has no relief", r.name());
        assert!(all_square(s.outline()), "{} still has a relief", s.name());
        assert!(s.outline().len() < r.outline().len(), "{}", s.name());
    }
    // The base's back edge, at y = 150, has a gap at each end, a board deep: at the inside corner of the first, the
    // dog-bone reaches past the bottom of the gap, into the base; without reliefs the corner is a point, and nothing
    // of the outline goes below the gap there.
    let base = |pieces: &[Piece]| pieces.iter().find(|p| p.name() == "Base").map(|p| p.outline().to_vec()).unwrap();
    let corner = [18.0 + 164.0 / 3.0 + 0.05, 150.0 - 18.0];
    let near = |p: &P| (p[0] - corner[0]).abs() < CUTTER && (p[1] - corner[1]).abs() < CUTTER;
    let past_the_gap = |outline: &[P]| outline.iter().filter(|p| near(p) && p[1] < corner[1] - 0.5).count();
    assert!(past_the_gap(&base(&relieved)) > 0);
    assert_eq!(past_the_gap(&base(&sharp)), 0);
    assert!(base(&sharp).iter().any(|p| (p[0] - corner[0]).abs() < 1e-6 && (p[1] - corner[1]).abs() < 1e-6));
}

#[test]
fn without_reliefs_the_narrowest_finger_is_the_cutters_width() {
    assert!(narrowest_finger(&common(Assembly::glued())) > CUTTER);
    assert_eq!(narrowest_finger(&common(Assembly::glued().with_reliefs(false))), CUTTER);
}

/// Ticked, the box changes nothing: every model draws as it did without the option.
#[test]
fn with_reliefs_ticked_every_model_draws_as_before() {
    for maker in catalogue() {
        let values = Values::starting(maker.settings);
        let before = maker.pieces(&values, &common(maker.assembly));
        let ticked = maker.pieces(&values, &common(maker.assembly.with_reliefs(true)));
        assert_eq!(before, ticked, "{}", maker.key);
    }
}

/// The models with no inside corner to clear: round holes, teeth and scoops, flat plates and the like. The box changes
/// nothing in them.
const UNAFFECTED: &[&str] = &["hole_pattern", "gear", "pulley", "concave_knob", "wavy_knob", "drill_gauge", "royal_game", "jigsaw"];

/// The models made of straight sides at right angles only, once the corners are left sharp: no arc of a dog-bone is left
/// anywhere in them, in an outline, a slot, a pocket or a cut-out.
const SQUARE_WHEN_SHARP: &[&str] = &[
    "open_box",
    "drawer",
    "two_part_box",
    "electronics_box",
    "l_beam",
    "z_beam",
    "compartment_tray",
    "stepped_tray",
    "drill_box",
    "storage_shelf",
    "can_rack",
    "key_holder",
    "chisel_holder",
    "pliers_holder",
    "roll_holder",
    "wall_rack",
    "slotted_holder",
    "pegboard",
    "wall_bin",
    "caliper_holder",
    "shadow_box",
    "drill_stand",
];

/// The points of every outline, cut-out and pocket of the pieces.
fn points(pieces: &[Piece]) -> usize {
    let loops = |p: &Piece| {
        p.outline().len() + p.cuts().iter().map(Vec::len).sum::<usize>() + p.pockets().iter().map(|(l, _)| l.len()).sum::<usize>()
    };
    pieces.iter().map(loops).sum()
}

fn all_loops_square(pieces: &[Piece]) -> bool {
    pieces
        .iter()
        .all(|p| all_square(p.outline()) && p.cuts().iter().all(|c| all_square(c)) && p.pockets().iter().all(|(l, _)| all_square(l)))
}

fn built(maker: &Maker, reliefs: bool) -> Vec<Piece> {
    let values = Values::starting(maker.settings);
    let pieces = maker.pieces(&values, &common(maker.assembly.with_reliefs(reliefs)));
    let Ok(pieces) = pieces else { panic!("{} with reliefs {reliefs}: {pieces:?}", maker.key) };
    pieces
}

#[test]
fn every_model_builds_without_reliefs_at_its_start() {
    for maker in catalogue() {
        super::every_maker::check_built(maker, &built(maker, false), "without reliefs");
    }
}

/// Unticked, every model that clears inside corners draws fewer points: its dog-bones are gone, and the models with no
/// corner to clear are as they were.
#[test]
fn without_reliefs_every_model_that_had_them_draws_fewer_points() {
    for maker in catalogue() {
        let (relieved, sharp) = (built(maker, true), built(maker, false));
        if UNAFFECTED.contains(&maker.key) {
            assert_eq!(relieved, sharp, "{} has nothing to clear", maker.key);
        } else {
            assert!(points(&sharp) < points(&relieved), "{}: {} points sharp, {} relieved", maker.key, points(&sharp), points(&relieved));
        }
    }
}

#[test]
fn without_reliefs_the_square_models_have_square_inside_corners_everywhere() {
    for key in SQUARE_WHEN_SHARP {
        let Some(maker) = find(key) else { panic!("no {key}") };
        assert!(all_loops_square(&built(maker, false)), "{key} still has a dog-bone");
        assert!(!all_loops_square(&built(maker, true)), "{key} has none ticked");
    }
}

/// The tab-and-slot and flat models too: unticked, a slot is a plain rectangle, as wide and as long as it is made.
#[test]
fn without_reliefs_a_slot_of_a_model_without_fingers_is_a_plain_rectangle() {
    let Some(rack) = find("wall_rack") else { panic!("no wall rack") };
    assert!(!rack.joints.has_fingers());
    let slots = |pieces: &[Piece]| pieces.iter().flat_map(|p| p.cuts().iter().map(Vec::len).collect::<Vec<_>>()).collect::<Vec<_>>();
    assert!(slots(&built(rack, false)).iter().all(|n| *n == 4), "a slot with more than four corners");
    assert!(slots(&built(rack, true)).iter().all(|n| *n > 4), "a slot without its dog-bones");
}

/// The box maker's box, unticked: its panels' outlines and slots run square.
#[test]
fn a_box_without_reliefs_has_sharp_inside_corners() {
    let spec = BoxSpec {
        size: [200.0, 150.0, 100.0],
        measured: Measured::Outside,
        lid: Lid::Closed,
        thickness: 6.0,
        fingers: [9, 7, 5],
        play: 0.1,
        lid_play: 0.5,
        lid_height: 30.0,
        dividers: [1, 1],
        cutter: CUTTER / 2.0,
        screws: None,
        handles: None,
        nuts: None,
        tenons: None,
        mitred: false,
        reliefs: true,
    };
    let relieved = spec.panels().unwrap();
    let sharp = BoxSpec { reliefs: false, ..spec }.panels().unwrap();
    assert_eq!(relieved.len(), sharp.len());
    assert!(relieved.iter().all(|p| !all_square(p.outline())));
    assert!(sharp.iter().all(|p| all_square(p.outline()) && p.holes().iter().all(|hole| all_square(hole))));
    let points = |panels: &[crate::boxes::Panel]| panels.iter().map(|p| p.outline().len()).sum::<usize>();
    assert!(points(&sharp) < points(&relieved));
}
