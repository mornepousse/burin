//! Half a box: a base and a back plate at a right angle, held together by fingers and braced by triangular supports
//! whose tabs go through slots in both. A bookend, a hanging shelf, a corner to lean things in.

use crate::boxes::edge::{Edge, EdgeSide};
use crate::boxes::outline::finished;
use crate::geom::P;
use crate::makers::home::carcass::fingers;
use crate::makers::joints::{board_fits, gaps_fit, jointed};
use crate::makers::storage::slot::slot;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// Where a support's tab starts and ends along each of its two legs, as shares of the leg.
const TAB_FROM: f64 = 1.0 / 3.0;
const TAB_TO: f64 = 2.0 / 3.0;

/// The settings; lengths in mm, the outside of the plates.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width", 200.0, 100.0, 1000.0),
    Setting::length("depth", "Depth of the base", 150.0, 90.0, 600.0),
    Setting::length("height", "Height of the back", 150.0, 90.0, 600.0),
    Setting::count("supports", "Supports", 2, 1, 8),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "half_box",
    family: Family::Boxes,
    name: "Half Box",
    about:
        "A base and a back at a right angle with triangular supports between them: a bookend, a shelf to hang, a corner to lean things in.",
    settings: SETTINGS,
    joints: Joints::Fingers,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The base, the back and the supports.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let t = common.thickness();
    let (width, depth, height) = (values.get("width"), values.get("depth"), values.get("height"));
    board_fits(&[width, depth, height], common)?;
    let x = fingers(width, common)?;
    gaps_fit(&[x], common)?;
    let places = support_places(width, values.count("supports"), common)?;
    let (leg, upright) = (depth - t, height - t);
    let tabs = [[leg * TAB_FROM, leg * TAB_TO], [upright * TAB_FROM, upright * TAB_TO]];
    if tabs.iter().any(|tab| tab[0] < common.cutter() || tab[1] - tab[0] < common.cutter()) {
        return Err(MakerProblem::NoRoom { what: "Too small for the tabs of the supports" });
    }
    let (open, keeps, gives) = (|length: f64| Edge::plain(length, t), EdgeSide::Keeps, EdgeSide::Gives);
    let base = jointed("Base", &[open(width), open(depth), x.side(gives), open(depth)], common);
    let back = jointed("Back", &[x.side(keeps), open(height), open(width), open(height)], common);
    let on_base = slot_at(&places, depth - t - leg / 2.0, tabs[0], common);
    let on_back = slot_at(&places, t + upright / 2.0, tabs[1], common);
    let brace = Piece::new("Support", support_outline([leg, upright], tabs, common)).copies(places.len());
    Ok(vec![on_base(base), on_back(back), brace])
}

/// Where the supports stand along the width: one in the middle, or spread from a margin to the other, with room for
/// the slots between them.
fn support_places(width: f64, count: usize, common: &Common) -> Result<Vec<f64>, MakerProblem> {
    let margin = common.thickness() + common.cutter();
    if count == 1 {
        return Ok(vec![width / 2.0]);
    }
    let step = (width - 2.0 * margin) / (count - 1) as f64;
    if step < common.thickness() + 2.0 * common.cutter() {
        return Err(MakerProblem::NoRoom { what: "Too many supports for the width" });
    }
    Ok((0..count).map(|k| margin + step * k as f64).collect())
}

/// What adds a slot for the tab of each support to a plate: at these places along its width, centred `at` along its
/// other direction, as long as the tab with the play.
fn slot_at(places: &[f64], at: f64, tab: [f64; 2], common: &Common) -> impl Fn(Piece) -> Piece {
    let size = [common.thickness() + common.play(), tab[1] - tab[0] + common.play()];
    let slots: Vec<Vec<P>> = places.iter().map(|x| slot([*x, at], size, common.relief())).collect();
    move |piece| slots.iter().fold(piece, |piece, cut| piece.with_cut(cut.clone()))
}

