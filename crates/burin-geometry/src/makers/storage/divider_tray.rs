//! A tray whose dividers slide into grooves in its side walls: they can be taken out and put back
//! anywhere, to make the compartments the size of what is kept.

use super::frame::Frame;
use super::layout::{compartment, dividers_at};
use super::partition::Partition;
use super::walls::{HandleWalls, Walls};
use crate::geom::rect;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// How far up a divider's ears start, in cutters: clear of the round corner a cutter leaves at the foot of a groove.
const EAR_START: f64 = 0.5;
/// How much higher than half a cutter the ears start, in mm.
const EAR_CLEARANCE: f64 = 0.5;

/// The tray's settings; lengths in mm, the outside sizes of the walls.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width", 200.0, 70.0, 2000.0),
    Setting::length("depth", "Depth", 150.0, 115.0, 2000.0),
    Setting::length("height", "Height", 90.0, 70.0, 600.0),
    Setting::count("dividers", "Dividers", 3, 1, 20),
    Setting::length("groove", "Groove depth", 6.0, 2.0, 12.0),
    Setting::length("grip", "Grip hole", 30.0, 0.0, 150.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "divider_tray",
    family: Family::Storage,
    name: "Divider Tray",
    about: "A tray with loose dividers that slide into grooves in its sides, with a hole to lift each out by.",
    settings: SETTINGS,
    joints: Joints::FingersAndHandles,
    stackable: true,
    assembly: Assembly::glued(),
    build,
};

/// The floor and walls, with a groove in each side for every divider, and the dividers.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (w, d, h) = (values.get("width"), values.get("depth"), values.get("height"));
    let (count, groove) = (values.count("dividers"), values.get("groove"));
    let t = common.thickness();
    let walls = Walls::new(&Frame::flat([w, d, h]), common)?;
    if groove > t - common.cutter() {
        return Err(MakerProblem::NoRoom { what: "The grooves are too deep for the board" });
    }
    if compartment(d, t, count) < common.cutter() {
        return Err(MakerProblem::NoRoom { what: "Too many dividers for the tray" });
    }
    let places = dividers_at(d, t, count);
    let slot = t + common.play();
    let grooves: Vec<_> = places.iter().map(|at| rect([*at, (t + h) / 2.0], slot, h - t, 0.0)).collect();
    let deep = groove + common.play();
    let with_grooves = move |piece: Piece| grooves.iter().fold(piece, |piece, groove| piece.with_pocket(groove.clone(), deep));
    let mut pieces = walls.on_side(with_grooves).with_handles(HandleWalls::Ends).into_pieces()?;
    let inner = h - t;
    let length = w - 2.0 * t + 2.0 * groove;
    let ears = [common.cutter() * EAR_START + EAR_CLEARANCE, inner];
    let divider = Partition::new("Divider", length, vec![[0.0, inner], [length, inner]]).with_ears(ears, groove);
    pieces.push(divider.with_grip(values.get("grip")).piece(common).copies(count));
    Ok(pieces)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn common() -> Common {
        Common::new(18.0, 6.0, 0.2)
    }

    /// The pieces for these values at their start but for `changes`.
    fn made(changes: &[(&str, f64)]) -> Result<Vec<Piece>, MakerProblem> {
        let mut values = Values::starting(SETTINGS);
        for (key, v) in changes {
            values.set(SETTINGS.iter().find(|s| s.key() == *key).unwrap(), *v);
        }
        MAKER.pieces(&values, &common())
    }

    fn named<'a>(pieces: &'a [Piece], name: &str) -> &'a Piece {
        pieces.iter().find(|p| p.name() == name).unwrap()
    }

    #[test]
    fn the_side_has_a_groove_for_each_divider_and_the_dividers_are_loose() {
        let pieces = made(&[]).unwrap();
        assert_eq!(named(&pieces, "Side").pockets().len(), 3);
        assert_eq!(named(&pieces, "Divider").count(), 3);
        assert!(named(&pieces, "Front").pockets().is_empty());
    }

    #[test]
    fn a_divider_reaches_into_the_grooves_by_their_depth() {
        let pieces = made(&[("groove", 8.0)]).unwrap();
        assert_eq!(named(&pieces, "Divider").size()[0], 200.0 - 36.0 + 16.0);
        let (_, depth) = &named(&pieces, "Side").pockets()[0];
        assert!((depth - 8.2).abs() < 1e-9, "{depth}");
    }

    #[test]
    fn the_grooves_are_a_board_wide_and_evenly_spaced() {
        let pieces = made(&[("dividers", 2.0)]).unwrap();
        let side = named(&pieces, "Side");
        let centres: Vec<f64> = side
            .pockets()
            .iter()
            .map(|(outline, _)| {
                let (lo, hi) = outline.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p[0]), hi.max(p[0])));
                assert!((hi - lo - 18.2).abs() < 1e-9);
                (lo + hi) / 2.0
            })
            .collect();
        assert!((centres[1] - centres[0] - (150.0 - 36.0 + 18.0) / 3.0).abs() < 1e-9, "{centres:?}");
    }

    #[test]
    fn the_grip_hole_is_in_every_divider_unless_it_is_nought() {
        assert_eq!(named(&made(&[]).unwrap(), "Divider").cuts().len(), 1);
        assert!(named(&made(&[("grip", 0.0)]).unwrap(), "Divider").cuts().is_empty());
    }

    #[test]
    fn grooves_too_deep_for_the_board_are_refused() {
        let refused = MAKER.pieces(&Values::starting(SETTINGS), &Common::new(10.0, 6.0, 0.2));
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }
}
