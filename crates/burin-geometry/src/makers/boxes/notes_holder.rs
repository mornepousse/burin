//! A holder for a stack of notes, coasters or cards: a row of compartments, an opening in the front of each to
//! reach the stack by.

use crate::geom::P;
use crate::makers::storage::row_tray::RowTray;
use crate::makers::storage::trimmed::below;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};
use std::f64::consts::FRAC_PI_2;

/// How many points a quarter circle of an opening's corner is drawn with.
const QUARTER_POINTS: usize = 12;

/// The holder's settings; lengths in mm, the compartments measured inside. The opening is a share of the compartment's
/// width, in percent.
const SETTINGS: &[Setting] = &[
    Setting::count("compartments", "Compartments", 1, 1, 8),
    Setting::length("each", "Width of a compartment", 90.0, 40.0, 400.0),
    Setting::length("depth", "Depth", 90.0, 80.0, 600.0),
    Setting::length("height", "Height", 90.0, 80.0, 600.0),
    Setting::count("opening", "Opening in the front, in percent of the compartment", 50, 10, 90),
    Setting::length("opening_depth", "Depth of the opening", 40.0, 10.0, 300.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "notes_holder",
    family: Family::Boxes,
    name: "Notes Holder",
    about: "A box with one or more compartments for a stack of notes, coasters or cards, with a rounded opening in the front of each to pull them out by.",
    settings: SETTINGS,
    joints: Joints::FingersAndHandles,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The tray, its front opened over each compartment.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (count, each, height) = (values.count("compartments"), values.get("each"), values.get("height"));
    let tray = RowTray::new(count, each, values.get("depth"), height, height);
    let pieces = tray.pieces(common)?;
    let wide = each * values.count("opening") as f64 / 100.0;
    let (web, bottom) = ((each - wide) / 2.0, height - values.get("opening_depth"));
    if web < common.cutter() || bottom < common.thickness() + common.cutter() {
        return Err(MakerProblem::NoRoom { what: "The opening leaves too little wood beside it or under it" });
    }
    let t = common.thickness();
    let centres: Vec<f64> = (0..count).map(|k| t + each / 2.0 + k as f64 * (each + t)).collect();
    let open = |piece: Piece| opened(piece, &centres, [wide, height - bottom], height);
    Ok(pieces.into_iter().map(|piece| if piece.name() == "Front" { open(piece) } else { piece }).collect())
}

/// The front with a rounded opening cut down from its top at each of these places: as wide and deep as `size`, from
/// the top at `top`.
fn opened(front: Piece, centres: &[f64], size: [f64; 2], top: f64) -> Piece {
    let mut outline = front.outline().to_vec();
    for centre in centres {
        outline = below(&outline, &opening(*centre, size, top));
    }
    front.with_outline(outline)
}

/// The line the top of the front follows over one opening, from its left edge down round the bottom and up its right
/// edge: the bottom's corners are as round as the opening is wide, or deep, allows.
fn opening(centre: f64, [width, depth]: [f64; 2], top: f64) -> Vec<P> {
    let radius = (width / 2.0).min(depth);
    let (left, right, bottom) = (centre - width / 2.0, centre + width / 2.0, top - depth);
    let mut line = vec![[left, top]];
    let corner = |about: P, from: f64, to: f64, line: &mut Vec<P>| {
        for k in 0..=QUARTER_POINTS {
            let angle = from + (to - from) * k as f64 / QUARTER_POINTS as f64;
            line.push([about[0] + radius * angle.cos(), about[1] + radius * angle.sin()]);
        }
    };
    corner([left + radius, bottom + radius], 2.0 * FRAC_PI_2, 3.0 * FRAC_PI_2, &mut line);
    corner([right - radius, bottom + radius], 3.0 * FRAC_PI_2, 4.0 * FRAC_PI_2, &mut line);
    line.push([right, top]);
    line
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named, size_of};
    use super::*;
    use crate::makers::find;

    #[test]
    fn it_is_in_the_catalogue() {
        assert!(find("notes_holder").is_some_and(|m| m.family == Family::Boxes));
    }

    /// How far along the front the opening reaches at the level `y`: the lowest and highest x of the points under the
    /// top there, between the first board and the last.
    fn opening_between(front: &Piece, from: f64, to: f64) -> [f64; 2] {
        let under: Vec<f64> =
            front.outline().iter().filter(|p| p[1] < 90.0 - 1e-6 && p[1] > 49.0 && p[0] > from && p[0] < to).map(|p| p[0]).collect();
        [under.iter().copied().fold(f64::MAX, f64::min), under.iter().copied().fold(f64::MIN, f64::max)]
    }

    #[test]
    fn three_compartments_have_two_dividers_and_three_openings() {
        let pieces = built(&MAKER, &[("compartments", 3.0)]).unwrap();
        assert_eq!(named(&pieces, "Divider").count(), 2);
        let front = named(&pieces, "Front");
        // Every opening goes down to 40 mm under the top of the front, at 50 mm from the floor.
        let bottoms = front.outline().iter().filter(|p| (p[1] - 50.0).abs() < 1e-6).count();
        assert!(bottoms >= 3, "{bottoms} points at the bottoms of the openings");
    }

    #[test]
    fn the_opening_is_as_wide_as_asked_and_centred_on_its_compartment() {
        let pieces = built(&MAKER, &[]).unwrap();
        let front = named(&pieces, "Front");
        // A compartment of 90 starts a board in, and the opening is half of it: 45 wide round the middle, 63.
        let [left, right] = opening_between(front, 30.0, 96.0);
        assert!((left - 40.5).abs() < 0.05 && (right - 85.5).abs() < 0.05, "{left} {right}");
        assert!((front.size()[1] - 90.0).abs() < 1e-6);
    }

    #[test]
    fn the_opening_is_round_at_the_bottom() {
        let pieces = built(&MAKER, &[]).unwrap();
        let front = named(&pieces, "Front");
        // Its sides are straight for 40 - 22.5 mm, then a half circle: the lowest point is in the middle only.
        let lowest = front.outline().iter().map(|p| p[1]).fold(f64::MAX, f64::min);
        let at_the_bottom: Vec<_> =
            front.outline().iter().filter(|p| p[1] > 50.0 - 1e-6 && p[1] < 72.5 && p[0] > 30.0 && p[0] < 96.0).collect();
        assert!(lowest < 50.0 + 1e-6 && at_the_bottom.len() > 8, "{} points on the curve", at_the_bottom.len());
    }

    #[test]
    fn an_opening_that_leaves_too_little_wood_beside_it_is_refused() {
        // 90% of 90 leaves 4.5 mm each side: less than the cutter.
        let refused = built(&MAKER, &[("opening", 90.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
        assert!(built(&MAKER, &[("opening", 80.0)]).is_ok());
    }

    #[test]
    fn an_opening_too_deep_for_the_front_is_refused() {
        let refused = built(&MAKER, &[("opening_depth", 80.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }

    #[test]
    fn the_back_and_the_sides_have_no_opening() {
        let pieces = built(&MAKER, &[]).unwrap();
        assert_eq!(size_of(named(&pieces, "Back").outline())[1], 90.0);
        assert_eq!(
            named(&pieces, "Back").outline().len(),
            built(&MAKER, &[("opening_depth", 10.0)]).map(|p| named(&p, "Back").outline().len()).unwrap()
        );
    }

    #[test]
    fn a_cutter_of_6_cuts_it_from_a_board_of_18() {
        let pieces = built(&MAKER, &[("compartments", 3.0)]).unwrap();
        assert!(crate::makers::machinable(&pieces, &Common::new(18.0, 6.0, 0.2)).is_ok());
    }
}
