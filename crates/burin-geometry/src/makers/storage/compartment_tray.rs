//! A tray cut into compartments by dividers in both directions.
//!
//! The dividers stand across the tray from one wall to the opposite one, a tab at each end going
//! through a slot in the wall. Where one crosses another, the first is notched from the top and the
//! second from the bottom, halfway each, so the two lock together.

use super::frame::Frame;
use super::layout::{compartment, dividers_at};
use super::partition::Partition;
use super::slot::{slots_along, with_cuts};
use super::walls::{HandleWalls, Walls};
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The part of a divider's height, from its bottom, where its end tabs begin and end.
const TAB_SPAN: [f64; 2] = [0.25, 0.75];

/// The tray's settings; lengths in mm, the outside sizes of the walls.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width", 200.0, 90.0, 2000.0),
    Setting::length("depth", "Depth", 150.0, 70.0, 2000.0),
    Setting::length("height", "Height", 90.0, 70.0, 600.0),
    Setting::count("columns", "Compartments across", 3, 1, 12),
    Setting::count("rows", "Compartments from front to back", 2, 1, 12),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "compartment_tray",
    family: Family::Storage,
    name: "Compartment Tray",
    about: "A tray cut into compartments by dividers that cross each other, each slotted into the walls.",
    settings: SETTINGS,
    joints: Joints::FingersAndHandles,
    stackable: true,
    assembly: Assembly::glued(),
    build,
};

