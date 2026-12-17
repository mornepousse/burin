//! A big panel made of parts joined by dovetails along their edges, for when the board or the sheet is smaller than
//! the panel. The dovetails are cut in the board's plane. The panel is cut in parts along its longer side.

use crate::makers::split::split_long_pieces;
use crate::makers::{Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The panel's settings; lengths in mm. No part is longer than the longest part, tails and all.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width", 500.0, 100.0, 3000.0),
    Setting::length("height", "Height", 250.0, 100.0, 3000.0),
    Setting::length("part", "Longest part", 300.0, 250.0, 1200.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "joined_panel",
    family: Family::Mechanical,
    name: "Panel in Parts",
    about: "A panel bigger than your board, made of parts joined by dovetails along their edges.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    build,
};

/// The panel, cut across its longer side into as few parts as no part is longer than asked; the panel itself when it
/// is no longer than that. Refused when its shorter side is longer than a part too.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (width, height, longest) = (values.get("width"), values.get("height"), values.get("part"));
    if width.min(height) > longest {
        return Err(MakerProblem::NoRoom { what: "The shorter side of the panel is longer than a part" });
    }
    let panel = Piece::new("Panel", vec![[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]]);
    let asking = common.with_assembly(common.assembly().with_split_longer_than(longest));
    split_long_pieces(vec![panel], &asking)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::makers::find;

    /// The pieces at the start but for these.
    fn made(changes: &[(&str, f64)]) -> Result<Vec<Piece>, MakerProblem> {
        let mut values = Values::starting(SETTINGS);
        for (key, v) in changes {
            values.set(SETTINGS.iter().find(|s| s.key() == *key).unwrap(), *v);
        }
        MAKER.pieces(&values, &Common::new(18.0, 6.0, 0.1))
    }

    #[test]
    fn it_is_in_the_catalogue() {
        assert!(find("joined_panel").is_some_and(|m| m.family == Family::Mechanical && m.joints == Joints::None));
    }

    #[test]
    fn a_panel_of_500_is_cut_into_parts_no_longer_than_300() {
        let parts = made(&[]).unwrap();
        assert!(parts.len() >= 2, "{}", parts.len());
        assert!(
            parts.iter().all(|p| p.size()[0] <= 300.0 + 1e-6 && p.size()[1] <= 300.0 + 1e-6),
            "{:?}",
            parts.iter().map(Piece::size).collect::<Vec<_>>()
        );
        assert!(parts.iter().all(|p| (p.size()[1] - 250.0).abs() < 1e-6));
    }

    #[test]
    fn a_panel_no_longer_than_a_part_is_left_whole() {
        let parts = made(&[("width", 280.0)]).unwrap();
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].size(), [280.0, 250.0]);
    }

    #[test]
    fn a_panel_too_big_both_ways_is_refused() {
        let refused = made(&[("width", 800.0), ("height", 700.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }

    #[test]
    fn the_parts_join_along_dovetails_the_width_of_the_panel_across() {
        let parts = made(&[]).unwrap();
        let tails = parts.iter().filter(|p| p.outline().len() > 8).count();
        assert!(tails >= parts.len() - 1, "{tails}");
    }
}
