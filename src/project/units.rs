//! The job's unit of length, and the places on the job things are measured from.

use crate::geometry::geom::P;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Units {
    Inches,
    Mm,
}

impl Units {
    pub fn word(self) -> &'static str {
        match self {
            Units::Inches => crate::base::i18n::tr("inches"),
            Units::Mm => "mm",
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
            Datum::BottomLeft => crate::base::i18n::tr("Bottom Left"),
            Datum::BottomRight => crate::base::i18n::tr("Bottom Right"),
            Datum::TopLeft => crate::base::i18n::tr("Top Left"),
            Datum::TopRight => crate::base::i18n::tr("Top Right"),
            Datum::Centre => crate::base::i18n::tr("Center"),
            Datum::Left => crate::base::i18n::tr("Middle of the left side"),
            Datum::Right => crate::base::i18n::tr("Middle of the right side"),
            Datum::Top => crate::base::i18n::tr("Middle of the top"),
            Datum::Bottom => crate::base::i18n::tr("Middle of the bottom"),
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
