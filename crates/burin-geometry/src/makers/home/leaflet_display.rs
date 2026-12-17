//! A display for leaflets: an upright plate with a shelf that goes through a slot in it, and two feet that
//! stand out of the plate's front, each held by a tab through a slot.

use super::plates::rectangle;
use crate::geom::P;
use crate::makers::joints::narrowest_finger;
use crate::makers::storage::slot::slot;
use crate::makers::storage::tabbed::{Side, Tabbed};
use crate::makers::wall::rib::Rib;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};
use std::f64::consts::FRAC_PI_2;

/// How far the foot's slot is from the side of the upright and from its bottom, in mm.
const EDGE: f64 = 8.0;
/// How much board is left between the foot's slot and the shelf's slot, in mm.
const WEB: f64 = 10.0;
/// How high up the upright the shelf's slot is, as a share of its height.
const SHELF_SHARE: f64 = 0.25;
/// The least neck the shelf may have, in mm.
const NECK_LEAST: f64 = 20.0;
/// How many points an arc of a quarter turn is drawn with.
const QUARTER_STEPS: usize = 12;

/// The display's settings; lengths in mm.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width", 150.0, 120.0, 400.0),
    Setting::length("height", "Height", 200.0, 180.0, 500.0),
    Setting::length("depth", "Depth of the shelf", 40.0, 20.0, 120.0),
    Setting::length("radius", "Radius of the top corners", 8.0, 0.0, 30.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "leaflet_display",
    family: Family::Home,
    name: "Leaflet Display",
    about: "An upright plate with a shelf through a slot to hold leaflets, standing on two feet.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The upright with its slots, the shelf and the two feet.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let t = common.thickness();
    let (width, height, depth) = (values.get("width"), values.get("height"), values.get("depth"));
    let neck = width - 2.0 * (EDGE + t + common.play() + EDGE);
    if neck < NECK_LEAST {
        return Err(MakerProblem::NoRoom { what: "The display is too narrow for its feet and its shelf" });
    }
    let shelf_at = SHELF_SHARE * height;
    // The foot is a block as deep as the shelf, from the table to the shelf's underside, so it carries the
    // shelf. Its tab goes through the upright from EDGE above the table to a web below the shelf's slot.
    let foot_top = shelf_at - t / 2.0;
    let tab_top = foot_top - WEB;
    if (tab_top - EDGE) < narrowest_finger(common) {
        return Err(MakerProblem::NarrowerThanCutter { what: "A tab of the foot", width: tab_top - EDGE });
    }
    let body = vec![[0.0, EDGE], [0.0, 0.0], [depth, 0.0], [depth, foot_top], [0.0, foot_top], [0.0, tab_top]];
    let foot = Rib::new("Foot", body);
    let mut upright = Piece::new("Upright", top_rounded(width, height, values.get("radius")));
    upright = upright.with_cut(slot([width / 2.0, shelf_at], [neck + common.play(), t + common.play()], common.relief()));
    for at in [EDGE + (t + common.play()) / 2.0, width - EDGE - (t + common.play()) / 2.0] {
        upright = upright.with_cut(foot.slot_in_back(at, EDGE, common));
    }
    let shelf = Tabbed::new(width, depth).tab(Side::Top, (width - neck) / 2.0, (width + neck) / 2.0, t);
    let shelf = Piece::new("Shelf", shelf.outline(common.relief()));
    Ok(vec![upright, shelf, foot.piece(common).copies(2)])
}

