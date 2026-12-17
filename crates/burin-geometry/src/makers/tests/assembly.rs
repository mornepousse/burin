//! Screws, bolts, finger widths and handles, on every jointed model: what they do to the open box, and that
//! every model still builds with them on.

use super::every_maker::{check_built, ends};
use crate::boxes::nut::TSlot;
use crate::boxes::Nut;
use crate::geom::{signed_area, P};
use crate::makers::{catalogue, find, Assembly, Common, Handle, Joints, Maker, MakerProblem, Piece, SettingKind, Values};

/// The play the tests leave in the joints, in mm.
const PLAY: f64 = 0.2;
/// The board's thickness, in mm.
const T: f64 = 18.0;

/// An M4 bolt 25 long: the nut across its flats, its thickness, the bolt's length.
fn m4() -> Nut {
    Nut { width: 7.0, thickness: 3.2, length: 25.0 }
}

/// The M4 clearance hole, in mm.
const M4_HOLE: f64 = 4.5;

fn common(cutter: f64, assembly: Assembly) -> Common {
    Common::new(T, cutter, PLAY).with_assembly(assembly)
}

fn open_box() -> &'static Maker {
    find("open_box").unwrap()
}

/// The open box at its start values.
fn built(common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    open_box().pieces(&Values::starting(open_box().settings), common)
}

fn named<'a>(pieces: &'a [Piece], name: &str) -> &'a Piece {
    pieces.iter().find(|p| p.name() == name).unwrap()
}

