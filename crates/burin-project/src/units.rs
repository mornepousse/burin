//! The job's unit of length, and the places on the job things are measured from.

use burin_geometry::geom::P;
use serde::{Deserialize, Serialize};

/// How far rounding may move a default in inches, as a share of it: 15 mm becomes 0.6 rather than
/// 0.5906, 0.3 mm 0.012 rather than 0.0118.
const DEFAULT_ROUNDING_SHARE: f64 = 0.05;
/// Millimetres in an inch.
const MM_PER_INCH: f64 = 25.4;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Units {
    Inches,
    Mm,
}

impl Units {
    pub fn word(self) -> &'static str {
        match self {
            Units::Inches => burin_base::i18n::tr("inches"),
            Units::Mm => "mm",
        }
    }

    /// A default length given in millimetres, in this unit. In inches it is rounded to a plain
    /// number (15 mm is 0.6, 25 mm 1.0), so a default never shows as 0.5906. Only for the first
    /// values of a form or a job: a length the person typed or a toolpath's own is never rounded.
    pub fn default_length(self, mm: f64) -> f64 {
        match self {
            Units::Mm => mm,
            Units::Inches => plain_number(mm / MM_PER_INCH),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Datum {
    BottomLeft,
    BottomRight,
    TopLeft,
    TopRight,
    Centre,
    /// The middles of the four sides: for placing and holding shapes (the job's zero keeps to the
    /// corners and the centre).
    Left,
    Right,
    Top,
    Bottom,
}

impl Datum {
    pub fn label(self) -> &'static str {
        match self {
            Datum::BottomLeft => burin_base::i18n::tr("Bottom Left"),
            Datum::BottomRight => burin_base::i18n::tr("Bottom Right"),
            Datum::TopLeft => burin_base::i18n::tr("Top Left"),
            Datum::TopRight => burin_base::i18n::tr("Top Right"),
            Datum::Centre => burin_base::i18n::tr("Center"),
            Datum::Left => burin_base::i18n::tr("Middle of the left side"),
            Datum::Right => burin_base::i18n::tr("Middle of the right side"),
            Datum::Top => burin_base::i18n::tr("Middle of the top"),
            Datum::Bottom => burin_base::i18n::tr("Middle of the bottom"),
        }
    }

    /// This place on a box, from its bottom left corner to its top right one.
    pub fn of_box(self, lo: P, hi: P) -> P {
        match self {
            Datum::BottomLeft => lo,
            Datum::BottomRight => [hi[0], lo[1]],
            Datum::TopLeft => [lo[0], hi[1]],
            Datum::TopRight => hi,
            Datum::Centre => [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0],
            Datum::Left => [lo[0], (lo[1] + hi[1]) / 2.0],
            Datum::Right => [hi[0], (lo[1] + hi[1]) / 2.0],
            Datum::Top => [(lo[0] + hi[0]) / 2.0, hi[1]],
            Datum::Bottom => [(lo[0] + hi[0]) / 2.0, lo[1]],
        }
    }
}

/// The roundest number near `value`: a whole number of 5, 2 or 1 times a power of ten, the
/// largest step that moves it by `DEFAULT_ROUNDING_SHARE` of itself at most.
fn plain_number(value: f64) -> f64 {
    if !value.is_finite() || value == 0.0 {
        return value;
    }
    let top = value.abs().log10().ceil() as i32;
    for power in (top - 8..=top).rev() {
        for step in [5.0, 2.0, 1.0] {
            // Counted in whole steps, then divided by the power of ten: 0.6 is 6 / 10, not 3 * 0.2,
            // which is a hair off.
            let tens = 10f64.powi(power.abs());
            let rounded =
                if power < 0 { (value * tens / step).round() * step / tens } else { (value / (step * tens)).round() * step * tens };
            if rounded != 0.0 && ((rounded - value) / value).abs() <= DEFAULT_ROUNDING_SHARE {
                return rounded;
            }
        }
    }
    value
}

#[cfg(test)]
mod tests {
    use super::Units;

    #[test]
    fn defaults_in_inches_are_plain_numbers() {
        let inches = |mm: f64| Units::Inches.default_length(mm);
        assert_eq!(inches(15.0), 0.6);
        assert_eq!(inches(25.0), 1.0);
        assert_eq!(inches(0.3), 0.012);
        assert_eq!(inches(0.2), 0.008);
        assert_eq!(inches(300.0), 12.0);
        assert_eq!(inches(3.0), 0.12);
        assert_eq!(inches(0.0), 0.0);
        assert_eq!(Units::Mm.default_length(15.0), 15.0);
    }

    #[test]
    fn a_default_moves_by_five_percent_at_most() {
        for tenths in 1..2000 {
            let mm = f64::from(tenths) / 10.0;
            let exact = mm / 25.4;
            let rounded = Units::Inches.default_length(mm);
            assert!(((rounded - exact) / exact).abs() <= 0.05 + 1e-12, "{mm} mm became {rounded} inch");
        }
    }
}
