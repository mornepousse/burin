//! The codes of medicines and hospitals.

use super::encoder::Made;
use super::{CodeError, CodeKind, CodeOptions};

mod hospital;
mod medicines;
mod pharmacode;
#[cfg(test)]
mod tests;

pub(super) fn encoded(kind: CodeKind, text: &str, options: &CodeOptions) -> Made {
    match kind {
        CodeKind::Pharmacode | CodeKind::Pharmacode2 => pharmacode::code(kind, text),
        CodeKind::Code32 => medicines::code32(text),
        CodeKind::Pzn => medicines::pzn(text),
        _ => hospital::code(kind, text, options),
    }
}
