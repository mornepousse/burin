//! Stackable walls: feet under the tip fingers and matching recesses in the top edge, on the models that say they
//! can stack, and nothing on the others.

use super::every_maker::{check_built, ends};
use crate::geom::P;
use crate::makers::stackable::Foot;
use crate::makers::{catalogue, find, Assembly, Common, Maker, MakerProblem, Piece, SettingKind, Values};

/// The play the tests leave in the joints, in mm.
const PLAY: f64 = 0.2;
/// The board's thickness, in mm.
const T: f64 = 18.0;

fn stacked(cutter: f64) -> Common {
    Common::new(T, cutter, PLAY).with_assembly(Assembly::glued().with_stackable(true))
}

fn open_box() -> &'static Maker {
    find("open_box").unwrap()
}

fn named<'a>(pieces: &'a [Piece], name: &str) -> &'a Piece {
    pieces.iter().find(|p| p.name() == name).unwrap()
}

/// The lowest and highest points of an outline.
fn extremes(points: &[P]) -> (f64, f64) {
    let low = points.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
    let high = points.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
    (low, high)
}

/// How far a point is from a line from `a` to `b`.
fn distance(p: P, a: P, b: P) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let along = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy).max(1e-12)).clamp(0.0, 1.0);
    (p[0] - a[0] - along * dx).hypot(p[1] - a[1] - along * dy)
}

/// The foot is two boards long where it joins the wall and half a board deep, its sides leaning.
#[test]
fn a_foot_is_two_boards_long_half_a_board_deep_and_narrows_downwards() {
    let foot = Foot::new(&stacked(6.0));
    let [a, b, c, d] = foot.solid(100.0, 0.0);
    assert_eq!([a[0], d[0]], [100.0 - T, 100.0 + T]);
    assert_eq!([b[1], c[1]], [-T / 2.0, -T / 2.0]);
    assert!(b[0] > a[0] && c[0] < d[0], "its sides lean in: {a:?} {b:?} {c:?} {d:?}");
}

/// The foot moved up to the recess lies in it, at least half the play from its sides and at most the play and half a
/// millimetre.
#[test]
fn the_foot_moved_to_the_recess_lies_inside_it_with_the_play_to_spare() {
    for play in [0.1, 0.2, 0.5] {
        let common = Common::new(T, 6.0, play).with_assembly(Assembly::glued().with_stackable(true));
        let foot = Foot::new(&common);
        let top = 100.0;
        let recess = foot.recess(50.0, top);
        let solid = foot.solid(50.0, top);
        // The recess goes from the right of the opening round the bottom to its left.
        let sides = [[recess[0], recess[1]], [recess[1], recess[2]], [recess[2], recess[3]]];
        let mut nearest = f64::MAX;
        for corner in solid {
            let near = sides.iter().map(|[a, b]| distance(corner, *a, *b)).fold(f64::MAX, f64::min);
            nearest = nearest.min(near);
            let inside = corner[0] >= recess[3][0] && corner[0] <= recess[0][0] && corner[1] >= recess[1][1];
            assert!(inside, "play {play}: {corner:?} is out of the recess");
        }
        assert!(nearest >= play / 2.0 - 1e-9, "play {play}: only {nearest} to spare");
        assert!(nearest <= play + 0.5, "play {play}: {nearest} is loose");
    }
}

#[test]
fn the_open_box_gets_two_feet_under_its_back_one_under_its_sides_and_recesses_over_each() {
    let pieces = open_box().pieces(&Values::starting(open_box().settings), &stacked(6.0)).unwrap();
    for (name, feet) in [("Back", 2), ("Side", 1)] {
        let piece = named(&pieces, name);
        let (low, high) = extremes(piece.outline());
        assert!((low + T / 2.0).abs() < 1e-9, "{name}: its feet go {low} down");
        // Points below the floor line are feet; points a half board and the play below the top are recesses.
        let below: Vec<&P> = piece.outline().iter().filter(|p| p[1] < -1e-9).collect();
        assert!(!below.is_empty());
        let floor = high - T / 2.0 - PLAY;
        let recess_points = piece.outline().iter().filter(|p| (p[1] - floor).abs() < 1e-6).count();
        // Each foot has a recess with two corners at its bottom, the relief of each makes a few more points.
        assert!(recess_points >= 2 * feet, "{name}: {recess_points} points at the bottom of recesses");
    }
}

#[test]
fn each_foot_has_its_recess_straight_above_it() {
    let pieces = open_box().pieces(&Values::starting(open_box().settings), &stacked(6.0)).unwrap();
    for name in ["Back", "Side"] {
        let outline = named(&pieces, name).outline();
        let (low, high) = extremes(outline);
        let feet: Vec<f64> = outline.iter().filter(|p| (p[1] - low).abs() < 1e-9).map(|p| p[0]).collect();
        let recesses: Vec<f64> = outline.iter().filter(|p| (p[1] - (high - T / 2.0 - PLAY)).abs() < 1e-6).map(|p| p[0]).collect();
        let (foot_from, foot_to) = (feet.iter().cloned().fold(f64::MAX, f64::min), feet.iter().cloned().fold(f64::MIN, f64::max));
        let (recess_from, recess_to) =
            (recesses.iter().cloned().fold(f64::MAX, f64::min), recesses.iter().cloned().fold(f64::MIN, f64::max));
        // The outermost points of the feet are centred where the outermost recesses are.
        assert!(((foot_from + foot_to) - (recess_from + recess_to)).abs() < 1.0, "{name}: {feet:?} against {recesses:?}");
    }
}

