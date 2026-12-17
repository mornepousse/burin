//! A gauge to find the size of a drill bit: a plate with a slot that grows from one size to the next in steps.
//! Slide the bit down the slot until it stops; the size is engraved by the step it stops in. A slot narrower
//! than the cutter can't be cut, so a size below the cutter's width is refused.

use super::engraved_text::{engraved_at, width_of};
use super::plates::rectangle;
use crate::geom::P;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The board left round the slot, in mm.
const MARGIN: f64 = 10.0;
/// The biggest digits engraved, and their height as a share of a step, in mm.
const DIGITS_MOST: f64 = 8.0;
const DIGITS_SHARE: f64 = 0.6;

/// The gauge's settings; lengths in mm. The sizes are the width of the slot at each step, counted from the
/// narrowest, at the bottom.
const SETTINGS: &[Setting] = &[
    Setting::length("smallest", "Smallest size", 6.5, 1.0, 30.0),
    Setting::length("growth", "Growth from one size to the next", 0.5, 0.1, 5.0),
    Setting::count("sizes", "Sizes", 12, 2, 24),
    Setting::length("step", "Length of a step", 12.0, 6.0, 40.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "drill_gauge",
    family: Family::Home,
    name: "Drill Gauge",
    about: "A plate with a slot that widens by steps, with the size of each step engraved beside it, to measure a drill bit.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The plate with its slot and the sizes engraved.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (smallest, growth, sizes, step) = (values.get("smallest"), values.get("growth"), values.count("sizes"), values.get("step"));
    if smallest < common.cutter() {
        return Err(MakerProblem::NarrowerThanCutter { what: "The smallest size", width: smallest });
    }
    if step < common.cutter() {
        return Err(MakerProblem::NarrowerThanCutter { what: "A step of the gauge", width: step });
    }
    let widths: Vec<f64> = (0..sizes).map(|k| smallest + growth * k as f64).collect();
    let biggest = widths[sizes - 1];
    let digits = (DIGITS_SHARE * step).min(DIGITS_MOST);
    let label_zone = label_zone_for(&widths, digits);
    let across = label_zone + MARGIN + biggest + MARGIN;
    let up = sizes as f64 * step + 2.0 * MARGIN;
    let middle = label_zone + MARGIN + biggest / 2.0;
    let mut plate = Piece::new("Gauge", rectangle(across, up)).with_cut(staircase(&widths, step, middle));
    for (k, width) in widths.iter().enumerate() {
        let at = [label_zone / 2.0, MARGIN + (k as f64 + 0.5) * step];
        plate = engraved_at(plate, &trimmed(*width), digits, at);
    }
    Ok(vec![plate])
}

/// How wide the strip for the labels is: room for the longest label as engraved with these digits, and half a margin.
fn label_zone_for(widths: &[f64], digits: f64) -> f64 {
    let mut longest: f64 = 0.0;
    for width in widths {
        longest = longest.max(width_of(&trimmed(*width), digits));
    }
    longest + MARGIN / 2.0
}

/// The outline of the slot: `widths` of the steps from the bottom up, each `step` tall, centred on `middle`.
fn staircase(widths: &[f64], step: f64, middle: f64) -> Vec<P> {
    let mut right: Vec<P> = Vec::new();
    let mut left: Vec<P> = Vec::new();
    for (k, width) in widths.iter().enumerate() {
        let (low, high) = (MARGIN + k as f64 * step, MARGIN + (k + 1) as f64 * step);
        right.extend([[middle + width / 2.0, low], [middle + width / 2.0, high]]);
        left.extend([[middle - width / 2.0, low], [middle - width / 2.0, high]]);
    }
    left.reverse();
    right.extend(left);
    right
}

/// A size written with at most two decimals: 6.5, 7, 8.25.
fn trimmed(size: f64) -> String {
    ((size * 100.0).round() / 100.0).to_string()
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, built_with_cutter, named, size_of};
    use super::*;

    #[test]
    fn it_makes_one_plate_with_a_slot_as_wide_as_the_biggest_size() {
        let pieces = built(&MAKER, &[("smallest", 6.5), ("growth", 0.5), ("sizes", 12.0)]).unwrap();
        assert_eq!(pieces.len(), 1);
        let gauge = named(&pieces, "Gauge");
        assert_eq!(gauge.cuts().len(), 1);
        assert!((size_of(&gauge.cuts()[0])[0] - 12.0).abs() < 1e-9);
    }

    #[test]
    fn the_slot_has_a_step_for_each_size_and_each_is_wider_than_the_one_below() {
        let outline = staircase(&[7.0, 8.0, 9.0], 12.0, 50.0);
        assert_eq!(outline.len(), 12);
        let across_at = |y: f64| {
            let xs: Vec<f64> = outline.iter().filter(|p| (p[1] - y).abs() < 1e-9).map(|p| p[0]).collect();
            xs.iter().cloned().fold(f64::MIN, f64::max) - xs.iter().cloned().fold(f64::MAX, f64::min)
        };
        assert!((across_at(10.0) - 7.0).abs() < 1e-9);
        assert!((across_at(34.0) - 9.0).abs() < 1e-9);
    }

    #[test]
    fn each_size_is_engraved_beside_its_step() {
        let pieces = built(&MAKER, &[]).unwrap();
        assert!(named(&pieces, "Gauge").engraved().len() >= 12);
    }

    #[test]
    fn a_smallest_size_the_cutter_cannot_cut_is_refused_and_one_it_can_cut_is_not() {
        let refused = built(&MAKER, &[("smallest", 5.0)]);
        assert!(matches!(refused, Err(MakerProblem::NarrowerThanCutter { .. })), "{refused:?}");
        let allowed = built(&MAKER, &[("smallest", 6.0)]);
        assert!(allowed.is_ok(), "{allowed:?}");
        let refused = built_with_cutter(&MAKER, &[], 8.0);
        assert!(matches!(refused, Err(MakerProblem::NarrowerThanCutter { .. })), "{refused:?}");
    }

    #[test]
    fn a_3_mm_cutter_makes_a_gauge_that_starts_at_3_mm() {
        let pieces = built_with_cutter(&MAKER, &[("smallest", 3.0)], 3.0).unwrap();
        let slot = size_of(&named(&pieces, "Gauge").cuts()[0]);
        let narrowest = 3.0;
        assert!(slot[0] >= narrowest);
        let refused = built_with_cutter(&MAKER, &[("smallest", 2.9)], 3.0);
        assert!(matches!(refused, Err(MakerProblem::NarrowerThanCutter { .. })), "{refused:?}");
    }

    #[test]
    fn the_longest_label_at_the_biggest_size_fits_on_the_plate() {
        // The widest labels: three digits, a point and two decimals, on the smallest steps (the smallest digits).
        let changes = [("smallest", 30.0), ("growth", 5.0), ("sizes", 24.0), ("step", 6.0)];
        let pieces = built(&MAKER, &changes).unwrap();
        assert_fits(named(&pieces, "Gauge"));
        let changes = [("smallest", 29.87), ("growth", 4.99), ("sizes", 24.0), ("step", 40.0)];
        let pieces = built(&MAKER, &changes).unwrap();
        assert_fits(named(&pieces, "Gauge"));
    }

    /// The engraving of a gauge lies on the plate, to the left of the slot.
    fn assert_fits(gauge: &Piece) {
        let plate = size_of(gauge.outline());
        let slot_left = gauge.cuts()[0].iter().map(|p| p[0]).fold(f64::MAX, f64::min);
        for line in gauge.engraved() {
            for point in line {
                assert!(point[0] >= 0.0 && point[0] <= slot_left, "{point:?} not in 0..{slot_left}, plate {plate:?}");
            }
        }
    }

    #[test]
    fn a_five_character_label_has_room_when_the_sizes_are_written_with_decimals() {
        let pieces = built(&MAKER, &[("smallest", 10.25), ("growth", 0.25), ("sizes", 4.0)]).unwrap();
        assert_fits(named(&pieces, "Gauge"));
    }
}
