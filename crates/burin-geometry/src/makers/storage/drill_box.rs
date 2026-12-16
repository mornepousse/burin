//! A box for drill bits: level shelves with a row of holes for each size, growing from one end to the other,
//! the sizes engraved on the top shelf. Each shelf is held by a tab through a slot in every wall.

use super::frame::Frame;
use super::holes::with_hole;
use super::shelves::Shelves;
use super::walls::Walls;
use crate::makers::{Common, Family, Maker, MakerProblem, Piece, Setting, Values};

/// How much wider than its size a drill's hole is, in mm: the bit goes in without catching.
const HOLE_ROOM: f64 = 0.05;
/// How much room is left round a hole, between it and the next or the edge, in mm.
const HOLE_WALL: f64 = 2.0;

/// The box's settings; lengths in mm. The shelves are as far apart as the space under each.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width", 120.0, 60.0, 1000.0),
    Setting::length("depth", "Depth", 120.0, 60.0, 1000.0),
    Setting::count("shelves", "Shelves", 2, 1, 6),
    Setting::length("space", "Space under each shelf", 30.0, 10.0, 300.0),
    Setting::count("sizes", "Sizes", 5, 1, 20),
    Setting::count("holes", "Holes for each size", 3, 1, 12),
    Setting::length("first", "Smallest hole", 1.0, 0.5, 30.0),
    Setting::length("step", "Growth from one size to the next", 0.5, 0.1, 5.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "drill_box",
    family: Family::Storage,
    name: "Drill Bit Box",
    about: "A box for drill bits: shelves with holes that grow from size to size, the sizes engraved on the top shelf.",
    settings: SETTINGS,
    build,
};

/// The floor and walls, and the shelves with their holes.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (w, d) = (values.get("width"), values.get("depth"));
    let (shelves, space) = (values.count("shelves"), values.get("space"));
    let t = common.thickness();
    let height = t + shelves as f64 * (space + t) + space;
    let levels: Vec<f64> = (1..=shelves).map(|k| t + k as f64 * space + (k - 1) as f64 * t).collect();
    let rack = Shelves::new(w, d, true);
    rack.fit(&levels, height, common)?;
    let walls = rack.slots(Walls::new(&Frame::flat([w, d, height]), common)?, &levels, common);
    let layout = Layout::new(values, [w - 2.0 * t, d - 2.0 * t], t);
    if layout.biggest + HOLE_WALL > layout.zone.min(layout.pitch) {
        return Err(MakerProblem::NoRoom { what: "The holes don't fit on the shelf" });
    }
    let mut pieces = walls.into_pieces();
    pieces.push(layout.engraved(layout.drilled(rack.plate("Top Shelf", common), common)));
    if shelves > 1 {
        pieces.push(layout.drilled(rack.plate("Shelf", common), common).copies(shelves - 1));
    }
    Ok(pieces)
}

/// Where the holes of a shelf go: a zone for each size across it, the holes of a size in a row along it.
struct Layout {
    sizes: usize,
    holes: usize,
    first: f64,
    step: f64,
    /// The width of a zone, and the distance between two holes of a size.
    zone: f64,
    pitch: f64,
    /// The diameter of the biggest hole.
    biggest: f64,
    /// The size of the shelf between the walls, and the board's thickness.
    inside: [f64; 2],
    t: f64,
}

impl Layout {
    fn new(values: &Values, inside: [f64; 2], t: f64) -> Layout {
        let (sizes, holes) = (values.count("sizes"), values.count("holes"));
        let (first, step) = (values.get("first"), values.get("step"));
        Layout {
            sizes,
            holes,
            first,
            step,
            zone: inside[0] / sizes as f64,
            pitch: inside[1] / holes as f64,
            biggest: first + step * (sizes - 1) as f64 + HOLE_ROOM,
            inside,
            t,
        }
    }

    /// The plate with its holes: one column for each size, growing along the width.
    fn drilled(&self, plate: Piece, common: &Common) -> Piece {
        (0..self.sizes).fold(plate, |plate, k| {
            let dia = self.first + self.step * k as f64 + HOLE_ROOM;
            (0..self.holes).fold(plate, |plate, row| {
                let at = [self.t + (k as f64 + 0.5) * self.zone, self.t + (row as f64 + 0.5) * self.pitch];
                with_hole(plate, at, dia, common)
            })
        })
    }

    /// The plate with a line engraved between each two zones.
    fn engraved(&self, plate: Piece) -> Piece {
        (1..self.sizes).fold(plate, |plate, k| {
            let x = self.t + k as f64 * self.zone;
            plate.with_engraving(vec![[x, self.t], [x, self.t + self.inside[1]]])
        })
    }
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

    /// The diameters of the holes of a piece, drilled and cut, widest last.
    fn holes(piece: &Piece) -> Vec<f64> {
        let cut = piece.cuts().iter().map(|c| {
            let (lo, hi) = c.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p[0]), hi.max(p[0])));
            hi - lo
        });
        let mut all: Vec<f64> = piece.drills().iter().map(|(_, dia)| *dia).chain(cut).collect();
        all.sort_by(f64::total_cmp);
        all
    }

    #[test]
    fn each_size_has_its_holes_and_they_grow_by_the_step() {
        let pieces = made(&[]).unwrap();
        let shelf = named(&pieces, "Shelf");
        let dias = holes(shelf);
        assert_eq!(dias.len(), 5 * 3);
        for (k, chunk) in dias.chunks(3).enumerate() {
            assert!(chunk.iter().all(|d| (d - (1.0 + 0.5 * k as f64 + 0.05)).abs() < 1e-9), "{chunk:?}");
        }
    }

    #[test]
    fn the_top_shelf_has_the_sizes_engraved_and_the_others_do_not() {
        let pieces = made(&[("shelves", 3.0)]).unwrap();
        assert_eq!(named(&pieces, "Top Shelf").engraved().len(), 4);
        assert!(named(&pieces, "Shelf").engraved().is_empty());
        assert_eq!(named(&pieces, "Shelf").count(), 2);
    }

    #[test]
    fn each_shelf_has_a_slot_in_every_wall() {
        let pieces = made(&[("shelves", 2.0)]).unwrap();
        for name in ["Front", "Back", "Side"] {
            assert_eq!(named(&pieces, name).cuts().len(), 2, "{name}");
        }
    }

    #[test]
    fn the_box_is_as_tall_as_its_shelves_and_the_space_under_them() {
        let pieces = made(&[("shelves", 2.0), ("space", 30.0)]).unwrap();
        assert_eq!(named(&pieces, "Back").size()[1], 18.0 + 2.0 * (30.0 + 18.0) + 30.0);
    }

    #[test]
    fn holes_wider_than_their_zone_are_refused() {
        let refused = made(&[("sizes", 20.0), ("first", 10.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }
}
