//! A closed box for electronics: a box open at the top with a block in each inside corner and a lid screwed down onto
//! the four blocks. Each block is a stack of boards, the top one thinned to make the height exact.

use crate::geom::rect;
use crate::makers::home::carcass::Carcass;
use crate::makers::joints::jointed;
use crate::makers::storage::holes::with_hole;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// How thin the thinned board of a block may be, in mm: any less and it is made of two boards, sharing what is left.
const THINNEST_SHIM: f64 = 3.0;
/// How much room is left between the blocks of two corners along the shorter side, at least, in cutters.
const ROOM_BETWEEN_BLOCKS_CUTTERS: f64 = 2.0;
/// How near to a whole number of boards a height is taken to be one, in mm.
const SAME_HEIGHT: f64 = 1e-6;
/// How far the screw's hole in the lid is wider than the screw, in mm.
const LID_HOLE_ROOM: f64 = 0.5;
/// The share of the screw's diameter that the hole in the block is: a hole a screw cuts its own thread in.
const PILOT_SHARE: f64 = 0.8;
/// How much wider than the screw the holes in the floor are, in mm.
const MOUNT_HOLE_ROOM: f64 = 1.0;
/// How far a pocket that opens out of its board goes past its edge, in cutters, so that the cutter clears it.
const OVERRUN_CUTTERS: f64 = 1.0;

/// The settings; lengths in mm, the outside of the box without its lid.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width", 160.0, 100.0, 800.0),
    Setting::length("depth", "Depth", 110.0, 100.0, 800.0),
    Setting::length("height", "Height of the walls", 90.0, 80.0, 400.0),
    Setting::length("block", "Size of the corner blocks", 26.0, 20.0, 40.0),
    Setting::length("screw", "Diameter of the lid screws", 3.5, 2.0, 6.0),
    Setting::check("mounting", "Holes in the floor to screw the box down", true),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "electronics_box",
    family: Family::Boxes,
    name: "Electronics Box",
    about: "A closed box with a lid held by four screws into blocks in the corners, and holes in its floor to screw it down.",
    settings: SETTINGS,
    joints: Joints::Fingers,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The box, the blocks, the lid.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (width, depth, height) = (values.get("width"), values.get("depth"), values.get("height"));
    let (block, screw) = (values.get("block"), values.get("screw"));
    let t = common.thickness();
    let carcass = Carcass::new([width, depth, height], true, common)?;
    if width.min(depth) - 2.0 * t - 2.0 * block < ROOM_BETWEEN_BLOCKS_CUTTERS * common.cutter() {
        return Err(MakerProblem::NoRoom { what: "The corner blocks are too big for the box" });
    }
    let mut floor = jointed("Floor", &carcass.floor(), common);
    if values.on("mounting") {
        let hole = screw + MOUNT_HOLE_ROOM;
        for x in [width / 4.0, 3.0 * width / 4.0] {
            floor = with_hole(floor, [x, depth / 2.0], hole, common);
        }
    }
    let mut pieces = vec![floor, jointed("Wall", &carcass.wall(), common).copies(2), jointed("Side", &carcass.side(), common).copies(2)];
    pieces.extend(blocks(height - t, block, screw, common));
    pieces.push(lid([width, depth], block, screw, common));
    Ok(pieces)
}

