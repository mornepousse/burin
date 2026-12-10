//! The job's unit of length, and the places on the job things are measured from.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(in crate::ui) enum Units {
    Inches,
    Mm,
}

impl Units {
    pub(in crate::ui) fn word(self) -> &'static str {
        match self {
            Units::Inches => crate::i18n::tr("inches"),
            Units::Mm => "mm",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(in crate::ui) enum Datum {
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
    pub(in crate::ui) fn label(self) -> &'static str {
        match self {
            Datum::BottomLeft => crate::i18n::tr("Bottom Left"),
            Datum::BottomRight => crate::i18n::tr("Bottom Right"),
            Datum::TopLeft => crate::i18n::tr("Top Left"),
            Datum::TopRight => crate::i18n::tr("Top Right"),
            Datum::Centre => crate::i18n::tr("Center"),
            Datum::Left => crate::i18n::tr("Middle of the left side"),
            Datum::Right => crate::i18n::tr("Middle of the right side"),
            Datum::Top => crate::i18n::tr("Middle of the top"),
            Datum::Bottom => crate::i18n::tr("Middle of the bottom"),
        }
    }
}
