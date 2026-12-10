//! The codes of the post.

use super::encoder::Made;
use super::{CodeError, CodeKind};

mod bars_of_heights;
mod parcels;
#[cfg(test)]
mod tests;

pub(super) fn encoded(kind: CodeKind, text: &str) -> Made {
    let text = text.trim().to_ascii_uppercase();
    match kind {
        CodeKind::Leitcode => parcels::german(kind, &text, 14),
        CodeKind::Identcode => parcels::german(kind, &text, 12),
        CodeKind::ParcelNumber => parcels::international(&text),
        _ => bars_of_heights::code(kind, &text),
    }
}
