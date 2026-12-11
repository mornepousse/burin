//! The codes of shops and goods.

use super::encoder::Made;
use super::{CodeError, CodeKind, CodeOptions};

mod books;
mod data_bar;
mod ean;
mod goods;
mod gs1_data;
mod gs1_numbers;
#[cfg(test)]
mod tests;

pub(super) fn encoded(kind: CodeKind, text: &str, options: &CodeOptions) -> Made {
    use CodeKind::*;
    match kind {
        Gs1Qr | Gs1DataMatrix | Gs1DotCode | Gs1_128 | DataBarExpanded | DataBarExpandedStacked => goods::described(kind, text, options),
        DataBar | DataBarStacked | DataBarStackedOmni | DataBarLimited => data_bar::code(kind, text),
        Sscc => goods::sscc(text),
        Itf14 => goods::itf14(text),
        Isbn => books::isbn(text),
        Issn => books::issn(text),
        Ismn => books::ismn(text),
        _ => ean::code(kind, text),
    }
}