/// A support: a right triangle whose legs are the length of the base and the height of the back, each with a tab, as
/// thick as a board, that goes through a slot in the plate under or behind it. The tabs are the middle third of each leg.
fn support_outline([leg, upright]: [f64; 2], tabs: [[f64; 2]; 2], common: &Common) -> Vec<P> {
    let t = common.thickness();
    let ([a0, a1], [b0, b1]) = (tabs[0], tabs[1]);
    // The corner where the base meets the back is the origin; the tabs stand out under the base and behind the back.
    let corners: Vec<P> =
        vec![[0.0, 0.0], [a0, 0.0], [a0, -t], [a1, -t], [a1, 0.0], [leg, 0.0], [0.0, upright], [0.0, b1], [-t, b1], [-t, b0], [0.0, b0]];
    let moved: Vec<P> = corners.iter().map(|p| [p[0] + t, p[1] + t]).collect();
    finished(&moved, common.relief())
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named, size_of};
    use super::*;
    use crate::geom::signed_area;
    use crate::makers::find;
    use crate::makers::tests::fingers::{fingers_at, interlock};

    #[test]
    fn it_is_in_the_catalogue() {
        assert!(find("half_box").is_some_and(|m| m.family == Family::Boxes));
    }

    #[test]
    fn two_supports_make_a_base_a_back_and_two_supports() {
        let pieces = built(&MAKER, &[]).unwrap();
        assert_eq!(pieces.iter().map(|p| (p.name(), p.count())).collect::<Vec<_>>(), [("Base", 1), ("Back", 1), ("Support", 2)]);
    }

    #[test]
    fn the_supports_are_as_many_as_asked_and_each_has_a_slot_in_both_plates() {
        for count in [1.0, 3.0, 5.0] {
            let pieces = built(&MAKER, &[("supports", count), ("width", 400.0)]).unwrap();
            assert_eq!(named(&pieces, "Support").count(), count as usize);
            assert_eq!(named(&pieces, "Base").cuts().len(), count as usize);
            assert_eq!(named(&pieces, "Back").cuts().len(), count as usize);
        }
    }

    #[test]
    fn the_plates_are_the_size_asked() {
        let pieces = built(&MAKER, &[]).unwrap();
        assert_eq!(size_of(named(&pieces, "Base").outline()), [200.0, 150.0]);
        assert_eq!(size_of(named(&pieces, "Back").outline()), [200.0, 150.0]);
    }

    #[test]
    fn the_base_and_the_back_have_fingers_facing() {
        let pieces = built(&MAKER, &[("width", 300.0)]).unwrap();
        let (base, back) = (named(&pieces, "Base"), named(&pieces, "Back"));
        interlock(&fingers_at(back.outline(), 1, 0.0), &fingers_at(base.outline(), 1, 150.0), [0.0, 300.0], 0.2);
    }

    #[test]
    fn a_support_is_a_triangle_with_the_legs_the_base_and_back_leave() {
        let pieces = built(&MAKER, &[]).unwrap();
        let support = named(&pieces, "Support");
        assert!(signed_area(support.outline()) > 0.0);
        // Its legs are 132 and 132 long, with a board of tab beyond each.
        assert_eq!(size_of(support.outline()), [132.0 + 18.0, 132.0 + 18.0]);
    }

    #[test]
    fn the_tabs_go_through_slots_as_long_as_they_are_with_the_play() {
        let pieces = built(&MAKER, &[]).unwrap();
        let [width, length] = size_of(&named(&pieces, "Base").cuts()[0]);
        // A slot a board wide with the play, and a third of the leg long with it.
        // The corners are cleared for the cutter, which adds a little on each side.
        assert!((width - 18.2).abs() < 2.0 && (length - (132.0 / 3.0 + 0.2)).abs() < 2.0, "{width} {length}");
    }

    #[test]
    fn too_many_supports_for_the_width_are_refused() {
        let refused = built(&MAKER, &[("width", 100.0), ("supports", 8.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }
}
