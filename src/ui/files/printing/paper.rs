//! The paper a drawing is printed on.

use crate::i18n::tr;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Paper {
    /// One page the size of the job: nothing to work out, the drawing as it is.
    JobSize,
    A4,
    A3,
    Letter,
}

impl Paper {
    /// Every paper the form offers, in the order shown.
    pub(super) const ALL: [Paper; 4] = [Paper::JobSize, Paper::A4, Paper::A3, Paper::Letter];

    pub(super) fn name(self) -> &'static str {
        match self {
            Paper::JobSize => tr("Size of the job"),
            Paper::A4 => "A4",
            Paper::A3 => "A3",
            Paper::Letter => "Letter",
        }
    }

    /// Width and height upright, in points.
    pub(super) fn size(self) -> Option<[f64; 2]> {
        let mm = |w: f64, h: f64| Some([w * 72.0 / 25.4, h * 72.0 / 25.4]);
        match self {
            Paper::JobSize => None,
            Paper::A4 => mm(210.0, 297.0),
            Paper::A3 => mm(297.0, 420.0),
            Paper::Letter => Some([612.0, 792.0]),
        }
    }
}