/// A plate `width` wide and `height` tall from the origin with its two top corners rounded by `radius`.
fn top_rounded(width: f64, height: f64, radius: f64) -> Vec<P> {
    let r = radius.min(width / 2.0).min(height / 2.0).max(0.0);
    if r <= 0.0 {
        return rectangle(width, height);
    }
    let mut points: Vec<P> = vec![[0.0, 0.0], [width, 0.0]];
    for (centre, start) in [([width - r, height - r], 0.0), ([r, height - r], FRAC_PI_2)] {
        for step in 0..=QUARTER_STEPS {
            let angle = start + FRAC_PI_2 * step as f64 / QUARTER_STEPS as f64;
            points.push([centre[0] + r * angle.cos(), centre[1] + r * angle.sin()]);
        }
    }
    points
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named, size_of};
    use super::*;

    #[test]
    fn it_makes_an_upright_a_shelf_and_two_feet() {
        let pieces = built(&MAKER, &[]).unwrap();
        let names: Vec<_> = pieces.iter().map(Piece::name).collect();
        assert_eq!(names, ["Upright", "Shelf", "Foot"]);
        assert_eq!(named(&pieces, "Foot").count(), 2);
        assert_eq!(named(&pieces, "Upright").cuts().len(), 3);
    }

    #[test]
    fn the_shelf_is_as_wide_as_the_upright_with_a_neck_for_its_slot() {
        let pieces = built(&MAKER, &[("width", 160.0), ("depth", 50.0)]).unwrap();
        let [wide, deep] = size_of(named(&pieces, "Shelf").outline());
        assert_eq!(wide, 160.0);
        assert_eq!(deep, 50.0 + 18.0);
    }

    #[test]
    fn the_slot_for_the_shelf_is_as_wide_as_its_neck() {
        let pieces = built(&MAKER, &[("width", 160.0)]).unwrap();
        let neck = 160.0 - 2.0 * (8.0 + 18.0 + 0.2 + 8.0);
        let [wide, _] = size_of(&named(&pieces, "Upright").cuts()[0]);
        assert!((wide - (neck + 0.2)).abs() < 2.0, "{wide}");
    }

    #[test]
    fn without_a_radius_the_upright_is_a_plain_plate() {
        let pieces = built(&MAKER, &[("radius", 0.0)]).unwrap();
        assert_eq!(named(&pieces, "Upright").outline().len(), 4);
        assert!(named(&built(&MAKER, &[]).unwrap(), "Upright").outline().len() > 4);
    }

    /// The middle of a loop of points, as the middle of its box.
    fn middle_of(points: &[P]) -> P {
        let (low, high) = super::super::made::bounds(points);
        [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0]
    }

    #[test]
    fn a_foot_stands_on_the_table_level_with_the_bottom_of_the_upright() {
        let pieces = built(&MAKER, &[]).unwrap();
        let foot = named(&pieces, "Foot").outline();
        let t = 18.0;
        let lowest = foot.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
        assert!(lowest.abs() < 1e-9, "the foot's bottom is at 0: {lowest}");
        // The tab is the part of the outline left of the body; its middle gives where the foot sits on the upright.
        let tab: Vec<P> = foot.iter().filter(|p| p[0] < t / 2.0).copied().collect();
        let tab_middle = middle_of(&tab)[1];
        let upright = named(&pieces, "Upright");
        let slot_middle = middle_of(&upright.cuts()[1])[1];
        assert!((slot_middle - tab_middle).abs() < 1e-6, "the foot's bottom, in the upright, is {}", slot_middle - tab_middle);
    }

    #[test]
    fn a_foot_reaches_the_underside_of_the_shelf_and_keeps_a_web_below_its_slot() {
        let pieces = built(&MAKER, &[]).unwrap();
        let foot = named(&pieces, "Foot").outline();
        let upright = named(&pieces, "Upright");
        let shelf_slot = middle_of(&upright.cuts()[0]);
        let underside = shelf_slot[1] - 18.0 / 2.0;
        let top = foot.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
        assert!((top - underside).abs() < 1e-6, "{top} {underside}");
        let (_, foot_slot_high) = super::super::made::bounds(&upright.cuts()[1]);
        let (shelf_slot_low, _) = super::super::made::bounds(&upright.cuts()[0]);
        assert!(shelf_slot_low[1] - foot_slot_high[1] > 2.0 * 3.0, "{} {}", shelf_slot_low[1], foot_slot_high[1]);
    }
}
