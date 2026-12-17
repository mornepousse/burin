//! Pieces longer than a limit are cut across their length into parts joined by dovetails.

use super::every_maker::{check_built, ends};
use crate::geom::{area_of, boolean, signed_area, BoolOp, Path, P};
use crate::makers::dovetail::Dovetail;
use crate::makers::joints::narrowest_finger;
use crate::makers::split::split_long_pieces;
use crate::makers::{catalogue, find, Assembly, Common, MakerProblem, Piece, SettingKind, Values};

const PLAY: f64 = 0.2;
const T: f64 = 18.0;

fn splitting(limit: f64, cutter: f64) -> Common {
    Common::new(T, cutter, PLAY).with_assembly(Assembly::glued().with_split_longer_than(limit))
}

fn shelf_values(width: f64) -> Values {
    let maker = find("storage_shelf").unwrap();
    let mut values = Values::starting(maker.settings);
    values.set(maker.settings.iter().find(|s| s.key() == "width").unwrap(), width);
    values
}

fn named<'a>(pieces: &'a [Piece], name: &str) -> &'a Piece {
    pieces
        .iter()
        .find(|p| p.name() == name)
        .unwrap_or_else(|| panic!("no {name} in {:?}", pieces.iter().map(Piece::name).collect::<Vec<_>>()))
}

fn area(piece: &Piece) -> f64 {
    signed_area(piece.outline()).abs()
}

/// A plain rectangle of this width and height.
fn plank(width: f64, height: f64) -> Piece {
    Piece::new("Plank", vec![[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]])
}

/// The area the two pieces share.
fn shared(one: &Piece, other: &Piece) -> f64 {
    let (a, b) = (Path::closed(one.outline().to_vec()), Path::closed(other.outline().to_vec()));
    boolean(&[a], &[b], BoolOp::Intersect).iter().map(|p| area_of(p).abs()).sum()
}

#[test]
fn a_shelf_900_wide_split_at_600_has_its_long_pieces_in_two_parts_none_longer_than_600() {
    let maker = find("storage_shelf").unwrap();
    let whole = maker.pieces(&shelf_values(900.0), &Common::new(T, 6.0, PLAY)).unwrap();
    let parts = maker.pieces(&shelf_values(900.0), &splitting(600.0, 6.0)).unwrap_or_else(|why| panic!("{why:?}"));
    check_built(maker, &parts, "split");
    assert_eq!(named(&parts, "Floor part 1/2").count(), named(&whole, "Floor").count());
    assert!(parts.iter().any(|p| p.name() == "Shelf part 2/2"));
    for piece in &parts {
        assert!(piece.size()[0].max(piece.size()[1]) <= 600.0 + 1e-6, "{} is {:?}", piece.name(), piece.size());
    }
}

#[test]
fn a_piece_under_the_limit_is_untouched() {
    let maker = find("storage_shelf").unwrap();
    let whole = maker.pieces(&shelf_values(900.0), &Common::new(T, 6.0, PLAY)).unwrap();
    let parts = maker.pieces(&shelf_values(900.0), &splitting(600.0, 6.0)).unwrap();
    assert_eq!(named(&parts, "Side"), named(&whole, "Side"));
}

/// The parts of a shelf's floor put back together: they overlap nowhere, and the wood they hold is the piece's but for
/// the play along the joint and the cutter's reliefs.
#[test]
fn the_parts_put_back_together_rebuild_the_piece_within_the_play() {
    let maker = find("storage_shelf").unwrap();
    // A cutter of 1: its reliefs are small, so what is left of the difference is the play's.
    let whole = maker.pieces(&shelf_values(900.0), &Common::new(T, 1.0, PLAY)).unwrap();
    let parts = maker.pieces(&shelf_values(900.0), &splitting(600.0, 1.0)).unwrap();
    let (one, two) = (named(&parts, "Floor part 1/2"), named(&parts, "Floor part 2/2"));
    assert!(shared(one, two) < 0.5, "the parts overlap by {}", shared(one, two));
    let lost = area(named(&whole, "Floor")) - area(one) - area(two);
    let height = named(&whole, "Floor").size()[1];
    assert!(lost >= -0.5, "the parts hold {lost} more than the piece");
    assert!(lost <= PLAY * 3.0 * height, "{lost} mm2 of the piece is lost, more than the play along the joint");
}

