//! A box with a lid that slides in grooves in its two sides. The front wall is lower, so the lid goes in over it; the
//! back wall stops the lid.
//!
//! A groove as deep as the board is thick would cut the side through, so the groove is narrow and shallow, and the
//! lid's two edges are rebated down to a tongue that runs in it: the lid is a whole board between the sides and a thin
//! tongue where it goes into them.

use super::mirrored::with_reflection;
use crate::geom::rect;
use crate::makers::storage::frame::Frame;
use crate::makers::storage::holes::with_hole;
use crate::makers::storage::walls::{HandleWalls, Walls};
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// How wide the groove is at least, in boards: a third of the board, or the cutter and a little room when that is more.
const GROOVE_WIDTH_BOARDS: f64 = 1.0 / 3.0;
/// How much wider than the cutter the groove is at least, in mm: a groove as wide as the cutter is refused as too narrow
/// for it.
const GROOVE_ROOM: f64 = 0.5;
/// How deep the groove is at least, in boards: half the board, which leaves half of it behind the groove.
const GROOVE_DEPTH_BOARDS: f64 = 0.5;
/// The deepest the groove may be, in boards: two thirds, which leaves a third of the board behind it.
const GROOVE_DEEPEST_BOARDS: f64 = 2.0 / 3.0;
/// How far a pocket that opens out of the board goes past its edge, in cutters, so that the cutter clears it.
const OVERRUN_CUTTERS: f64 = 1.0;
/// How far the grip hole is from the front end of the lid, in mm, beyond its own radius.
const GRIP_MARGIN: f64 = 12.0;

/// The box's settings; lengths in mm, the outside of the walls. The grip hole is 0 for none.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width", 150.0, 100.0, 1000.0),
    Setting::length("depth", "Depth", 200.0, 100.0, 1000.0),
    Setting::length("height", "Height", 110.0, 90.0, 600.0),
    Setting::length("grip", "Hole to slide the lid by (0 for none)", 24.0, 0.0, 60.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "sliding_lid_box",
    family: Family::Boxes,
    name: "Sliding-Lid Box",
    about:
        "A box whose lid slides in over its low front wall, in grooves in the two sides. The lid's edges are thinned to fit the grooves.",
    settings: SETTINGS,
    joints: Joints::FingersAndHandles,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// What the grooves and the lid are, worked out from the board and the cutter, all in mm.
struct Groove {
    /// How wide the groove is, along the height of the side.
    width: f64,
    /// How deep it goes into the side.
    depth: f64,
    /// How thick the tongue of the lid is.
    tongue: f64,
    /// The height of the bottom of the groove, from the underside of the floor.
    bottom: f64,
    /// The height of the front wall: under the lid.
    front: f64,
}

impl Groove {
    /// The groove for a box `height` high: the lid is a whole board, its top level with the walls. Refused when the
    /// board is too thin for a groove the cutter can cut that leaves a third of the side behind it.
    fn new(height: f64, common: &Common) -> Result<Groove, MakerProblem> {
        let (t, play, cutter) = (common.thickness(), common.play(), common.cutter());
        let width = (cutter + GROOVE_ROOM).max(GROOVE_WIDTH_BOARDS * t);
        let depth = (GROOVE_DEPTH_BOARDS * t).max(cutter + play / 2.0);
        if depth > GROOVE_DEEPEST_BOARDS * t || width - play <= 0.0 {
            return Err(MakerProblem::NoRoom { what: "The board is too thin for a groove the cutter can cut" });
        }
        let bottom = height - t - play / 2.0;
        Ok(Groove { width, depth, tongue: width - play, bottom, front: bottom - play })
    }

    /// How wide the lid is, tongues included: the inside between the sides, less the play, and a tongue each side.
    fn lid_width(&self, inside: f64, common: &Common) -> f64 {
        inside + 2.0 * self.depth - 2.0 * common.play()
    }

    /// How wide the thinned edge of the lid is, on each side: the tongue and the play between the lid and the side.
    fn band(&self, common: &Common) -> f64 {
        self.depth - common.play() / 2.0
    }
}

/// The floor, the walls with their grooves, and the lid.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (w, d, h) = (values.get("width"), values.get("depth"), values.get("height"));
    let groove = Groove::new(h, common)?;
    let frame = Frame::flat([w, d, h]).lowered(groove.front).with_level_sides();
    let walls = Walls::new(&frame, common)?.on_side(|side| grooved(side, d, &groove, common));
    let pieces = walls.with_handles(HandleWalls::Back).into_pieces()?;
    let lid = lid(values.get("grip"), [w, d], &groove, common)?;
    let mut all = Vec::with_capacity(pieces.len() + 2);
    for piece in pieces {
        if piece.name() == "Side" {
            all.extend(with_reflection(&piece.copies(1), "Left Side", "Right Side"));
        } else {
            all.push(piece);
        }
    }
    all.push(lid);
    Ok(all)
}

