//! A dice tower: dice dropped in at the top bounce down ramps that slope one way, then the other, and come out
//! at the foot of the front into a tray. The tower is a floor and four walls jointed with fingers, the front
//! wall raised so the foot of it is open. The ramps lie at a slant: each has a tab out of its sides, square to
//! it, that goes through a slot in the side, the slot being a rectangle turned by the slope.

use super::dice_tray::dice_tray;
use super::tower_ramps::Ramps;
use crate::boxes::edge::{Edge, EdgeSide};
use crate::makers::home::carcass::fingers;
use crate::makers::joints::{board_fits, gaps_fit, jointed};
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The tower's settings; lengths in mm, the outside of the walls. The ramps take the height there is, so the dice
/// have the same room between them; a tower too short or too shallow for them is refused. A tray of 0 is left out.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width", 120.0, 90.0, 300.0),
    Setting::length("depth", "Depth", 150.0, 130.0, 300.0),
    Setting::length("height", "Height", 300.0, 260.0, 800.0),
    Setting::length("die", "Side of the biggest die", 16.0, 10.0, 30.0),
    Setting::count("ramps", "Ramps", 3, 1, 8),
    Setting::angle("slope", "Slope of the ramps", 25.0, 15.0, 40.0),
    Setting::length("tray", "Height of the tray that catches the dice (0 for none)", 70.0, 0.0, 200.0),
    Setting::length("tray_depth", "Depth of the tray", 120.0, 70.0, 300.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "dice_tower",
    family: Family::Games,
    name: "Dice Tower",
    about: "A tower to roll dice in: they bounce down ramps that slope one way then the other and come out into a tray.",
    settings: SETTINGS,
    joints: Joints::Fingers,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The floor, the back, the raised front, the two sides with their slots, the ramps and the tray.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let t = common.thickness();
    let (width, depth, height) = (values.get("width"), values.get("depth"), values.get("height"));
    let ramps = Ramps::plan(depth, height, values.count("ramps"), values.get("slope"), values.get("die"), common)?;
    let opening = ramps.opening_top();
    let front_height = height - opening;
    board_fits(&[width, depth, height, front_height], common)?;
    let (x, y, z, zf) = (fingers(width, common)?, fingers(depth, common)?, fingers(height, common)?, fingers(front_height, common)?);
    gaps_fit(&[x, y, z, zf], common)?;
    let open = |e: Edge| Edge::plain(e.length(), t);
    let (keeps, gives) = (EdgeSide::Keeps, EdgeSide::Gives);
    // Each piece's edges: bottom, right, top, left. The floor's front edge is open; the front wall hangs from the top
    // of the sides, and the left edge of a side goes on straight below the fingers it has for the front wall.
    let floor = [open(x), y.side(keeps), x.side(gives), y.side(keeps)];
    let back = [x.side(keeps), z.side(keeps), open(x), z.side(keeps)];
    let front = [open(x), zf.side(keeps), open(x), zf.side(keeps)];
    let side = [y.side(gives), z.side(gives), open(y), zf.side(gives).extended(0.0, opening)];
    let mut side_piece = jointed("Side", &side, common);
    for slot in ramps.side_slots()? {
        side_piece = side_piece.with_cut(slot);
    }
    let mut pieces = vec![jointed("Floor", &floor, common), jointed("Back", &back, common), jointed("Front", &front, common)];
    pieces.push(side_piece.copies(2));
    pieces.extend(ramps.pieces(width));
    let tray = values.get("tray");
    if tray > 0.0 {
        pieces.extend(dice_tray([width, values.get("tray_depth"), tray], common)?);
    }
    Ok(pieces)
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named, size_of};
    use super::*;

    #[test]
    fn it_makes_the_tower_the_ramps_and_the_tray() {
        let pieces = built(&MAKER, &[]).unwrap();
        let names: Vec<_> = pieces.iter().map(Piece::name).collect();
        assert_eq!(names, ["Floor", "Back", "Front", "Side", "Bottom Ramp", "Ramp", "Tray Floor", "Tray Back", "Tray Side"]);
        assert_eq!(named(&pieces, "Side").count(), 2);
    }

    #[test]
    fn there_are_as_many_ramps_as_asked_and_a_slot_in_each_side_for_each() {
        for count in [1.0, 2.0, 5.0] {
            let pieces = built(&MAKER, &[("ramps", count), ("height", 600.0)]).unwrap();
            let ramps: usize = pieces.iter().filter(|p| p.name().ends_with("Ramp")).map(Piece::count).sum();
            assert_eq!(ramps, count as usize);
            assert_eq!(named(&pieces, "Side").cuts().len(), count as usize);
        }
    }

    #[test]
    fn the_ramps_are_as_wide_as_the_tower() {
        let pieces = built(&MAKER, &[("width", 140.0)]).unwrap();
        assert_eq!(size_of(named(&pieces, "Bottom Ramp").outline())[0], 140.0);
        assert_eq!(size_of(named(&pieces, "Ramp").outline())[0], 140.0);
    }

    #[test]
    fn the_front_wall_is_shorter_than_the_back_so_the_foot_of_it_is_open() {
        let pieces = built(&MAKER, &[]).unwrap();
        let (front, back) = (size_of(named(&pieces, "Front").outline()), size_of(named(&pieces, "Back").outline()));
        assert_eq!(front[0], back[0]);
        assert_eq!(back[1], 300.0);
        assert!(front[1] < 300.0 - 40.0, "an opening a die can come out of: {front:?}");
    }

    #[test]
    fn the_slots_are_turned_by_the_slope_of_the_ramps() {
        let tall = |slope: f64| {
            let pieces = built(&MAKER, &[("slope", slope), ("height", 600.0)]).unwrap();
            size_of(&named(&pieces, "Side").cuts()[0])[1]
        };
        assert!(tall(40.0) > tall(15.0) + 8.0, "a steeper slope turns the slot more: {} {}", tall(40.0), tall(15.0));
    }

    #[test]
    fn without_a_tray_there_are_no_tray_pieces() {
        let pieces = built(&MAKER, &[("tray", 0.0)]).unwrap();
        assert!(pieces.iter().all(|p| !p.name().starts_with("Tray")));
    }

    #[test]
    fn a_tower_too_short_for_its_ramps_is_refused() {
        let refused = built(&MAKER, &[("ramps", 8.0), ("height", 300.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }
}