/// The floor and walls, and a divider for each line between two compartments.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (w, d, h) = (values.get("width"), values.get("depth"), values.get("height"));
    let (columns, rows) = (values.count("columns"), values.count("rows"));
    let t = common.thickness();
    let walls = Walls::new(&Frame::flat([w, d, h]), common)?;
    if compartment(w, t, columns - 1).min(compartment(d, t, rows - 1)) < common.cutter() {
        return Err(MakerProblem::NoRoom { what: "Too many compartments for the tray" });
    }
    let (xs, ys) = (dividers_at(w, t, columns - 1), dividers_at(d, t, rows - 1));
    let inner = h - t;
    let tab = [inner * TAB_SPAN[0], inner * TAB_SPAN[1]];
    let (across, along) = (slots_along(&xs, [t + tab[0], t + tab[1]], common), slots_along(&ys, [t + tab[0], t + tab[1]], common));
    let walls = walls.on_ends(with_cuts(across)).on_side(with_cuts(along)).with_handles(HandleWalls::Ends);
    let mut pieces = walls.into_pieces()?;
    let top = |length: f64| vec![[0.0, inner], [length, inner]];
    let lengthwise = ys.iter().fold(Partition::new("Lengthwise Divider", d, top(d)), |p, y| p.with_notch_above(*y, inner / 2.0));
    let crosswise = xs.iter().fold(Partition::new("Crosswise Divider", w, top(w)), |p, x| p.with_notch_below(*x, inner / 2.0));
    for (divider, count) in [(lengthwise, xs.len()), (crosswise, ys.len())] {
        if count > 0 {
            pieces.push(divider.with_ears(tab, t).piece(common).copies(count));
        }
    }
    Ok(pieces)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::makers::tests::fingers::{fingers_at, interlock};

    /// The play the tests leave in the joints, in mm.
    const PLAY: f64 = 0.2;

    fn common() -> Common {
        Common::new(18.0, 6.0, PLAY)
    }

    /// The values at their start but for these.
    fn values(changes: &[(&str, f64)]) -> Values {
        let mut values = Values::starting(SETTINGS);
        for (key, v) in changes {
            let setting = SETTINGS.iter().find(|s| s.key() == *key).unwrap();
            values.set(setting, *v);
        }
        values
    }

    /// The pieces for these values.
    fn made(changes: &[(&str, f64)]) -> Vec<Piece> {
        MAKER.pieces(&values(changes), &common()).unwrap()
    }

    fn named<'a>(pieces: &'a [Piece], name: &str) -> &'a Piece {
        pieces.iter().find(|p| p.name() == name).unwrap()
    }

    #[test]
    fn three_columns_and_two_rows_have_two_and_one_dividers() {
        let pieces = made(&[]);
        assert_eq!(named(&pieces, "Lengthwise Divider").count(), 2);
        assert_eq!(named(&pieces, "Crosswise Divider").count(), 1);
        assert_eq!(pieces.iter().map(Piece::count).sum::<usize>(), 5 + 2 + 1);
    }

    #[test]
    fn one_compartment_has_no_dividers() {
        let pieces = made(&[("columns", 1.0), ("rows", 1.0)]);
        assert_eq!(pieces.iter().map(Piece::name).collect::<Vec<_>>(), ["Floor", "Front", "Back", "Side"]);
    }

    #[test]
    fn the_walls_have_a_slot_for_every_divider_tab() {
        let pieces = made(&[("columns", 4.0), ("rows", 3.0)]);
        assert_eq!(named(&pieces, "Front").cuts().len(), 3);
        assert_eq!(named(&pieces, "Back").cuts().len(), 3);
        assert_eq!(named(&pieces, "Side").cuts().len(), 2);
    }

    #[test]
    fn the_dividers_are_as_long_as_the_tray_outside() {
        let pieces = made(&[]);
        assert_eq!(named(&pieces, "Lengthwise Divider").size()[0], 150.0);
        assert_eq!(named(&pieces, "Crosswise Divider").size()[0], 200.0);
    }

    #[test]
    fn crossing_dividers_are_notched_from_opposite_sides_halfway() {
        let pieces = made(&[]);
        let (lengthwise, crosswise) = (named(&pieces, "Lengthwise Divider"), named(&pieces, "Crosswise Divider"));
        let (inner, relief) = (90.0 - 18.0, common().relief());
        // Between the end tabs: the lowest point of the first, not on its bottom edge, is where its notch from the top stops.
        let between =
            |piece: &Piece| piece.outline().iter().filter(|p| p[0] > 30.0 && p[0] < piece.size()[0] - 30.0).cloned().collect::<Vec<_>>();
        let lowest = between(lengthwise).iter().map(|p| p[1]).filter(|y| *y > 1.0).fold(f64::MAX, f64::min);
        assert!((inner / 2.0 - relief - 1.0..=inner / 2.0).contains(&lowest), "{lowest}");
        let highest = between(crosswise).iter().map(|p| p[1]).filter(|y| *y < inner - 1.0).fold(f64::MIN, f64::max);
        assert!((inner / 2.0..=inner / 2.0 + relief + 1.0).contains(&highest), "{highest}");
    }

    #[test]
    fn the_walls_meet_the_floor_and_each_other_with_fingers_facing() {
        let pieces = made(&[("columns", 1.0), ("rows", 1.0), ("width", 300.0), ("depth", 250.0), ("height", 250.0)]);
        let (floor, front, side) = (named(&pieces, "Floor"), named(&pieces, "Front"), named(&pieces, "Side"));
        assert_eq!((front.size(), side.size()), ([300.0, 250.0], [250.0, 250.0]));
        // The front's bottom edge and the floor's front edge.
        interlock(&fingers_at(front.outline(), 1, 0.0), &fingers_at(floor.outline(), 1, 0.0), [0.0, 300.0], PLAY);
        // The side's front edge and the front's side edge, from the floor up.
        interlock(&fingers_at(side.outline(), 0, 0.0), &fingers_at(front.outline(), 0, 0.0), [0.0, 250.0], PLAY);
    }

    #[test]
    fn a_tray_too_low_for_the_cutter_is_refused_not_drawn_crossing_itself() {
        // With a 12 mm cutter the reliefs in the corners of three fingers on a 70 mm wall would overlap.
        let refused = MAKER.pieces(&values(&[("height", 70.0)]), &Common::new(18.0, 12.0, PLAY));
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
        assert!(MAKER.pieces(&values(&[("height", 70.0)]), &common()).is_ok());
    }

    #[test]
    fn a_tray_too_small_for_its_compartments_is_refused() {
        let refused = MAKER.pieces(&values(&[("width", 60.0), ("columns", 12.0)]), &common());
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }
}
