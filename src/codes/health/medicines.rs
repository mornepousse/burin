//! The numbers of medicines in Italy and Germany, as a Code 39.

use super::super::bars::{code39, digits, written};
use super::super::drawing::Drawing;
use super::super::encoder::Made;
use super::{CodeError, CodeKind};

/// The digits of a Code 32, which counts by 32.
const BY_32: &[u8; 32] = b"0123456789BCDFGHJKLMNPQRSTUVWXYZ";
/// How many digits each has, the last one checking the others.
const CODE_32: usize = 9;
const PZN: usize = 8;

/// Italy's: 8 digits and the one that checks them, counted by 32 so as to be shorter.
pub(super) fn code32(text: &str) -> Made {
    let text = text.trim().trim_start_matches(['A', 'a']);
    let twice = |d: u8| d * 2 / 10 + d * 2 % 10;
    let check = |all: &[u8]| all.iter().enumerate().map(|(k, d)| u32::from(if k % 2 == 0 { *d } else { twice(*d) })).sum::<u32>() % 10;
    let all = with_check(CodeKind::Code32, digits(CodeKind::Code32, text)?, CODE_32, |d| Some(check(d) as u8))?;
    let mut number: usize = all.iter().fold(0, |n, d| n * 10 + usize::from(*d));
    let mut coded = [0; 6];
    for place in coded.iter_mut().rev() {
        *place = BY_32[number % BY_32.len()];
        number /= BY_32.len();
    }
    let coded: String = coded.into_iter().map(char::from).collect();
    let (widths, _) = code39::widths(&coded, false)?;
    Ok((Drawing::from_widths(&widths), format!("A{}", written(&all))))
}

/// Germany's: 7 digits and the one that checks them, after a hyphen.
pub(super) fn pzn(text: &str) -> Made {
    let text = text.trim();
    let check = |all: &[u8]| {
        let sum: usize = all.iter().enumerate().map(|(k, d)| (k + 1) * usize::from(*d)).sum();
        u8::try_from(sum % 11).ok().filter(|d| *d < 10)
    };
    let all = written(&with_check(CodeKind::Pzn, digits(CodeKind::Pzn, text)?, PZN, check)?);
    let (widths, _) = code39::widths(&format!("-{all}"), false)?;
    Ok((Drawing::from_widths(&widths), format!("PZN - {all}")))
}

/// The digits with the one that checks them: added when it is left out, checked when it is there.
/// Some numbers have none, and aren't given to anything.
fn with_check(kind: CodeKind, mut all: Vec<u8>, count: usize, check: impl Fn(&[u8]) -> Option<u8>) -> Result<Vec<u8>, CodeError> {
    let given = (all.len() == count).then(|| all.pop()).flatten();
    if all.len() + 1 != count {
        return Err(CodeError::DigitCount { kind, with_check: count, found: all.len() });
    }
    let right = check(&all).ok_or(CodeError::Form(kind))?;
    if let Some(found) = given.filter(|found| *found != right) {
        let shown = |d: u8| char::from(b'0' + d);
        return Err(CodeError::CheckDigit { right: shown(right), found: shown(found) });
    }
    all.push(right);
    Ok(all)
}
