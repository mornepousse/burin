//! A big panel made of parts joined by dovetails along their edges, for when the board or the sheet is smaller than
//! the panel. The dovetails are cut in the board's plane. The panel is cut in parts along its longer side.

use crate::makers::split::split_long_pieces;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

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
    assembly: Assembly::glued(),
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
    use crate::geom::P;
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

    /// How far a point is from the nearest edge of an outline.
    fn distance_to(outline: &[P], point: P) -> f64 {
        let mut nearest = f64::MAX;
        for k in 0..outline.len() {
            let (a, b) = (outline[k], outline[(k + 1) % outline.len()]);
            let along = [b[0] - a[0], b[1] - a[1]];
            let length_squared = along[0] * along[0] + along[1] * along[1];
            let share = if length_squared > 0.0 {
                (((point[0] - a[0]) * along[0] + (point[1] - a[1]) * along[1]) / length_squared).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let closest = [a[0] + share * along[0], a[1] + share * along[1]];
            nearest = nearest.min((point[0] - closest[0]).hypot(point[1] - closest[1]));
        }
        nearest
    }

    #[test]
    fn the_parts_join_along_dovetails_the_width_of_the_panel_across() {
        let parts = made(&[]).unwrap();
        let tails = parts.iter().filter(|p| p.outline().len() > 8).count();
        assert!(tails >= parts.len() - 1, "{tails}");
    }

    /// The tails of the first part go into the sockets of the second without overlapping them, and with no more
    /// room than the joint's play: the tip of each tail and the middle of each of its sides are a play from the wood
    /// of the other part, at most. A thin cutter keeps the reliefs of the corners from reaching those places.
    #[test]
    fn a_tail_is_no_further_from_its_socket_than_the_play() {
        let play = 0.1;
        let pieces = MAKER.pieces(&Values::starting(SETTINGS), &Common::new(18.0, 1.0, play)).unwrap();
        assert_eq!(pieces.len(), 2);
        let (first, second) = (&pieces[0], &pieces[1]);
        let joint_starts = second.outline().iter().map(|p| p[0]).fold(f64::MAX, f64::min);
        let tails_end = first.outline().iter().map(|p| p[0]).fold(f64::MIN, f64::max);
        let tail_tips: Vec<P> = first.outline().iter().filter(|p| (p[0] - tails_end).abs() < 1e-9).copied().collect();
        assert!(tail_tips.len() >= 2, "{tail_tips:?}");
        for tip in &tail_tips {
            let gap = distance_to(second.outline(), *tip);
            assert!(gap > 0.0 && gap <= play + 1e-9, "a tail's tip is {gap} from its socket");
        }
        let mut sides = 0;
        for (k, a) in first.outline().iter().enumerate() {
            let b = first.outline()[(k + 1) % first.outline().len()];
            // A side of a tail is slanted and long; the short slanted pieces are the arcs of the reliefs.
            let slanted = (a[0] - b[0]).abs() > 1e-6 && (a[1] - b[1]).abs() > 1e-6 && (a[0] - b[0]).hypot(a[1] - b[1]) > 3.0;
            if slanted && a[0] >= joint_starts && b[0] >= joint_starts {
                let middle = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
                let gap = distance_to(second.outline(), middle);
                assert!(gap > 0.0 && gap <= play + 1e-9, "the side of a tail is {gap} from its socket");
                sides += 1;
            }
        }
        assert!(sides >= 2, "{sides} slanted sides of tails found");
    }
}
