//! The table of the kinds of codes: their names, their families, what they are for.

use super::code_kind::CodeShape;
use super::{CodeFamily, CodeKind};

/// What is known of a kind of code. The wordings are in English.
pub(super) struct KindInfo {
    pub(super) name: &'static str,
    pub(super) family: CodeFamily,
    pub(super) shape: CodeShape,
    /// The empty room around it, in modules: left, right, below and above.
    pub(super) quiet_zone: [usize; 4],
    /// How tall its bars usually are, in modules.
    pub(super) usual_height: f64,
    pub(super) used_for: &'static str,
    pub(super) accepts: &'static str,
}

pub(super) fn kind_info(kind: CodeKind) -> KindInfo {
    use CodeFamily::*;
    use CodeShape::*;
    let info = |name, family, shape, quiet_zone, usual_height, used_for, accepts| KindInfo {
        name,
        family,
        shape,
        quiet_zone,
        usual_height,
        used_for,
        accepts,
    };
    match kind {
        CodeKind::Qr => {
            info("QR code", Square, Squares, [4, 4, 4, 4], 0.0, "The one every phone reads: web addresses, Wi-Fi, texts.", "Any text.")
        }
        CodeKind::MicroQr => info(
            "Micro QR code",
            Square,
            Squares,
            [2, 2, 2, 2],
            0.0,
            "A very small QR code for a few characters. Most phones don't read it.",
            "A very short text: 35 digits or 15 letters at most.",
        ),
        CodeKind::RectQr => info(
            "Rectangular QR code (rMQR)",
            Square,
            Squares,
            [2, 2, 2, 2],
            0.0,
            "A long and low QR code for narrow places. Most phones don't read it.",
            "Any text.",
        ),
        CodeKind::DataMatrix => {
            info("Data Matrix", Square, Squares, [1, 1, 1, 1], 0.0, "Marking parts in industry: the smallest for its text.", "Any text.")
        }
        CodeKind::DataMatrixRect => info(
            "Data Matrix, rectangular",
            Square,
            Squares,
            [1, 1, 1, 1],
            0.0,
            "A Data Matrix for a rod or a narrow edge.",
            "A text of some 70 letters or 110 digits at most.",
        ),
        CodeKind::Aztec => info(
            "Aztec",
            Square,
            Squares,
            [0, 0, 0, 0],
            0.0,
            "Train and plane tickets. It needs no empty room around.",
            "Any text in a language of Western Europe.",
        ),
        CodeKind::AztecRune => {
            info("Aztec rune", Square, Squares, [0, 0, 0, 0], 0.0, "A tiny mark that holds one small number.", "A number from 0 to 255.")
        }
        CodeKind::Pdf417 => info(
            "PDF417",
            Square,
            Squares,
            [2, 2, 2, 2],
            0.0,
            "Identity cards, licences, boarding passes: rows of small bars.",
            "Any text.",
        ),
        CodeKind::MicroPdf417 => info("MicroPDF417", Square, Squares, [1, 1, 1, 1], 0.0, "A smaller PDF417 for little parts.", "Any text."),
        CodeKind::MaxiCode => info(
            "MaxiCode",
            Square,
            Hexagons,
            [1, 1, 1, 1],
            0.0,
            "Parcels sorted at speed: hexagons round a target. Always about 28 mm wide for parcel sorters.",
            "Up to 93 characters of a language of Western Europe.",
        ),
        CodeKind::HanXin => info(
            "Han Xin",
            Square,
            Squares,
            [3, 3, 3, 3],
            0.0,
            "China's own square code.",
            "About thirty letters without accents, digits or signs of a keyboard.",
        ),
        CodeKind::DotCode => info(
            "DotCode",
            Square,
            Dots,
            [3, 3, 3, 3],
            0.0,
            "Separate dots, which can be drilled: one hole for each.",
            "Letters without accents, digits and the signs of a keyboard.",
        ),
        CodeKind::Ean13 => info(
            "EAN-13",
            Shop,
            Bars,
            [11, 7, 0, 0],
            69.0,
            "Articles sold in shops everywhere.",
            "12 digits, or 13 with the check digit; after a +, the 2 or 5 digits of a small code beside it.",
        ),
        CodeKind::Ean8 => info(
            "EAN-8",
            Shop,
            Bars,
            [7, 7, 0, 0],
            55.0,
            "Small articles sold in shops.",
            "7 digits, or 8 with the check digit; after a +, the 2 or 5 digits of a small code beside it.",
        ),
        CodeKind::UpcA => info(
            "UPC-A",
            Shop,
            Bars,
            [9, 9, 0, 0],
            69.0,
            "Articles sold in shops in North America.",
            "11 digits, or 12 with the check digit; after a +, the 2 or 5 digits of a small code beside it.",
        ),
        CodeKind::Code128 => info(
            "Code 128",
            Industry,
            Bars,
            [10, 10, 0, 0],
            50.0,
            "Labels of every sort: the usual bar code for a text or a serial number.",
            "Letters without accents, digits and the signs of a keyboard.",
        ),
        CodeKind::Code39 => info(
            "Code 39",
            Industry,
            Bars,
            [10, 10, 0, 0],
            50.0,
            "Industry and inventories: old, long, read by everything.",
            "Capitals without accents, digits, spaces and - . $ / + %.",
        ),
        CodeKind::Itf => {
            info("ITF (2 of 5)", Industry, Bars, [10, 10, 0, 0], 50.0, "Boxes and stores: digits two by two.", "An even number of digits.")
        }
    }
}
