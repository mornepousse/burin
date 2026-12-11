//! The kinds of codes.

use super::catalogue::kind_info;
use super::CodeFamily;
use crate::base::i18n::tr;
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
    Gs1Qr,
    Gs1DataMatrix,
    Gs1DotCode,
    Ean13,
    Ean8,
    UpcA,
    UpcE,
    Ean2,
    Ean5,
    Isbn,
    Issn,
    Ismn,
    Gs1_128,
    Sscc,
    Itf14,
    DataBar,
    DataBarStacked,
    DataBarStackedOmni,
    DataBarLimited,
    DataBarExpanded,
    DataBarExpandedStacked,
    Code128,
    Code39,
    Code39Full,
    Logmars,
    Vin,
    Code93,
    Codabar,
    Code11,
    Msi,
    Plessey,
    Itf,
    Industrial25,
    Iata25,
    Matrix25,
    Telepen,
    Pharmacode,
    Pharmacode2,
    Code32,
    Pzn,
    Hibc39,
    Hibc128,
    HibcDataMatrix,
    HibcQr,
    Postnet,
    Planet,
    IntelligentMail,
    RoyalMail,
    Kix,
    Mailmark,
    AustraliaPost,
    JapanPost,
    Leitcode,
    Identcode,
    ParcelNumber,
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
    pub const ALL: [CodeKind; 67] = [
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
        CodeKind::Gs1Qr,
        CodeKind::Gs1DataMatrix,
        CodeKind::Gs1DotCode,
        CodeKind::Ean13,
        CodeKind::Ean8,
        CodeKind::UpcA,
        CodeKind::UpcE,
        CodeKind::Ean2,
        CodeKind::Ean5,
        CodeKind::Isbn,
        CodeKind::Issn,
        CodeKind::Ismn,
        CodeKind::Gs1_128,
        CodeKind::Sscc,
        CodeKind::Itf14,
        CodeKind::DataBar,
        CodeKind::DataBarStacked,
        CodeKind::DataBarStackedOmni,
        CodeKind::DataBarLimited,
        CodeKind::DataBarExpanded,
        CodeKind::DataBarExpandedStacked,
        CodeKind::Code128,
        CodeKind::Code39,
        CodeKind::Code39Full,
        CodeKind::Logmars,
        CodeKind::Vin,
        CodeKind::Code93,
        CodeKind::Codabar,
        CodeKind::Code11,
        CodeKind::Msi,
        CodeKind::Plessey,
        CodeKind::Itf,
        CodeKind::Industrial25,
        CodeKind::Iata25,
        CodeKind::Matrix25,
        CodeKind::Telepen,
        CodeKind::Pharmacode,
        CodeKind::Pharmacode2,
        CodeKind::Code32,
        CodeKind::Pzn,
        CodeKind::Hibc39,
        CodeKind::Hibc128,
        CodeKind::HibcDataMatrix,
        CodeKind::HibcQr,
        CodeKind::Postnet,
        CodeKind::Planet,
        CodeKind::IntelligentMail,
        CodeKind::RoyalMail,
        CodeKind::Kix,
        CodeKind::Mailmark,
        CodeKind::AustraliaPost,
        CodeKind::JapanPost,
        CodeKind::Leitcode,
        CodeKind::Identcode,
        CodeKind::ParcelNumber,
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
        matches!(self, Code39 | Code39Full | Logmars | Msi | Itf | Industrial25 | Iata25 | Matrix25)
    }

    /// Whether the code says how much of it can be spoiled: the others have no choice.
    pub fn correction_is_a_choice(self) -> bool {
        use CodeKind::*;
        matches!(self, Qr | MicroQr | RectQr | Pdf417 | HanXin | Gs1Qr | HibcQr)
    }

    /// Whether it holds a text long enough for a contact or a web page.
    pub fn holds_any_text(self) -> bool {
        use CodeKind::*;
        matches!(self, Qr | RectQr | DataMatrix | DataMatrixRect | Aztec | Pdf417)
    }

    /// Whether a code can be made larger than its text needs (`CodeOptions::smallest_columns`).
    pub fn size_is_a_choice(self) -> bool {
        use CodeKind::*;
        matches!(self, Qr | Gs1Qr | HibcQr | DataMatrix | HibcDataMatrix)
    }

    /// The empty room a reader needs around the code, in modules: left, right, below and above.
    pub(super) fn quiet_zone(self) -> [usize; 4] {
        kind_info(self).quiet_zone
    }
}
