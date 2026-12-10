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
        CodeKind::Gs1Qr => info(
            "GS1 QR code",
            Shop,
            Squares,
            [4, 4, 4, 4],
            0.0,
            "Goods: the article's number, batch and dates in a QR code.",
            "Numbers in brackets, each followed by its data: (01)09501101530003(10)ABC.",
        ),
        CodeKind::Gs1DataMatrix => info(
            "GS1 DataMatrix",
            Shop,
            Squares,
            [1, 1, 1, 1],
            0.0,
            "Medicines and goods: the article's number, batch and dates.",
            "Numbers in brackets, each followed by its data: (01)09501101530003(10)ABC.",
        ),
        CodeKind::Gs1DotCode => info(
            "GS1 DotCode",
            Shop,
            Dots,
            [3, 3, 3, 3],
            0.0,
            "Goods marked at speed, as dots.",
            "Numbers in brackets, each followed by its data: (01)09501101530003(10)ABC.",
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
        CodeKind::Ean8 => {
            info("EAN-8", Shop, Bars, [7, 7, 0, 0], 55.0, "Small articles sold in shops.", "7 digits, or 8 with the check digit.")
        }
        CodeKind::UpcA => info(
            "UPC-A",
            Shop,
            Bars,
            [9, 9, 0, 0],
            69.0,
            "Articles sold in shops in North America.",
            "11 digits, or 12 with the check digit; after a +, the 2 or 5 digits of a small code beside it.",
        ),
        CodeKind::UpcE => info(
            "UPC-E",
            Shop,
            Bars,
            [9, 7, 0, 0],
            69.0,
            "Small articles sold in shops in North America.",
            "6 digits, 7 with the first one (0 or 1), or 8 with the check digit too.",
        ),
        CodeKind::Ean2 => {
            info("EAN-2 add-on", Shop, Bars, [7, 5, 0, 0], 50.0, "The small code beside a magazine's: its issue.", "2 digits.")
        }
        CodeKind::Ean5 => info("EAN-5 add-on", Shop, Bars, [7, 5, 0, 0], 50.0, "The small code beside a book's: its price.", "5 digits."),
        CodeKind::Isbn => info(
            "ISBN",
            Shop,
            Bars,
            [11, 7, 0, 0],
            69.0,
            "Books.",
            "The book's number, with or without hyphens, and after a + the 2 or 5 digits of the small code beside it.",
        ),
        CodeKind::Issn => info(
            "ISSN",
            Shop,
            Bars,
            [11, 7, 0, 0],
            69.0,
            "Newspapers and magazines.",
            "The 8 characters of the number, as 2049-3630, and after a + the 2 or 5 digits of the issue.",
        ),
        CodeKind::Ismn => info(
            "ISMN",
            Shop,
            Bars,
            [11, 7, 0, 0],
            69.0,
            "Printed music.",
            "The 13 digits starting with 9790, or the older form starting with M.",
        ),
        CodeKind::Gs1_128 => info(
            "GS1-128",
            Shop,
            Bars,
            [10, 10, 0, 0],
            32.0,
            "Boxes and pallets: the article's number, batch and dates.",
            "Numbers in brackets, each followed by its data: (01)09501101530003(10)ABC.",
        ),
        CodeKind::Sscc => info(
            "SSCC",
            Shop,
            Bars,
            [10, 10, 0, 0],
            32.0,
            "The number of a pallet or a parcel.",
            "18 digits, or 17 and the last one is worked out.",
        ),
        CodeKind::Itf14 => info(
            "ITF-14",
            Shop,
            Bars,
            [0, 0, 0, 0],
            32.0,
            "Cardboard boxes, with a thick frame round the bars.",
            "The 14 digits of the article's number, or 13 and the last one is worked out.",
        ),
        CodeKind::DataBar => info(
            "GS1 DataBar",
            Shop,
            Bars,
            [0, 0, 0, 0],
            33.0,
            "Fruit, vegetables and small articles.",
            "The 14 digits of the article's number, or 13 and the last one is worked out.",
        ),
        CodeKind::DataBarStacked => info(
            "GS1 DataBar, stacked",
            Shop,
            Squares,
            [0, 0, 0, 0],
            0.0,
            "Fruit and very small articles, in two rows.",
            "The 14 digits of the article's number, or 13 and the last one is worked out.",
        ),
        CodeKind::DataBarStackedOmni => info(
            "GS1 DataBar, stacked, for any direction",
            Shop,
            Squares,
            [0, 0, 0, 0],
            0.0,
            "Fruit at the till, in two tall rows.",
            "The 14 digits of the article's number, or 13 and the last one is worked out.",
        ),
        CodeKind::DataBarLimited => info(
            "GS1 DataBar Limited",
            Shop,
            Bars,
            [0, 0, 0, 0],
            10.0,
            "Very small articles that aren't sold at a till.",
            "The 14 digits of an article's number that starts with 0 or 1, or 13 and the last one is worked out.",
        ),
        CodeKind::DataBarExpanded => info(
            "GS1 DataBar Expanded",
            Shop,
            Bars,
            [0, 0, 0, 0],
            34.0,
            "Goods sold by weight, and coupons: the article with its weight, price or date.",
            "Numbers in brackets, each followed by its data: (01)09501101530003(10)ABC.",
        ),
        CodeKind::DataBarExpandedStacked => info(
            "GS1 DataBar Expanded, stacked",
            Shop,
            Squares,
            [0, 0, 0, 0],
            0.0,
            "The same on several rows.",
            "Numbers in brackets, each followed by its data: (01)09501101530003(10)ABC.",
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
