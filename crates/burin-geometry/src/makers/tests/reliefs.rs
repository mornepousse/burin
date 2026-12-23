//! The dog-bones in the inside corners of jointed models, on by default and left out when the Assembly asks for
//! sharp corners.

use crate::boxes::{BoxSpec, Lid, Measured};
use crate::geom::P;
use crate::makers::joints::narrowest_finger;
use crate::makers::{catalogue, find, Assembly, Common, Piece, Values};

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

#[test]
fn every_jointed_model_builds_without_reliefs_at_its_start() {
    for maker in catalogue().iter().filter(|m| m.joints.has_fingers()) {
        let values = Values::starting(maker.settings);
        let sharp = maker.pieces(&values, &common(maker.assembly.with_reliefs(false)));
        let Ok(pieces) = sharp else { panic!("{}: {sharp:?}", maker.key) };
        super::every_maker::check_built(maker, &pieces, "without reliefs");
    }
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