/// The side with its groove: from before its front end, which it opens out of, to the back wall's face.
fn grooved(side: Piece, depth: f64, groove: &Groove, common: &Common) -> Piece {
    let (t, overrun) = (common.thickness(), OVERRUN_CUTTERS * common.cutter());
    let length = depth - t + overrun;
    let centre = [(depth - t - overrun) / 2.0, groove.bottom + groove.width / 2.0];
    side.with_pocket(rect(centre, length, groove.width, 0.0), groove.depth)
}

/// The lid, its two long edges thinned to the tongue, with a hole to push it by when asked.
fn lid(grip: f64, [w, d]: [f64; 2], groove: &Groove, common: &Common) -> Result<Piece, MakerProblem> {
    let t = common.thickness();
    let width = groove.lid_width(w - 2.0 * t, common);
    let length = d - t - common.play();
    let overrun = OVERRUN_CUTTERS * common.cutter();
    let plate = Piece::new("Lid", vec![[0.0, 0.0], [length, 0.0], [length, width], [0.0, width]]);
    let (band, rebate) = (groove.band(common), t - groove.tongue);
    let strip = |from: f64, to: f64| rect([length / 2.0, (from + to) / 2.0], length + 2.0 * overrun, to - from, 0.0);
    let thinned = plate.with_pocket(strip(-overrun, band), rebate).with_pocket(strip(width - band, width + overrun), rebate);
    if grip <= 0.0 {
        return Ok(thinned);
    }
    let body = width - 2.0 * band;
    if grip > body - 2.0 * common.cutter() || GRIP_MARGIN + grip > length / 2.0 {
        return Err(MakerProblem::NoRoom { what: "The hole is too big for the lid" });
    }
    Ok(with_hole(thinned, [GRIP_MARGIN + grip / 2.0, width / 2.0], grip, common))
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named, size_of};
    use super::*;
    use crate::makers::find;

    /// The play the tests leave, in mm.
    const PLAY: f64 = 0.2;

    #[test]
    fn it_is_in_the_catalogue() {
        assert!(find("sliding_lid_box").is_some_and(|m| m.family == Family::Boxes));
    }

    #[test]
    fn it_has_a_floor_a_front_a_back_two_sides_and_a_lid() {
        let pieces = built(&MAKER, &[]).unwrap();
        let names: Vec<_> = pieces.iter().map(Piece::name).collect();
        assert_eq!(names, ["Floor", "Front", "Back", "Left Side", "Right Side", "Lid"]);
    }

    #[test]
    fn the_front_wall_is_lower_than_the_lid_so_that_the_lid_slides_in_over_it() {
        let pieces = built(&MAKER, &[]).unwrap();
        let front = size_of(named(&pieces, "Front").outline())[1];
        let back = size_of(named(&pieces, "Back").outline())[1];
        // The lid's underside is a board under the top of the back wall, and the front stops under it with the play.
        assert!((back - 110.0).abs() < 1e-9 && (front - (110.0 - 18.0 - PLAY / 2.0 - PLAY)).abs() < 1e-9, "{front} {back}");
    }

    #[test]
    fn the_groove_leaves_a_third_of_the_side_behind_it_at_least() {
        let pieces = built(&MAKER, &[]).unwrap();
        for side in ["Left Side", "Right Side"] {
            let (_, depth) = &named(&pieces, side).pockets()[0];
            assert!(18.0 - depth >= 18.0 / 3.0 - 1e-9, "{depth} deep in a board of 18");
        }
    }

    #[test]
    fn the_groove_is_wider_than_the_cutter() {
        let pieces = built(&MAKER, &[]).unwrap();
        let (pocket, _) = &named(&pieces, "Left Side").pockets()[0];
        assert!(size_of(pocket)[1] >= 6.0);
    }

    #[test]
    fn the_tongue_of_the_lid_runs_in_the_groove_with_the_play() {
        let pieces = built(&MAKER, &[]).unwrap();
        let (side, lid) = (named(&pieces, "Left Side"), named(&pieces, "Lid"));
        let [groove_depth, groove_width] = [side.pockets()[0].1, size_of(&side.pockets()[0].0)[1]];
        // The lid is a board thick, thinned from its top face by the first pocket to the tongue.
        let tongue = 18.0 - lid.pockets()[0].1;
        assert!(groove_width - tongue >= PLAY - 1e-9, "tongue {tongue} in a groove {groove_width} wide");
        // How far the tongue reaches into each side: the lid's width less the room between the sides, halved.
        let reach = (size_of(lid.outline())[1] - (150.0 - 36.0)) / 2.0;
        assert!(groove_depth - reach >= PLAY - 1e-9, "the tongue reaches {reach} into a groove {groove_depth} deep");
        assert!(reach > 0.0);
    }

    #[test]
    fn the_whole_part_of_the_lid_is_narrower_than_the_room_between_the_sides() {
        let pieces = built(&MAKER, &[]).unwrap();
        let lid = named(&pieces, "Lid");
        let thinned = lid.pockets()[0].0.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
        let other = lid.pockets()[1].0.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
        assert!(other - thinned <= 150.0 - 36.0 - PLAY + 1e-9, "the board's own width {}", other - thinned);
    }

    #[test]
    fn the_grooves_open_out_of_the_front_edge_and_stop_at_the_back_wall() {
        let pieces = built(&MAKER, &[]).unwrap();
        let (pocket, _) = &named(&pieces, "Left Side").pockets()[0];
        let (low, high) = crate::makers::boxes::made::bounds(pocket);
        assert!(low[0] < 0.0, "past the front edge so the cutter clears it");
        assert!((high[0] - (200.0 - 18.0)).abs() < 1e-9, "up to the back wall's inside face");
    }

    #[test]
    fn the_sides_are_each_others_reflection_with_the_groove_on_the_inside_of_both() {
        let pieces = built(&MAKER, &[]).unwrap();
        let (left, right) = (named(&pieces, "Left Side"), named(&pieces, "Right Side"));
        let near_front = |piece: &Piece| piece.pockets()[0].0.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
        let near_back = |piece: &Piece| piece.pockets()[0].0.iter().map(|p| p[0]).fold(f64::MIN, f64::max);
        assert!(near_front(left) < 0.0 && near_back(right) > 200.0, "the grooves open at opposite ends of the drawings");
    }

    #[test]
    fn a_hole_too_big_for_the_lid_is_refused() {
        let refused = built(&MAKER, &[("width", 100.0), ("grip", 60.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }

    #[test]
    fn a_board_too_thin_for_a_groove_is_refused_by_name() {
        let thin = Common::new(6.0, 6.0, 0.2);
        let mut values = Values::starting(MAKER.settings);
        values.set(&SETTINGS[2], 200.0);
        let refused = MAKER.pieces(&values, &thin);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }

    #[test]
    fn a_cutter_of_6_cuts_it_from_a_board_of_18() {
        let pieces = built(&MAKER, &[]).unwrap();
        assert!(crate::makers::machinable(&pieces, &Common::new(18.0, 6.0, 0.2)).is_ok());
    }
}
