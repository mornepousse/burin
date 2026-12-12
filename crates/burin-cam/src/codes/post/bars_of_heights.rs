//! The codes whose bars are all as wide, and tell things by how high and how low they reach.

use super::super::drawing::{Drawing, RowHeight};
use super::super::encoder::{cells, Made};
use super::{CodeError, CodeKind};
use anyd::codes::postal::PostalEncoder;

/// How much of the height the parts of a bar take: what only some go up to, what all have, what
/// only some go down to.
const FOUR_STATES: [f64; 3] = [0.375, 0.25, 0.375];
/// The same for the tall bars and the short ones.
const TWO_HEIGHTS: [f64; 2] = [0.5, 0.5];

pub(super) fn code(kind: CodeKind, text: &str) -> Made {
    let encoder = PostalEncoder::new();
    let packed: String = text.chars().filter(|c| *c != ' ').collect();
    let (first, then) = text.split_once('-').unwrap_or((text, ""));
    let built = match kind {
        CodeKind::Postnet => encoder.build_postnet(&digits_of(kind, text, &[5, 9, 11])?),
        CodeKind::Planet => encoder.build_planet(&digits_of(kind, text, &[11, 13])?),
        CodeKind::IntelligentMail => encoder.build_imb(&digits_of(kind, first, &[20])?, &digits_of(kind, then, &[0, 5, 9, 11])?),
        CodeKind::AustraliaPost => encoder.build_auspost(&digits_of(kind, first, &[8])?, then),
        CodeKind::RoyalMail => encoder.build_rm4scc(&packed),
        CodeKind::Kix => encoder.build_kix(&packed),
        CodeKind::Mailmark => encoder.build_mailmark(text),
        _ => encoder.build_japanpost(&packed),
    };
    let cells = cells(kind, &encoder, built)?;
    let shares: &[f64] = if matches!(kind, CodeKind::Postnet | CodeKind::Planet) { &TWO_HEIGHTS } else { &FOUR_STATES };
    let cells = cells.first_rows(shares.len());
    Ok((Drawing::Rows(cells, shares.iter().map(|s| RowHeight::Share(*s)).collect()), text.to_string()))
}

/// The digits of a text, without spaces and hyphens, when there are as many as one of these.
fn digits_of(kind: CodeKind, text: &str, counts: &[usize]) -> Result<String, CodeError> {
    let digits: String = text.chars().filter(|c| !matches!(c, ' ' | '-')).collect();
    if digits.bytes().all(|b| b.is_ascii_digit()) && counts.contains(&digits.len()) {
        Ok(digits)
    } else {
        Err(CodeError::Form(kind))
    }
}
