//! The kinds of codes.

use crate::i18n::tr;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CodeKind {
    Qr,
    DataMatrix,
    Code128,
    Code39,
    Ean13,
    Ean8,
    UpcA,
    /// Digits two by two, one in the bars and one in the gaps between them.
    Itf,
}

impl CodeKind {
    pub const ALL: [CodeKind; 8] = [
        CodeKind::Qr,
        CodeKind::DataMatrix,
        CodeKind::Code128,
        CodeKind::Code39,
        CodeKind::Ean13,
        CodeKind::Ean8,
        CodeKind::UpcA,
        CodeKind::Itf,
    ];

    pub fn name(self) -> &'static str {
        match self {
            CodeKind::Qr => tr("QR code"),
            CodeKind::DataMatrix => tr("Data Matrix"),
            CodeKind::Code128 => tr("Code 128"),
            CodeKind::Code39 => tr("Code 39"),
            CodeKind::Ean13 => tr("EAN-13"),
            CodeKind::Ean8 => tr("EAN-8"),
            CodeKind::UpcA => tr("UPC-A"),
            CodeKind::Itf => tr("ITF (2 of 5)"),
        }
    }

    /// Bars side by side, rather than squares.
    pub fn is_bars(self) -> bool {
        !matches!(self, CodeKind::Qr | CodeKind::DataMatrix)
    }

    /// The empty room a reader needs around the code, in modules: left, right, below and above.
    pub(super) fn quiet_zone(self) -> [usize; 4] {
        match self {
            CodeKind::Qr => [4; 4],
            CodeKind::DataMatrix => [1; 4],
            CodeKind::Code128 | CodeKind::Code39 | CodeKind::Itf => [10, 10, 0, 0],
            CodeKind::Ean13 => [11, 7, 0, 0],
            CodeKind::Ean8 => [7, 7, 0, 0],
            CodeKind::UpcA => [9, 9, 0, 0],
        }
    }
}