#[test]
fn glued_and_not_stackable_are_what_they_were() {
    let plain = Common::new(T, 6.0, PLAY);
    for maker in catalogue() {
        let values = Values::starting(maker.settings);
        let asked = maker.pieces(&values, &stacked(6.0));
        // A model that doesn't stack is not changed by asking it to.
        if !maker.stackable {
            assert_eq!(asked, maker.pieces(&values, &plain), "{}", maker.key);
        } else if let Ok(pieces) = asked {
            // A model whose assembly is always stacked has no flat version to differ from.
            if maker.key == "stackable_crate" {
                continue;
            }
            let flat = maker.pieces(&values, &plain).unwrap();
            assert_ne!(pieces, flat, "{}: stackable changed nothing", maker.key);
        }
    }
}

#[test]
fn a_wall_too_short_for_the_feet_is_refused_saying_so() {
    // 60 wide outside: 24 mm between the corners, no finger is two boards long.
    let mut values = Values::starting(open_box().settings);
    let width = open_box().settings.iter().find(|s| s.key() == "width").unwrap();
    values.set(width, 60.0);
    let refused = open_box().pieces(&values, &stacked(6.0));
    assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
}

#[test]
fn recesses_narrower_than_the_cutter_are_refused() {
    // A big box, so the fingers are wide, and a cutter wider than the recess's bottom, 26 mm.
    let mut values = Values::starting(open_box().settings);
    for key in ["width", "depth", "height"] {
        values.set(open_box().settings.iter().find(|s| s.key() == key).unwrap(), 600.0);
    }
    let refused = open_box().pieces(&values, &stacked(26.0));
    assert!(matches!(refused, Err(MakerProblem::NarrowerThanCutter { what: "A recess", .. })), "{refused:?}");
}

#[test]
fn every_model_that_stacks_builds_stacked_at_the_ends_of_its_settings_or_says_why_not() {
    let mut built = 0;
    for maker in catalogue().iter().filter(|m| m.stackable) {
        let mut runs = vec![("its start".to_string(), Values::starting(maker.settings))];
        for setting in maker.settings.iter().filter(|s| matches!(s.kind(), SettingKind::Length { .. } | SettingKind::Count { .. })) {
            for end in ends(setting) {
                let mut values = Values::starting(maker.settings);
                values.set(setting, end);
                runs.push((format!("{} at {end}", setting.key()), values));
            }
        }
        for (at, values) in runs {
            if let Ok(pieces) = maker.pieces(&values, &stacked(6.0)) {
                check_built(maker, &pieces, &format!("{at}, stacked"));
                built += 1;
            }
        }
    }
    assert!(built > 20, "{built} builds");
}

#[test]
fn every_model_that_stacks_builds_stacked_at_its_start() {
    for maker in catalogue().iter().filter(|m| m.stackable) {
        let pieces = maker.pieces(&Values::starting(maker.settings), &stacked(6.0));
        assert!(pieces.is_ok(), "{}: {pieces:?}", maker.key);
    }
}

#[test]
fn a_wall_with_fingers_shorter_than_two_boards_gets_a_shorter_foot_not_under_a_board() {
    // The pen holder is 120 wide: its fingers are 28 mm, and the boards 18.
    let maker = find("pen_holder").unwrap();
    let pieces = maker.pieces(&Values::starting(maker.settings), &stacked(6.0)).unwrap();
    let back = named(&pieces, "Back");
    let (low, _) = extremes(back.outline());
    assert!((low + T / 2.0).abs() < 1e-9, "its feet go {low} down");
    // Two feet, each with two corners at the bottom, on the two end fingers.
    let mut bottoms: Vec<f64> = back.outline().iter().filter(|p| (p[1] - low).abs() < 1e-9).map(|p| p[0]).collect();
    bottoms.sort_by(|a, b| a.total_cmp(b));
    assert_eq!(bottoms.len(), 4, "{bottoms:?}");
    // Each foot's bottom is narrower than the two boards a long finger would give it, and not under a board less its lean.
    for foot in bottoms.chunks(2) {
        assert!(foot[1] - foot[0] < 2.0 * T && foot[1] - foot[0] > 0.0, "{bottoms:?}");
    }
}

#[test]
fn a_raised_handle_is_refused_with_stackable_and_the_other_handles_still_build() {
    use crate::makers::Handle;
    let with = |handle| Common::new(T, 6.0, PLAY).with_assembly(Assembly::glued().with_stackable(true).with_handle(handle));
    // A deep box: the recess in the middle of a side's top leaves two level stretches, each long enough for a hand hole.
    let mut values = Values::starting(open_box().settings);
    values.set(open_box().settings.iter().find(|s| s.key() == "depth").unwrap(), 500.0);
    let raised = open_box().pieces(&values, &with(Handle::Raised { width: 90.0, height: 28.0 }));
    assert_eq!(raised, Err(MakerProblem::RaisedHandleStacks));
    for handle in [Handle::HandHole { width: 90.0, height: 28.0 }, Handle::Notch { width: 40.0, depth: 20.0 }] {
        let built = open_box().pieces(&values, &with(handle));
        assert!(built.is_ok(), "{handle:?}: {built:?}");
    }
    // Without Stackable the raised handle is as it was.
    let plain = Common::new(T, 6.0, PLAY).with_assembly(Assembly::glued().with_handle(Handle::Raised { width: 90.0, height: 28.0 }));
    assert!(open_box().pieces(&values, &plain).is_ok());
}

#[test]
fn the_slanted_and_stepped_trays_do_not_stack() {
    for key in ["slanted_tray", "stepped_tray"] {
        assert!(!find(key).unwrap().stackable, "{key}");
    }
}
