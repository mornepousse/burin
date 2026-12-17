//! A tray of one row of compartments whose sides go down in stairs from the back to the front, so what
//! is in the compartments can be seen and reached from the front.

use super::row_tray::RowTray;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The tray's settings; lengths in mm. The width of a compartment is inside, between its walls.
const SETTINGS: &[Setting] = &[
    Setting::count("compartments", "Compartments", 4, 1, 12),
    Setting::length("each", "Width of a compartment", 40.0, 10.0, 400.0),
    Setting::length("depth", "Depth", 160.0, 60.0, 1000.0),
    Setting::length("height", "Back height", 140.0, 60.0, 600.0),
    Setting::length("front_height", "Front height", 80.0, 40.0, 600.0),
    Setting::count("stairs", "Stairs", 2, 1, 8),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "stepped_tray",
    family: Family::Storage,
    name: "Stepped Tray",
    about: "A row of compartments whose sides go down in stairs towards the front, to see and reach small parts.",
    settings: SETTINGS,
    joints: Joints::FingersAndHandles,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The floor, the walls and the dividers.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let tray = RowTray::new(
        values.count("compartments"),
        values.get("each"),
        values.get("depth"),
        values.get("height"),
        values.get("front_height"),
    );
    tray.in_stairs(values.count("stairs")).pieces(common)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn common() -> Common {
        Common::new(18.0, 6.0, 0.2)
    }

    /// The pieces for these values at their start but for `changes`.
    fn made(changes: &[(&str, f64)]) -> Vec<Piece> {
        let mut values = Values::starting(SETTINGS);
        for (key, v) in changes {
            values.set(SETTINGS.iter().find(|s| s.key() == *key).unwrap(), *v);
        }
        MAKER.pieces(&values, &common()).unwrap()
    }

    /// The distinct heights of the horizontal stretches of the top of a side, left to right.
    fn levels(side: &Piece) -> Vec<f64> {
        let top = side.size()[1];
        let pts = side.outline();
        let mut found: Vec<(f64, f64)> = Vec::new();
        for (i, a) in pts.iter().enumerate() {
            let b = pts[(i + 1) % pts.len()];
            if (a[1] - b[1]).abs() < 1e-9
                && a[1] > 80.0 - 1e-9
                && (a[0] - b[0]).abs() > 1.0
                && a[1] <= top
                && a[0].min(b[0]) > 17.0
                && a[0].max(b[0]) < 160.0 - 17.0
            {
                found.push((a[0].min(b[0]), a[1]));
            }
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found.into_iter().map(|f| f.1).collect()
    }

    #[test]
    fn the_sides_go_down_to_the_front_in_as_many_stairs_plus_one_levels() {
        let side = made(&[]).into_iter().find(|p| p.name() == "Side").unwrap();
        let found = levels(&side);
        assert_eq!(found.len(), 3, "{found:?}");
        assert!(found.windows(2).all(|pair| pair[0] < pair[1]), "{found:?}");
        assert_eq!((found[0], found[2]), (80.0, 140.0));
        let more = made(&[("stairs", 4.0)]).into_iter().find(|p| p.name() == "Side").unwrap();
        assert_eq!(levels(&more).len(), 5);
    }

    #[test]
    fn four_compartments_have_three_dividers_that_follow_the_stairs() {
        let pieces = made(&[]);
        let divider = pieces.iter().find(|p| p.name() == "Divider").unwrap();
        assert_eq!(divider.count(), 3);
        assert_eq!(divider.size()[1], 140.0 - 18.0);
    }
}
