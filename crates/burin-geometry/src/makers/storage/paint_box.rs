//! A box for pots of paint, small tubs or tins: the pots stand on the floor and go up through round
//! holes in a plate near the top, held by a tab through a slot in every wall. A second plate lower down
//! can hold them steadier. The holes lie in a grid, or in rows shifted by half a pot.

use super::frame::Frame;
use super::holes::with_hole;
use super::shelves::Shelves;
use super::walls::Walls;
use crate::geom::P;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// How far below the rim the top plate's face is, in mm.
const SINK: f64 = 10.0;
/// How much wider than a pot its hole is, in mm.
const POT_ROOM: f64 = 1.0;
/// The distance between two rows of a hexagonal pattern, as a share of the distance between two pots in a row.
const HEX_ROW: f64 = 0.866_025_403_784_438_6;

/// The box's settings; lengths in mm.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width", 150.0, 60.0, 1000.0),
    Setting::length("depth", "Depth", 150.0, 60.0, 1000.0),
    Setting::length("pot_height", "Pot height", 50.0, 20.0, 400.0),
    Setting::length("pot", "Pot diameter", 30.0, 8.0, 200.0),
    Setting::length("space", "Space between pots", 10.0, 2.0, 100.0),
    Setting::check("lower_plate", "A second plate lower down", false),
    Setting::check("hexagonal", "Rows shifted by half a pot", false),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "paint_box",
    family: Family::Storage,
    name: "Paint Pot Box",
    about: "A box for pots of paint: they stand on the floor and go through holes in a plate near the top.",
    settings: SETTINGS,
    joints: Joints::Fingers,
    stackable: true,
    assembly: Assembly::glued(),
    build,
};

/// The floor and walls, and the plate or plates with a hole for each pot.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (w, d) = (values.get("width"), values.get("depth"));
    let t = common.thickness();
    let height = t + values.get("pot_height");
    let mut levels = vec![height - t - SINK];
    if values.on("lower_plate") {
        levels.push(t + common.cutter() + common.play() + t);
    }
    let rack = Shelves::new(w, d, true);
    rack.fit(&levels, height, common)?;
    let walls = rack.slots(Walls::new(&Frame::flat([w, d, height]), common)?, &levels, common);
    let pot = values.get("pot");
    let pots = pot_centres([w - 2.0 * t, d - 2.0 * t], pot, values.get("space"), values.on("hexagonal"));
    if pots.is_empty() {
        return Err(MakerProblem::NoRoom { what: "Not even one pot fits in the box" });
    }
    let plate = pots.iter().fold(rack.plate("Plate", common), |plate, at| with_hole(plate, [at[0] + t, at[1] + t], pot + POT_ROOM, common));
    let mut pieces = walls.into_pieces()?;
    pieces.push(plate.copies(levels.len()));
    Ok(pieces)
}

/// The centres of the pots that fit in a space `inside` wide and deep, in a grid or in rows shifted by half
/// a pot, `pot` wide with `space` between them; the whole pattern in the middle of the space.
fn pot_centres(inside: [f64; 2], pot: f64, space: f64, hexagonal: bool) -> Vec<P> {
    let pitch = pot + space;
    let row_pitch = if hexagonal { pitch * HEX_ROW } else { pitch };
    let rows = if inside[1] < pot { 0 } else { ((inside[1] - pot) / row_pitch).floor() as usize + 1 };
    let mut centres: Vec<P> = Vec::new();
    for row in 0..rows {
        let shift = if hexagonal && row % 2 == 1 { pitch / 2.0 } else { 0.0 };
        let columns = if inside[0] < pot + shift { 0 } else { ((inside[0] - pot - shift) / pitch).floor() as usize + 1 };
        centres.extend((0..columns).map(|k| [pot / 2.0 + shift + k as f64 * pitch, pot / 2.0 + row as f64 * row_pitch]));
    }
    let extent = centres.iter().fold([0.0_f64; 2], |far, c| [far[0].max(c[0] + pot / 2.0), far[1].max(c[1] + pot / 2.0)]);
    let margin = [(inside[0] - extent[0]) / 2.0, (inside[1] - extent[1]) / 2.0];
    centres.into_iter().map(|c| [c[0] + margin[0], c[1] + margin[1]]).collect()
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
    fn the_pots_are_in_a_grid_with_the_space_between() {
        // 114 mm between the walls: three pots of 30 with 10 between make 110.
        let centres = pot_centres([114.0, 114.0], 30.0, 10.0, false);
        assert_eq!(centres.len(), 9);
        let xs: Vec<f64> = centres.iter().map(|c| c[0]).collect();
        assert!((xs[1] - xs[0] - 40.0).abs() < 1e-9);
        assert!((xs[0] - (114.0 - 110.0) / 2.0 - 15.0).abs() < 1e-9);
    }

    #[test]
    fn rows_shifted_by_half_a_pot_do_not_touch() {
        let centres = pot_centres([114.0, 114.0], 30.0, 10.0, true);
        for (i, a) in centres.iter().enumerate() {
            for b in &centres[i + 1..] {
                assert!(((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt() >= 30.0 + 10.0 - 1e-6, "{a:?} {b:?}");
            }
        }
        assert!(centres.len() >= 8);
    }

    #[test]
    fn the_plate_has_a_hole_for_each_pot_a_little_wider_than_it() {
        let pieces = made(&[]).unwrap();
        let plate = named(&pieces, "Plate");
        assert_eq!(plate.cuts().len(), 9);
        let (lo, hi) = plate.cuts()[0].iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p[0]), hi.max(p[0])));
        assert!((hi - lo - 31.0).abs() < 0.01);
    }

    #[test]
    fn a_second_plate_is_made_lower_down_when_asked() {
        let pieces = made(&[("pot_height", 100.0), ("lower_plate", 1.0)]).unwrap();
        assert_eq!(named(&pieces, "Plate").count(), 2);
        assert_eq!(named(&pieces, "Back").cuts().len(), 2);
    }

    #[test]
    fn a_pot_too_big_for_the_box_is_refused() {
        let refused = made(&[("pot", 200.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }
}
