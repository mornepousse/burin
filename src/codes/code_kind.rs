//! The kinds of codes.

use super::catalogue::kind_info;
use super::CodeFamily;
use crate::i18n::tr;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CodeKind {
    Qr,
    MicroQr,
    RectQr,
    DataMatrix,
    DataMatrixRect,
    Aztec,
    AztecRune,
    Pdf417,
    MicroPdf417,
    MaxiCode,
    HanXin,
    DotCode,
    Ean13,
    Ean8,
    UpcA,
    Code128,
    Code39,
    Itf,
}

/// What a kind of code is drawn with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeShape {
    /// Squares, or rows of small bars of a height of their own.
    Squares,
    /// Bars, as tall as asked.
    Bars,
    /// Separate round dots.
    Dots,
    /// Hexagons, and rings.
    Hexagons,
}

impl CodeKind {
    /// Every kind, those of a family together.
    pub const ALL: [CodeKind; 18] = [
        CodeKind::Qr,
        CodeKind::MicroQr,
        CodeKind::RectQr,
        CodeKind::DataMatrix,
        CodeKind::DataMatrixRect,
        CodeKind::Aztec,
        CodeKind::AztecRune,
        CodeKind::Pdf417,
        CodeKind::MicroPdf417,
        CodeKind::MaxiCode,
        CodeKind::HanXin,
        CodeKind::DotCode,
        CodeKind::Ean13,
        CodeKind::Ean8,
        CodeKind::UpcA,
        CodeKind::Code128,
        CodeKind::Code39,
        CodeKind::Itf,
    ];

    pub fn name(self) -> &'static str {
        tr(kind_info(self).name)
    }

    pub fn family(self) -> CodeFamily {
        kind_info(self).family
    }

    /// Where it is used, in a few words.
    pub fn used_for(self) -> &'static str {
        tr(kind_info(self).used_for)
    }

    /// The text it takes.
    pub fn accepts(self) -> &'static str {
        tr(kind_info(self).accepts)
    }

    pub fn shape(self) -> CodeShape {
        kind_info(self).shape
    }

    /// Bars as tall as asked, rather than a size that goes with the width.
    pub fn is_bars(self) -> bool {
        self.shape() == CodeShape::Bars
    }

    /// The usual height of its bars, in modules; 0 without bars.
    pub fn usual_height(self) -> f64 {
        kind_info(self).usual_height
    }

    /// Whether a check digit can be added to it or left out: the others always have theirs, or
    /// never.
    pub fn check_digit_is_a_choice(self) -> bool {
        use CodeKind::*;
        matches!(self, Code39 | Itf)
    }

    /// Whether the code says how much of it can be spoiled: the others have no choice.
    pub fn correction_is_a_choice(self) -> bool {
        use CodeKind::*;
        matches!(self, Qr | MicroQr | RectQr | Pdf417 | HanXin)
    }

    /// The empty room a reader needs around the code, in modules: left, right, below and above.
    pub(super) fn quiet_zone(self) -> [usize; 4] {
        kind_info(self).quiet_zone
    }
}