#[test]
fn each_tail_is_two_narrowest_fingers_wide_and_fits_its_socket() {
    let common = splitting(400.0, 6.0);
    let dovetail = Dovetail::new(&common);
    let row = dovetail.row([0.0, 200.0], 300.0).unwrap();
    let narrowest = narrowest_finger(&common);
    for [foot_low, tip_low, tip_high, foot_high] in row.tail_shapes() {
        assert!(foot_high[1] - foot_low[1] >= 2.0 * narrowest - 1e-9, "a tail {} wide at its foot", foot_high[1] - foot_low[1]);
        assert!(tip_high[1] - tip_low[1] > foot_high[1] - foot_low[1], "a tail is wider at its tip");
    }
    assert!(row.pins() >= narrowest - 1e-9, "pins of {} between the sockets", row.pins());
    // The piece cut: a tail's tip is not in the other part's wood.
    let plain = split_long_pieces(vec![plank(700.0, 200.0)], &common).unwrap();
    assert_eq!(plain.len(), 2);
    assert!(shared(&plain[0], &plain[1]) < 0.5);
    let slit = area(&plank(700.0, 200.0)) - area(&plain[0]) - area(&plain[1]);
    assert!(slit > 0.0 && slit < 2.0 * PLAY * 3.0 * 200.0 + 1000.0, "{slit}");
}

#[test]
fn the_inside_corners_of_the_tails_and_sockets_are_cleared_for_the_cutter() {
    let common = splitting(400.0, 6.0);
    let parts = split_long_pieces(vec![plank(700.0, 200.0)], &common).unwrap();
    let row = Dovetail::new(&common).row([0.0, 200.0], 350.0).unwrap();
    let on_outline = |piece: &Piece, p: P| piece.outline().iter().any(|q| (q[0] - p[0]).abs() < 0.5 && (q[1] - p[1]).abs() < 0.5);
    // A tail's foot corners are inside corners of the first part: a relief takes their place.
    let [foot_low, ..] = row.tail_shapes()[0];
    let nearest = parts[0].outline().iter().map(|q| (q[0] - foot_low[0]).hypot(q[1] - foot_low[1])).fold(f64::MAX, f64::min);
    assert!(nearest > 0.01 || !on_outline(&parts[0], foot_low), "the corner is left square");
    assert!(parts[0].outline().len() > 4 + 4 * row.count() + 2, "{} points", parts[0].outline().len());
}

#[test]
fn a_tall_piece_is_split_across_its_height_the_same_way() {
    let parts = split_long_pieces(vec![plank(200.0, 700.0).copies(2)], &splitting(400.0, 6.0)).unwrap();
    assert_eq!(parts.iter().map(Piece::name).collect::<Vec<_>>(), ["Plank part 1/2", "Plank part 2/2"]);
    assert!(parts.iter().all(|p| p.count() == 2 && signed_area(p.outline()) > 0.0));
    assert!(parts.iter().all(|p| p.size()[1] <= 400.0 && p.size()[0] == 200.0), "{:?}", parts.iter().map(Piece::size).collect::<Vec<_>>());
    assert!(shared(&parts[0], &parts[1]) < 0.5);
}

#[test]
fn a_piece_too_narrow_for_a_dovetail_is_refused_naming_it() {
    let refused = split_long_pieces(vec![plank(700.0, 40.0)], &splitting(400.0, 6.0));
    assert_eq!(refused, Err(MakerProblem::SplitTooNarrow { piece: "Plank" }));
}

#[test]
fn a_piece_with_no_clear_line_is_refused_naming_it() {
    let maker = find("storage_shelf").unwrap();
    let refused = maker.pieces(&shelf_values(900.0), &splitting(280.0, 6.0));
    assert_eq!(refused, Err(MakerProblem::SplitBlocked { piece: "Back" }));
}

#[test]
fn a_limit_that_is_not_a_length_is_refused_and_nothing_stops() {
    for limit in [0.0, -5.0, f64::NAN] {
        assert!(matches!(split_long_pieces(vec![plank(700.0, 200.0)], &splitting(limit, 6.0)), Err(MakerProblem::NoRoom { .. })));
    }
}

#[test]
fn every_model_builds_with_the_pieces_split_at_150_or_says_why_not() {
    let mut split = 0;
    for maker in catalogue() {
        let mut runs = vec![Values::starting(maker.settings)];
        for setting in maker.settings.iter().filter(|s| matches!(s.kind(), SettingKind::Length { .. } | SettingKind::Count { .. })) {
            for end in ends(setting) {
                let mut values = Values::starting(maker.settings);
                values.set(setting, end);
                runs.push(values);
            }
        }
        for values in runs {
            if let Ok(pieces) = maker.pieces(&values, &splitting(150.0, 6.0)) {
                check_built(maker, &pieces, "split at 150");
                split += pieces.iter().filter(|p| p.name().contains(" part ")).count();
            }
        }
    }
    assert!(split > 4, "{split} parts");
}

#[test]
fn the_name_of_a_part_says_its_piece_and_its_place() {
    let parts = split_long_pieces(vec![plank(700.0, 200.0)], &splitting(400.0, 6.0)).unwrap();
    assert_eq!(crate::makers::part_of(parts[1].name()), Some(("Plank", "2/2")));
    assert_eq!(crate::makers::part_of("Side"), None);
    assert_eq!(crate::makers::part_of("Back part"), None);
}
