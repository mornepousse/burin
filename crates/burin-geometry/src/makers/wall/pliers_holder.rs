//! A bar for pliers on the wall: two brackets stand out of a back board and a bar stands across their
//! ends, on edge, with a notch in its top for each pair of pliers to hang by. The brackets are held by tabs
//! through slots in the back, the bar by tabs through slots in the brackets.

use super::back::{level, Back, SIDE};
use super::hanging::{Hanging, HANG_HOLE, HANG_SINK};
use super::rib::Rib;
use super::room::cutter_fits;
use crate::makers::storage::slot::slot;
use crate::makers::storage::tabbed::{Side, Tabbed};
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The board left between the bar and the end of a bracket, in mm.
const BAR_EDGE: f64 = 10.0;
/// The board left under the bottom of a notch, and between two notches, in mm.
const WOOD_LEFT: f64 = 10.0;

/// The holder's settings; lengths in mm. The space is from the middle of one notch to the middle of the next.
const SETTINGS: &[Setting] = &[
    Setting::count("pliers", "Pliers", 4, 1, 10),
    Setting::length("space", "Space between pliers", 60.0, 30.0, 150.0),
    Setting::length("notch", "Width of a notch", 14.0, 8.75, 40.0),
    Setting::length("notch_depth", "Depth of a notch", 20.0, 8.0, 60.0),
    Setting::length("reach", "Distance from the wall to the bar", 70.0, 40.0, 200.0),
    Setting::length("bar", "Height of the bar", 60.0, 30.0, 150.0),
    HANG_HOLE,
    HANG_SINK,
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "pliers_holder",
    family: Family::Wall,
    name: "Pliers Holder",
    about: "A bar held away from the wall by two brackets, with a notch in its top for each pair of pliers to hang by.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The back, the brackets and the bar.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (t, play) = (common.thickness(), common.play());
    let (space, notch, notch_depth) = (values.get("space"), values.get("notch"), values.get("notch_depth"));
    let (reach, bar) = (values.get("reach"), values.get("bar"));
    let pliers = values.count("pliers");
    cutter_fits("A notch", notch, common)?;
    if space < notch + WOOD_LEFT || notch_depth > bar - WOOD_LEFT {
        return Err(MakerProblem::NoRoom { what: "The notches don't fit the bar" });
    }
    if reach < t + 2.0 * BAR_EDGE {
        return Err(MakerProblem::NoRoom { what: "The brackets are too short for the bar" });
    }
    let length = pliers as f64 * space;
    let tab_height = bar / 2.0;
    // The bar's slot in a bracket, as drawn from the wall.
    let bar_at = reach - BAR_EDGE - (t + play) / 2.0;
    let bracket = Rib::new("Bracket", vec![[0.0, 0.0], [reach, 0.0], [reach, bar], [0.0, bar]]);
    let slot_in_bracket = slot(bracket.on_piece([bar_at, bar / 2.0], common), [t + play, tab_height + play], common.relief());
    let slot_width = t + play;
    let left = SIDE + slot_width / 2.0;
    let apart = length + t;
    let width = 2.0 * SIDE + slot_width + apart;
    let cuts = vec![bracket.slot_in_back(left, level(0.0), common), bracket.slot_in_back(left + apart, level(0.0), common)];
    let back = Back::new(width, bar).with_cuts(cuts).piece(&Hanging::of(values), common)?;
    let mut bar_board = Tabbed::new(length, bar).tab(Side::Left, (bar - tab_height) / 2.0, (bar + tab_height) / 2.0, t).tab(
        Side::Right,
        (bar - tab_height) / 2.0,
        (bar + tab_height) / 2.0,
        t,
    );
    for k in 0..pliers {
        let middle = (k as f64 + 0.5) * space;
        bar_board = bar_board.notch(Side::Top, middle - notch / 2.0, middle + notch / 2.0, notch_depth);
    }
    let bar_piece = Piece::new("Bar", bar_board.outline(common.relief()));
    Ok(vec![back, bracket.piece(common).with_cut(slot_in_bracket).copies(2), bar_piece])
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, middle_of, named};
    use super::*;

    #[test]
    fn two_brackets_and_a_bar_with_a_notch_for_each_pair_of_pliers() {
        let pieces = built(&MAKER, &[("pliers", 3.0)]).unwrap();
        assert_eq!(named(&pieces, "Bracket").count(), 2);
        assert_eq!(named(&pieces, "Back").cuts().len(), 2);
        assert_eq!(named(&pieces, "Bracket").cuts().len(), 1);
        // The bar's top is cut into at each notch: three notches break it into four stretches.
        let top = named(&pieces, "Bar").outline().iter().map(|p| p[1]).fold(f64::MIN, f64::max);
        let on_top = named(&pieces, "Bar").outline().iter().filter(|p| (p[1] - top).abs() < 1e-9).count();
        assert_eq!(on_top, 2 * 4, "{on_top}");
    }

    #[test]
    fn the_bar_is_as_long_as_the_space_for_each_pair_and_the_brackets_stand_a_bar_apart() {
        let pieces = built(&MAKER, &[("pliers", 5.0), ("space", 50.0)]).unwrap();
        assert_eq!(named(&pieces, "Bar").size()[0], 250.0 + 2.0 * 18.0);
        let back = named(&pieces, "Back");
        let apart = middle_of(&back.cuts()[1])[0] - middle_of(&back.cuts()[0])[0];
        assert!((apart - 268.0).abs() < 1e-3, "{apart}");
    }

    #[test]
    fn notches_too_close_together_are_refused() {
        let refused = built(&MAKER, &[("space", 30.0), ("notch", 25.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }
}