/// The blocks that fill the inside height `inside` in each of the four corners: boards the board's thickness, and one
/// or two boards thinned to make up what is left. Each has the hole its screw goes in.
fn blocks(inside: f64, block: f64, screw: f64, common: &Common) -> Vec<Piece> {
    let t = common.thickness();
    let whole = (inside / t + SAME_HEIGHT).floor();
    let rest = inside - whole * t;
    // Whole boards only when the height is a multiple of the board's thickness; else one thinned board, or two
    // if what is left is thinner than a board can be thinned to.
    let (boards, thin_boards, thin) = if rest < SAME_HEIGHT {
        (whole, 0, 0.0)
    } else if rest < THINNEST_SHIM {
        (whole - 1.0, 2, (t + rest) / 2.0)
    } else {
        (whole, 1, rest)
    };
    let square = |name: &'static str| Piece::new(name, rect([block / 2.0, block / 2.0], block, block, 0.0));
    let pilot = |piece: Piece| with_hole(piece, [block / 2.0, block / 2.0], PILOT_SHARE * screw, common);
    let mut pieces = Vec::new();
    if boards >= 1.0 {
        pieces.push(pilot(square("Corner Block")).copies(4 * boards as usize));
    }
    if thin_boards > 0 {
        let overrun = OVERRUN_CUTTERS * common.cutter();
        let face = rect([block / 2.0, block / 2.0], block + 2.0 * overrun, block + 2.0 * overrun, 0.0);
        pieces.push(pilot(square("Thin Corner Block").with_pocket(face, t - thin)).copies(4 * thin_boards));
    }
    pieces
}

