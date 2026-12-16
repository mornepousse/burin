//! A rack for jars and tins of spices: shelves with a round scoop for each jar in their front edge, held by
//! tabs through slots in the sides and the back, open at the front.

use super::cabinet::{Cabinet, Scoop};
use crate::makers::{Common, Family, Maker, MakerProblem, Piece, Setting, Values};

/// How far behind the front edge a scoop's centre is, as a share of its radius: the jar sits in more than half of it.
const SCOOP_BACK: f64 = 0.3;
/// How much wider than a jar its scoop is, in mm.
const JAR_ROOM: f64 = 1.0;
/// The board left behind a scoop, in mm.
const BEHIND: f64 = 6.0;

/// The rack's settings; lengths in mm.
const SETTINGS: &[Setting] = &[
    Setting::length("jar", "Jar diameter", 55.0, 15.0, 200.0),
    Setting::length("space", "Space between jars", 10.0, 2.0, 100.0),
    Setting::count("jars", "Jars on a shelf", 4, 1, 12),
    Setting::count("shelves", "Compartments", 3, 1, 10),
    Setting::length("height", "Height of a jar", 70.0, 20.0, 300.0),
    Setting::length("depth", "Depth", 70.0, 40.0, 400.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "spice_rack",
    family: Family::Storage,
    name: "Spice Rack",
    about: "A rack for jars of spices: shelves with a round scoop for each jar, open at the front.",
    settings: SETTINGS,
    build,
};

/// The floor, the sides, the back and the shelves with their scoops.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let t = common.thickness();
    let (jar, space, jars) = (values.get("jar"), values.get("space"), values.count("jars"));
    let depth = values.get("depth");
    let (radius, pitch) = ((jar + JAR_ROOM) / 2.0, jar + space);
    let centre_y = radius * SCOOP_BACK;
    if centre_y + radius + BEHIND > depth - t {
        return Err(MakerProblem::NoRoom { what: "The jars are deeper than the shelves" });
    }
    let scoops =
        (0..jars).map(|k| Scoop { centre: [t + space / 2.0 + (k as f64 + 0.5) * pitch - space / 2.0, centre_y], radius }).collect();
    let width = jars as f64 * pitch + 2.0 * t;
    Cabinet::new(width, depth, values.count("shelves"), values.get("height")).with_scoops(scoops).pieces(common)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::signed_area;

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
    fn the_shelves_are_wide_enough_for_the_jars_and_the_space_between() {
        let pieces = made(&[("jars", 5.0), ("jar", 50.0), ("space", 10.0)]).unwrap();
        assert_eq!(named(&pieces, "Shelf").size()[0], 5.0 * 60.0 + 36.0);
    }

    #[test]
    fn the_scoops_take_material_from_the_front_edge() {
        let with_scoops = made(&[]).unwrap();
        let shelf = named(&with_scoops, "Shelf");
        let plain = crate::makers::storage::storage_shelf::MAKER
            .pieces(&Values::starting(crate::makers::storage::storage_shelf::MAKER.settings), &common())
            .unwrap();
        let _ = plain;
        let area = signed_area(shelf.outline());
        let bounding = shelf.size()[0] * shelf.size()[1];
        assert!(area < bounding - 4.0 * 1000.0, "{area} of {bounding}");
        // The front edge of a shelf is cut into at each scoop: the edge along y = 0 is broken into pieces.
        let on_front = shelf.outline().iter().filter(|p| p[1] < 1e-3).count();
        assert!(on_front >= 8, "{on_front}");
    }

    #[test]
    fn jars_deeper_than_the_shelf_are_refused() {
        let refused = made(&[("jar", 100.0), ("depth", 70.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }
}