/// Whether two lists of points are the same points, in any order.
fn same_points(found: &[P], expected: &[P]) -> bool {
    let near = |a: &P, b: &P| (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6;
    found.len() == expected.len() && expected.iter().all(|e| found.iter().any(|f| near(f, e)))
}

fn drilled_at(piece: &Piece) -> Vec<P> {
    piece.drills().iter().map(|(at, _)| *at).collect()
}

/// The open box's fingers are 164/3 mm between the corners: 54.667 wide, and 38 along the depth, 28 along the
/// height (100 - 36 = 64 over 3 fingers is 21.3). Each finger has its hole in its middle, half a board from its edge.
#[test]
fn every_finger_of_the_open_box_has_a_drill_in_its_middle_half_a_board_from_the_edge() {
    let assembly = Assembly::glued().with_screws(3.5);
    let pieces = built(&common(6.0, assembly)).unwrap();
    let across = (200.0 - 2.0 * T) / 3.0;
    let base = named(&pieces, "Base");
    // The right edge, the left one, and the back edge: the base's fingers there, in the middle of each.
    let depth_fingers = [T + 0.5 * (150.0 - 2.0 * T) / 3.0, T + 2.5 * (150.0 - 2.0 * T) / 3.0];
    let mut expected = Vec::new();
    for y in depth_fingers {
        expected.push([200.0 - T / 2.0, y]);
        expected.push([T / 2.0, y]);
    }
    expected.push([T + 1.5 * across, 150.0 - T / 2.0]);
    assert!(same_points(&drilled_at(base), &expected), "{:?}", drilled_at(base));
    for (_, diameter) in base.drills() {
        assert_eq!(*diameter, 3.5);
    }
    // The back has two fingers on each of its three jointed edges, a side one on each of its two.
    assert_eq!(named(&pieces, "Back").drills().len(), 6);
    assert_eq!(named(&pieces, "Side").drills().len(), 2);
}

#[test]
fn glued_there_are_no_holes_in_the_open_box() {
    let pieces = built(&common(6.0, Assembly::glued())).unwrap();
    assert!(pieces.iter().all(|p| p.drills().is_empty()));
    assert_eq!(pieces.iter().map(|p| p.cuts().len()).sum::<usize>(), 0);
}

#[test]
fn a_screw_hole_wider_than_the_cutter_is_cut_out_as_wide_as_asked() {
    let pieces = built(&common(3.0, Assembly::glued().with_screws(5.0))).unwrap();
    let base = named(&pieces, "Base");
    assert!(base.drills().is_empty());
    assert_eq!(base.cuts().len(), 5);
    for hole in base.cuts() {
        let wide = hole.iter().map(|p| p[0]).fold(f64::MIN, f64::max) - hole.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
        assert!((wide - 5.0).abs() < 0.01, "{wide}");
        assert!(signed_area(hole) < 0.0, "a hole goes clockwise");
    }
}

/// With bolts, the T-slot the box makes goes into the middle of each gap, and the bolt's hole in the other piece
/// is over its channel.
#[test]
fn with_m4_bolts_every_gap_of_the_mating_piece_has_the_boxs_own_t_slot_under_the_screw() {
    // No cutter, so no corner is cleared and the slots keep the points the box's own would have.
    let assembly = Assembly::glued().with_screws(M4_HOLE).with_bolts(m4());
    let pieces = built(&common(0.0, assembly)).unwrap();
    let (base, back) = (named(&pieces, "Base"), named(&pieces, "Back"));
    let slot = TSlot::new(&m4(), M4_HOLE, T, PLAY);
    let across = (200.0 - 2.0 * T) / 3.0;
    // The base's back edge runs from the right corner: its gaps, where the back's fingers go, are first and last.
    let mut expected: Vec<P> = Vec::new();
    // The gaps at the ends of the edge have play on one side only: their middle is a quarter of it from the finger's.
    for (gap, shift) in [(0.0, PLAY / 4.0), (2.0, -PLAY / 4.0)] {
        let at = T + (gap + 0.5) * across + shift;
        for [along, depth] in slot.outline(at, T) {
            expected.push([200.0 - along, 150.0 - depth]);
        }
    }
    assert!(expected.iter().all(|e| base.outline().iter().any(|p| (p[0] - e[0]).abs() < 1e-6 && (p[1] - e[1]).abs() < 1e-6)));
    // The back's holes, on its bottom edge, are over those channels.
    // (With no cutter, any hole is wider than it, and cut out.)
    let centres: Vec<P> =
        back.cuts().iter().map(|hole| bounds(hole)).map(|(low, high)| [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0]).collect();
    let holes: Vec<f64> = centres.iter().filter(|at| at[1] < T).map(|at| at[0]).collect();
    for hole in &holes {
        assert!([T + 0.5 * across, T + 2.5 * across].iter().any(|at| (at - hole).abs() < 1e-6), "{hole}");
    }
    assert_eq!(holes.len(), 2);
}

#[test]
fn without_bolts_the_mating_piece_has_no_slots() {
    let plain = built(&common(0.0, Assembly::glued().with_screws(M4_HOLE))).unwrap();
    let bolted = built(&common(0.0, Assembly::glued().with_screws(M4_HOLE).with_bolts(m4()))).unwrap();
    assert!(named(&plain, "Base").outline().len() < named(&bolted, "Base").outline().len());
}

#[test]
fn bolts_that_do_not_work_say_why() {
    let with = |nut: Nut, cutter: f64| built(&common(cutter, Assembly::glued().with_screws(M4_HOLE).with_bolts(nut)));
    assert!(matches!(with(Nut { length: 10.0, ..m4() }, 3.0), Err(MakerProblem::BoltsTooShort { .. })));
    assert_eq!(with(Nut { length: 90.0, ..m4() }, 3.0), Err(MakerProblem::BoltsTooLong));
    // The pocket is 3.2 + 2 x 0.2 thick: a 6 cutter doesn't go into it.
    assert!(
        matches!(with(m4(), 6.0), Err(MakerProblem::NutSlotsTooNarrow { width, cutter }) if (width - 3.6).abs() < 1e-9 && cutter == 6.0 && (width - 3.6).abs() < 1e-9)
    );
    assert_eq!(with(Nut { width: 60.0, ..m4() }, 3.0), Err(MakerProblem::NutsTooWide));
    assert!(with(m4(), 3.0).is_ok());
}

#[test]
fn a_bolt_must_reach_past_the_board_and_its_nut() {
    // The board 18, then two nuts' thicknesses and the play: the shortest is 18 + 6.4 + 0.2 + a hair.
    let with = |length: f64| built(&common(3.0, Assembly::glued().with_screws(M4_HOLE).with_bolts(Nut { length, ..m4() })));
    assert!(matches!(with(24.5), Err(MakerProblem::BoltsTooShort { least }) if (least - 24.6).abs() < 1e-9));
    assert!(with(24.7).is_ok());
}

#[test]
fn screws_wider_than_the_fingers_are_refused() {
    let refused = built(&common(3.0, Assembly::glued().with_screws(30.0)));
    assert!(matches!(refused, Err(MakerProblem::ScrewsTooBig { under }) if under <= T), "{refused:?}");
    let nothing = built(&common(3.0, Assembly::glued().with_screws(f64::NAN)));
    assert!(matches!(nothing, Err(MakerProblem::NoRoom { .. })), "{nothing:?}");
}

/// The fingers on the base's edge at the back: how many.
fn fingers_on_the_back_edge(pieces: &[Piece]) -> usize {
    crate::makers::tests::fingers::fingers_at(named(pieces, "Base").outline(), 1, 150.0).len()
}

#[test]
fn the_finger_width_asked_gives_the_count_that_comes_nearest() {
    let glued = built(&common(6.0, Assembly::glued())).unwrap();
    assert_eq!(fingers_on_the_back_edge(&glued), 1);
    // 164 mm between the corners in fingers of 30: five fingers, two of them the base's.
    let narrow = built(&common(6.0, Assembly::glued().with_finger_width(30.0))).unwrap();
    assert_eq!(fingers_on_the_back_edge(&narrow), 2);
    // Wider than the edge: three, as the fewest.
    let wide = built(&common(6.0, Assembly::glued().with_finger_width(900.0))).unwrap();
    assert_eq!(wide, glued);
}

#[test]
fn a_finger_width_too_narrow_to_cut_is_brought_up_to_what_the_cutter_cuts() {
    let common = common(6.0, Assembly::glued().with_finger_width(1.0));
    let pieces = built(&common).unwrap();
    let fingers = crate::makers::tests::fingers::fingers_at(named(&pieces, "Base").outline(), 1, 150.0);
    let narrowest = (2.0 * common.relief() * (1.0 + std::f64::consts::FRAC_1_SQRT_2)).max(6.0);
    for [from, to] in fingers {
        assert!(to - from >= narrowest - 1e-9, "{from} {to}");
    }
    let too_short = open_box().pieces(&values_with("height", 70.0), &Common::new(18.0, 12.0, PLAY).with_assembly(*common.assembly()));
    assert!(matches!(too_short, Err(MakerProblem::NoRoom { .. })), "{too_short:?}");
}

fn values_with(key: &str, v: f64) -> Values {
    let mut values = Values::starting(open_box().settings);
    values.set(open_box().settings.iter().find(|s| s.key() == key).unwrap(), v);
    values
}

fn with_handle(handle: Handle) -> Common {
    common(6.0, Assembly::glued().with_handle(handle))
}

fn bounds(points: &[P]) -> ([f64; 2], [f64; 2]) {
    let low = [0, 1].map(|axis| points.iter().map(|p| p[axis]).fold(f64::MAX, f64::min));
    let high = [0, 1].map(|axis| points.iter().map(|p| p[axis]).fold(f64::MIN, f64::max));
    (low, high)
}

#[test]
fn a_hand_hole_is_cut_in_the_sides_of_the_open_box_as_big_as_asked() {
    let pieces = built(&with_handle(Handle::HandHole { width: 90.0, height: 28.0 })).unwrap();
    let side = named(&pieces, "Side");
    assert_eq!(side.cuts().len(), 1);
    let (low, high) = bounds(&side.cuts()[0]);
    assert!((high[0] - low[0] - 90.0).abs() < 1e-6 && (high[1] - low[1] - 28.0).abs() < 1e-6, "{low:?} {high:?}");
    // In the middle of the wall's top stretch, 14 of wood above it.
    // (The top's end is half the play short of the back's face.)
    assert!(((low[0] + high[0]) / 2.0 - (150.0 - T) / 2.0).abs() < PLAY, "{low:?} {high:?}");
    assert!((high[1] - (100.0 - 14.0)).abs() < 1e-6);
    // Only the sides take a handle.
    assert!(named(&pieces, "Back").cuts().is_empty() && named(&pieces, "Base").cuts().is_empty());
    assert_eq!(side.count(), 2);
}

#[test]
fn a_hand_hole_that_does_not_fit_is_refused_naming_the_piece() {
    for (width, height) in [(200.0, 28.0), (90.0, 5.0), (90.0, 90.0), (20.0, 28.0), (f64::NAN, 28.0), (0.0, 0.0)] {
        let refused = built(&with_handle(Handle::HandHole { width, height }));
        assert_eq!(refused, Err(MakerProblem::HandlesDontFit { piece: "Side" }), "{width} {height}");
    }
}

#[test]
fn a_raised_handle_lifts_the_top_of_the_wall_in_a_bump_with_a_hand_hole_in_it() {
    let glued = built(&common(6.0, Assembly::glued())).unwrap();
    let pieces = built(&with_handle(Handle::Raised { width: 90.0, height: 28.0 })).unwrap();
    let side = named(&pieces, "Side");
    // Wood all round the hole: a third of its height, 9.33, and the bump rises 28 + 2 x 9.33.
    let rise = 28.0 + 2.0 * 28.0 / 3.0;
    assert!((side.size()[1] - (named(&glued, "Side").size()[1] + rise)).abs() < 1e-6, "{:?}", side.size());
    assert!((side.size()[0] - named(&glued, "Side").size()[0]).abs() < 1e-6);
    assert_eq!(side.cuts().len(), 1);
    let (low, high) = bounds(&side.cuts()[0]);
    assert!((low[1] - (100.0 + 28.0 / 3.0)).abs() < 1e-6 && (high[1] - (100.0 + 28.0 / 3.0 + 28.0)).abs() < 1e-6);
    // Everywhere else the wall stays at full height: only the bump is above it.
    let above: Vec<&P> = side.outline().iter().filter(|p| p[1] > 100.0 + 1e-6).collect();
    let (wide_low, wide_high) = bounds(&above.iter().map(|p| **p).collect::<Vec<_>>());
    assert!((wide_high[0] - wide_low[0] - (90.0 + 2.0 * 28.0 / 3.0)).abs() < 1e-6);
    // Its feet are inside corners: cleared for the cutter, they go a little below the top line.
    assert!(side.outline().iter().any(|p| p[1] < 100.0 - 0.5 && p[1] > 100.0 - 4.0 && (p[0] - wide_low[0]).abs() < 4.0));
    assert!(signed_area(side.outline()) > 0.0);
}

#[test]
fn a_finger_notch_dips_the_top_of_the_wall_in_a_half_round() {
    let glued = built(&common(6.0, Assembly::glued())).unwrap();
    let pieces = built(&with_handle(Handle::Notch { width: 40.0, depth: 20.0 })).unwrap();
    let (before, after) = (named(&glued, "Side").outline(), named(&pieces, "Side").outline());
    let taken = signed_area(before) - signed_area(after);
    let half_round = std::f64::consts::PI * 20.0 * 20.0 / 2.0;
    assert!((taken - half_round).abs() < half_round * 0.01, "{taken} {half_round}");
    assert!(named(&pieces, "Side").cuts().is_empty());
    let lowest = after.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
    assert!(lowest.abs() < 1e-9, "the bottom of the wall is where it was");
    assert!(after.iter().any(|p| (p[1] - 80.0).abs() < 1e-6), "the notch is 20 deep");
}

#[test]
fn a_shallow_notch_is_an_arc_of_a_wider_circle() {
    let pieces = built(&with_handle(Handle::Notch { width: 40.0, depth: 8.0 })).unwrap();
    let after = named(&pieces, "Side").outline();
    let lowest_in_the_notch = after.iter().filter(|p| p[1] > 90.0).map(|p| p[1]).fold(f64::MAX, f64::min);
    assert!((lowest_in_the_notch - 92.0).abs() < 1e-6, "{lowest_in_the_notch}");
    assert!(!crate::makers::screws::crosses_itself(after));
}

#[test]
fn a_notch_too_wide_or_too_deep_is_refused() {
    for (width, depth) in [(200.0, 20.0), (40.0, 90.0), (3.0, 10.0), (40.0, 0.0)] {
        let refused = built(&with_handle(Handle::Notch { width, depth }));
        assert_eq!(refused, Err(MakerProblem::HandlesDontFit { piece: "Side" }), "{width} {depth}");
    }
}

/// Every maker, with each of the assemblies, at its start and, for some, with each length and count at its ends: what is built is
/// closed, is not crossing itself, and has its drills on the piece. A problem is an answer too.
#[test]
fn every_maker_builds_with_screws_bolts_handles_and_fingers_of_a_width_asked() {
    let assemblies = [
        (6.0, Assembly::glued().with_screws(3.5), true),
        (3.0, Assembly::glued().with_screws(M4_HOLE).with_bolts(m4()), true),
        (
            3.0,
            Assembly::glued()
                .with_screws(M4_HOLE)
                .with_bolts(m4())
                .with_finger_width(40.0)
                .with_handle(Handle::HandHole { width: 90.0, height: 28.0 }),
            false,
        ),
        (6.0, Assembly::glued().with_screws(5.5).with_handle(Handle::Raised { width: 90.0, height: 28.0 }), false),
        (6.0, Assembly::glued().with_finger_width(30.0).with_handle(Handle::Notch { width: 40.0, depth: 20.0 }), false),
        (6.0, Assembly::glued().with_stackable(true).with_split_longer_than(250.0), true),
        (3.0, Assembly::glued().with_stackable(true).with_screws(3.5).with_handle(Handle::HandHole { width: 90.0, height: 28.0 }), true),
    ];
    let mut built_with_bolts = 0;
    for (cutter, assembly, at_the_ends) in assemblies {
        let common = common(cutter, assembly);
        for maker in catalogue() {
            let mut runs = vec![("its start".to_string(), Values::starting(maker.settings))];
            // A model that is not jointed with fingers is as it was whatever the assembly: its start will do.
            let changing = maker.settings.iter().filter(|s| {
                at_the_ends && maker.joints.has_fingers() && matches!(s.kind(), SettingKind::Length { .. } | SettingKind::Count { .. })
            });
            for setting in changing {
                for end in ends(setting) {
                    let mut values = Values::starting(maker.settings);
                    values.set(setting, end);
                    runs.push((format!("{} at {end}", setting.key()), values));
                }
            }
            for (at, values) in runs {
                if let Ok(pieces) = maker.pieces(&values, &common) {
                    check_built(maker, &pieces, &format!("{at}, with {assembly:?}"));
                    built_with_bolts += usize::from(assembly.nut().is_some() && at == "its start");
                }
            }
        }
    }
    assert!(built_with_bolts > 5, "bolts were built on {built_with_bolts} models");
}

#[test]
fn a_cutter_too_big_for_the_nuts_refuses_every_jointed_model_and_leaves_the_others_alone() {
    let common = common(6.0, Assembly::glued().with_screws(M4_HOLE).with_bolts(m4()));
    for maker in catalogue() {
        let made = maker.pieces(&Values::starting(maker.settings), &common);
        if maker.joints.has_fingers() {
            // The cutter is too big for the pocket, or the bolts for a low wall: either refuses.
            let refused = matches!(made, Err(MakerProblem::NutSlotsTooNarrow { .. } | MakerProblem::BoltsTooLong));
            assert!(refused, "{}: {made:?}", maker.key);
        } else {
            assert!(made.is_ok(), "{}: {made:?}", maker.key);
        }
    }
}

/// A model says it has fingers when screws change its pieces, and that it has handles when a handle does.
#[test]
fn what_a_model_says_of_its_joints_is_what_the_assemblies_do_to_it() {
    let glued = common(6.0, Assembly::glued());
    let screwed = common(6.0, Assembly::glued().with_screws(3.5));
    let raised = common(6.0, Assembly::glued().with_handle(Handle::Raised { width: 90.0, height: 28.0 }));
    for maker in catalogue() {
        let values = Values::starting(maker.settings);
        let plain = maker.pieces(&values, &glued);
        let holes = |c: &Common| maker.pieces(&values, c).unwrap().iter().map(|p| p.drills().len() + p.cuts().len()).sum::<usize>();
        let before = plain.as_ref().unwrap().iter().map(|p| p.drills().len() + p.cuts().len()).sum::<usize>();
        assert_eq!(holes(&screwed) > before, maker.joints.has_fingers(), "{}", maker.key);
        let handled = maker.pieces(&values, &raised);
        assert_eq!(handled != plain, maker.joints.has_handles(), "{}: {handled:?}", maker.key);
        assert!(!maker.joints.has_handles() || maker.joints == Joints::FingersAndHandles);
    }
}

#[test]
fn handles_that_would_cross_the_slots_of_the_dividers_are_refused_naming_the_wall() {
    let tray = find("compartment_tray").unwrap();
    let hole = with_handle(Handle::HandHole { width: 90.0, height: 28.0 });
    let refused = tray.pieces(&Values::starting(tray.settings), &hole);
    assert_eq!(refused, Err(MakerProblem::HandlesOverSlots { piece: "Front" }));
    // With no divider between its compartments, there is no slot, and the ends take the hole.
    let mut single = Values::starting(tray.settings);
    for key in ["columns", "rows"] {
        single.set(tray.settings.iter().find(|s| s.key() == key).unwrap(), 1.0);
    }
    let pieces = tray.pieces(&single, &hole).unwrap();
    assert_eq!(named(&pieces, "Front").cuts().len(), 1);
    assert_eq!(named(&pieces, "Back").cuts().len(), 1);
    assert!(named(&pieces, "Side").cuts().is_empty());
}

#[test]
fn a_raised_handle_goes_over_the_dividers_slots() {
    let tray = find("compartment_tray").unwrap();
    let pieces = tray.pieces(&Values::starting(tray.settings), &with_handle(Handle::Raised { width: 90.0, height: 28.0 })).unwrap();
    // The slots for the dividers, and the hand hole.
    assert_eq!(named(&pieces, "Front").cuts().len(), 2 + 1);
}

#[test]
fn the_slanted_tray_takes_its_handle_on_the_high_back_only() {
    let tray = find("slanted_tray").unwrap();
    let hole = with_handle(Handle::HandHole { width: 60.0, height: 28.0 });
    let pieces = tray.pieces(&Values::starting(tray.settings), &hole).unwrap();
    let before = tray.pieces(&Values::starting(tray.settings), &common(6.0, Assembly::glued())).unwrap();
    assert_eq!(named(&pieces, "Back").cuts().len(), named(&before, "Back").cuts().len() + 1);
    assert_eq!(named(&pieces, "Front").cuts().len(), named(&before, "Front").cuts().len());
}

#[test]
fn the_assembly_is_part_of_what_a_common_is() {
    let glued = Common::new(18.0, 6.0, 0.1);
    assert_eq!(glued.assembly(), &Assembly::default());
    assert_ne!(glued, glued.with_assembly(Assembly::glued().with_screws(3.5)));
    // Bolts do nothing without screw holes.
    assert_eq!(Assembly::glued().with_bolts(m4()).nut(), None);
    assert_eq!(Assembly::glued().with_screws(3.5).with_bolts(m4()).nut(), Some(m4()));
}

/// A bolt this long, with the M4 nut, as the assembly of a model.
fn bolted(length: f64, handle: Handle) -> Assembly {
    let nut = Nut { length, ..m4() };
    Assembly::glued().with_screws(M4_HOLE).with_bolts(nut).with_handle(handle)
}

/// Whether any line of the outline below its top comes within `near` of the box.
fn outline_meets(outline: &[P], [low, high]: [P; 2], near: f64) -> bool {
    let top = outline.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
    (0..outline.len()).any(|k| {
        let (a, b) = (outline[k], outline[(k + 1) % outline.len()]);
        let (lo, hi) = bounds(&[a, b]);
        lo[1] < top - 1e-6 && lo[0] < high[0] + near && hi[0] > low[0] - near && lo[1] < high[1] + near && hi[1] > low[1] - near
    })
}

/// A hand hole, a raised handle or a notch never comes within a cutter's width of a slot for a nut or a gap of
/// the fingers; when one would, the build is refused saying the handle crosses the slots of the piece.
#[test]
fn handles_keep_a_cutters_width_from_the_slots_of_the_nuts() {
    let handles = [
        Handle::HandHole { width: 90.0, height: 28.0 },
        Handle::Raised { width: 90.0, height: 28.0 },
        Handle::Notch { width: 40.0, depth: 20.0 },
    ];
    let (mut built_count, mut crossing) = (0, 0);
    for handle in handles {
        for (depth, height, length) in [
            (150.0, 100.0, 25.0),
            (150.0, 130.0, 40.0),
            (150.0, 160.0, 40.0),
            (150.0, 200.0, 40.0),
            (200.0, 150.0, 25.0),
            (200.0, 300.0, 30.0),
        ] {
            let mut values = values_with("depth", depth);
            values.set(open_box().settings.iter().find(|s| s.key() == "height").unwrap(), height);
            let made = open_box().pieces(&values, &common(3.0, bolted(length, handle)));
            match made {
                Err(MakerProblem::HandlesOverSlots { piece }) => {
                    assert_eq!(piece, "Side");
                    crossing += 1;
                }
                Err(_) => {}
                Ok(pieces) => {
                    built_count += 1;
                    let side = named(&pieces, "Side");
                    let hand_hole = matches!(handle, Handle::HandHole { .. });
                    for cut in side.cuts().iter().filter(|_| hand_hole) {
                        assert!(!outline_meets(side.outline(), bounds_pair(cut), 3.0), "{handle:?} {depth} {height} {length}");
                    }
                }
            }
        }
    }
    assert!(built_count > 0, "some handles must still be made");
    assert!(crossing > 0, "some handles must be refused for the slots");
}

fn bounds_pair(points: &[P]) -> [P; 2] {
    let (low, high) = bounds(points);
    [low, high]
}

/// A 40 mm bolt's slot in the edge of a 130 mm tall side reaches up to the end of a hand hole: refused, saying so.
#[test]
fn a_hand_hole_that_would_meet_a_slot_for_a_nut_is_refused() {
    let hand_hole = Handle::HandHole { width: 90.0, height: 28.0 };
    let mut values = values_with("depth", 150.0);
    values.set(open_box().settings.iter().find(|s| s.key() == "height").unwrap(), 130.0);
    let made = open_box().pieces(&values, &common(3.0, bolted(40.0, hand_hole)));
    assert_eq!(made, Err(MakerProblem::HandlesOverSlots { piece: "Side" }));
    // Without the bolts the same hole is made.
    let glued = open_box().pieces(&values, &common(3.0, Assembly::glued().with_handle(hand_hole)));
    assert!(glued.is_ok(), "{glued:?}");
}

/// The outline of a piece that crosses itself is refused naming the piece, glued as well as bolted.
#[test]
fn an_outline_that_crosses_itself_is_refused_whatever_the_assembly() {
    let crossing = [[0.0, 0.0], [10.0, 10.0], [10.0, 0.0], [0.0, 10.0]];
    let piece = Piece::new("test piece", crossing.to_vec());
    assert_eq!(crate::makers::screws::outlines_clear(&[piece]), Err(MakerProblem::OutlineCrosses { piece: "test piece" }));
    let mut values = values_with("depth", 150.0);
    values.set(open_box().settings.iter().find(|s| s.key() == "height").unwrap(), 130.0);
    let bolted_too_wide = open_box().pieces(&values, &common(3.0, bolted(40.0, Handle::None)));
    assert!(matches!(bolted_too_wide, Err(MakerProblem::OutlineCrosses { piece: "Side" })), "{bolted_too_wide:?}");
}

/// A tall tray has room above the tabs of its dividers: the hand hole is lifted over them, a cutter's width of
/// wood below the top, and is made at the first try.
#[test]
fn a_hand_hole_goes_above_the_divider_slots_when_the_wall_is_tall_enough() {
    let tray = find("compartment_tray").unwrap();
    let hole = with_handle(Handle::HandHole { width: 90.0, height: 28.0 });
    let mut values = Values::starting(tray.settings);
    values.set(tray.settings.iter().find(|s| s.key() == "height").unwrap(), 260.0);
    let pieces = tray.pieces(&values, &hole).unwrap();
    let front = named(&pieces, "Front");
    let glued = tray.pieces(&values, &common(6.0, Assembly::glued())).unwrap();
    let slots = named(&glued, "Front").cuts().len();
    assert_eq!(front.cuts().len(), slots + 1);
    let slot_top = named(&glued, "Front").cuts().iter().map(|c| bounds(c).1[1]).fold(f64::MIN, f64::max);
    let found = front.cuts().iter().map(|c| bounds(c)).max_by(|a, b| a.1[1].total_cmp(&b.1[1])).unwrap();
    assert!(found.0[1] >= slot_top + 6.0 - 1e-6, "{found:?} over {slot_top}");
    assert!(found.1[1] <= 260.0 - 6.0 + 1e-6, "{found:?}");
}