/// The lid: a plate as big as the box, with a hole over each block, in the middle of it.
fn lid([width, depth]: [f64; 2], block: f64, screw: f64, common: &Common) -> Piece {
    let t = common.thickness();
    let mut lid = Piece::new("Lid", vec![[0.0, 0.0], [width, 0.0], [width, depth], [0.0, depth]]);
    let (near, far) = (t + block / 2.0, [width - t - block / 2.0, depth - t - block / 2.0]);
    for x in [near, far[0]] {
        for y in [near, far[1]] {
            lid = with_hole(lid, [x, y], screw + LID_HOLE_ROOM, common);
        }
    }
    lid
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named, size_of};
    use super::*;
    use crate::makers::find;

    #[test]
    fn it_is_in_the_catalogue() {
        assert!(find("electronics_box").is_some_and(|m| m.family == Family::Boxes));
    }

    #[test]
    fn it_has_a_box_four_stacks_of_blocks_and_a_lid() {
        let pieces = built(&MAKER, &[]).unwrap();
        let names: Vec<_> = pieces.iter().map(Piece::name).collect();
        // The start height leaves exactly four boards inside: no thinned block.
        assert_eq!(names, ["Floor", "Wall", "Side", "Corner Block", "Lid"]);
        let uneven = built(&MAKER, &[("height", 99.0)]).unwrap();
        let names: Vec<_> = uneven.iter().map(Piece::name).collect();
        assert_eq!(names, ["Floor", "Wall", "Side", "Corner Block", "Thin Corner Block", "Lid"]);
    }

    #[test]
    fn an_exact_number_of_boards_gives_whole_blocks_only() {
        for height in [90.0, 72.0 + 18.0, 108.0, 126.0] {
            let pieces = built(&MAKER, &[("height", height)]).unwrap();
            assert!(pieces.iter().all(|p| p.name() != "Thin Corner Block"), "height {height}");
            let whole = named(&pieces, "Corner Block").count();
            assert_eq!(whole as f64, 4.0 * ((height - 18.0) / 18.0), "height {height}");
        }
    }

    #[test]
    fn a_piece_is_never_made_in_no_copies() {
        for height in [80.0, 90.0, 91.5, 99.0, 108.0, 400.0] {
            let pieces = built(&MAKER, &[("height", height)]).unwrap();
            assert!(pieces.iter().all(|p| p.count() >= 1), "height {height}");
        }
    }

    /// The height of the stack of boards in one corner, from the pieces: whole boards and thinned ones.
    fn stack_height(pieces: &[Piece]) -> f64 {
        let mut height = 0.0;
        for piece in pieces {
            match piece.name() {
                "Corner Block" => height += piece.count() as f64 / 4.0 * 18.0,
                "Thin Corner Block" => height += piece.count() as f64 / 4.0 * (18.0 - piece.pockets()[0].1),
                _ => {}
            }
        }
        height
    }

    #[test]
    fn the_blocks_reach_exactly_the_underside_of_the_lid_whatever_the_height() {
        for height in [80.0, 81.0, 90.0, 91.5, 97.0, 98.0, 99.5, 100.0, 120.0, 400.0] {
            let pieces = built(&MAKER, &[("height", height)]).unwrap();
            let stack = stack_height(&pieces);
            assert!((stack - (height - 18.0)).abs() < 1e-9, "height {height}: blocks reach {stack}");
        }
    }

    #[test]
    fn a_thinned_board_is_never_thinner_than_three_millimetres() {
        for height in [80.0, 91.5, 99.0, 99.5, 100.0, 109.0] {
            let pieces = built(&MAKER, &[("height", height)]).unwrap();
            let thin = named(&pieces, "Thin Corner Block");
            assert!(18.0 - thin.pockets()[0].1 >= THINNEST_SHIM - 1e-9, "height {height}");
        }
    }

    #[test]
    fn the_lid_has_a_hole_over_each_block_in_the_middle_of_it() {
        let pieces = built(&MAKER, &[]).unwrap();
        let lid = named(&pieces, "Lid");
        let mut spots: Vec<[f64; 2]> = lid.drills().iter().map(|(at, _)| *at).collect();
        spots.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        let (near, far) = (18.0 + 13.0, [160.0 - 18.0 - 13.0, 110.0 - 18.0 - 13.0]);
        assert_eq!(spots, [[near, near], [near, far[1]], [far[0], near], [far[0], far[1]]]);
        for (_, hole) in lid.drills() {
            assert!((hole - 4.0).abs() < 1e-9, "the screw and a little room: {hole}");
        }
    }

    #[test]
    fn each_block_has_a_hole_smaller_than_the_screw_in_the_middle() {
        let pieces = built(&MAKER, &[("height", 99.0)]).unwrap();
        for name in ["Corner Block", "Thin Corner Block"] {
            let block = named(&pieces, name);
            assert_eq!(block.drills().len(), 1, "{name}");
            let (at, hole) = block.drills()[0];
            assert_eq!(at, [13.0, 13.0]);
            assert!(hole < 3.5);
        }
    }

    #[test]
    fn the_lid_is_as_big_as_the_box() {
        let pieces = built(&MAKER, &[]).unwrap();
        assert_eq!(size_of(named(&pieces, "Lid").outline()), [160.0, 110.0]);
        assert_eq!(size_of(named(&pieces, "Floor").outline()), [160.0, 110.0]);
    }

    #[test]
    fn the_holes_in_the_floor_are_clear_of_the_blocks() {
        let pieces = built(&MAKER, &[]).unwrap();
        let floor = named(&pieces, "Floor");
        assert_eq!(floor.drills().len(), 2);
        // A block fills a square in each corner, from the board's thickness in, as wide as the block.
        let in_a_block = |at: [f64; 2], hole: f64| {
            let reach = 18.0 + 26.0 + hole / 2.0;
            let near_x = at[0] < reach || at[0] > 160.0 - reach;
            let near_y = at[1] < reach || at[1] > 110.0 - reach;
            near_x && near_y
        };
        for (at, hole) in floor.drills() {
            assert!(!in_a_block(*at, *hole), "{at:?}");
        }
        assert!(named(&built(&MAKER, &[("mounting", 0.0)]).unwrap(), "Floor").drills().is_empty());
    }

    #[test]
    fn blocks_too_big_for_the_box_are_refused() {
        let refused = built(&MAKER, &[("block", 40.0), ("width", 100.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }

    #[test]
    fn the_thinned_boards_are_pockets_the_cutter_can_make() {
        let pieces = built(&MAKER, &[("block", 20.0), ("height", 99.0)]).unwrap();
        assert!(crate::makers::machinable(&pieces, &Common::new(18.0, 6.0, 0.2)).is_ok());
    }
}
