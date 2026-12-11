//! The numbers of books, newspapers and music, which shops sell as an EAN-13.

use super::super::bars::check_digit::with_check_digit;
use super::ean::number_beside;
use super::{CodeError, CodeKind, Made};

pub(super) fn isbn(text: &str) -> Made {
    let (number, beside) = parts(text);
    let mut all = match number.as_bytes() {
        // The older form, whose last character checks the others its own way.
        [nine @ .., check] if nine.len() == 9 => {
            checked(nine, *check, 10, CodeKind::Isbn)?;
            format!("978{}", &number[..9])
        }
        _ => number,
    };
    all = all.to_uppercase();
    if !(all.starts_with("978") || all.starts_with("979")) {
        return Err(CodeError::Form(CodeKind::Isbn));
    }
    ean13(CodeKind::Isbn, &all, beside)
}

pub(super) fn issn(text: &str) -> Made {
    let (number, beside) = parts(text);
    let all = match number.as_bytes() {
        [seven @ .., check] if seven.len() == 7 => {
            checked(seven, *check, 8, CodeKind::Issn)?;
            // The two digits after it tell prices apart, and are 00 as a rule.
            format!("977{}00", &number[..7])
        }
        _ if number.starts_with("977") => number,
        _ => return Err(CodeError::Form(CodeKind::Issn)),
    };
    ean13(CodeKind::Issn, &all, beside)
}

pub(super) fn ismn(text: &str) -> Made {
    let (number, beside) = parts(text);
    let all = match number.strip_prefix(['M', 'm']) {
        Some(rest) => format!("9790{rest}"),
        None => number,
    };
    if !all.starts_with("9790") {
        return Err(CodeError::Form(CodeKind::Ismn));
    }
    ean13(CodeKind::Ismn, &all, beside)
}

/// The number without its hyphens and spaces, and the digits after a `+`.
fn parts(text: &str) -> (String, Option<&str>) {
    let (number, beside) = text.split_once('+').map_or((text, None), |(number, beside)| (number, Some(beside)));
    (number.chars().filter(|c| !matches!(c, ' ' | '-')).collect(), beside)
}

/// Sees to the last character of an older number: counted from `weight` down, the sum of them
/// all is a multiple of 11, an X being 10.
fn checked(digits: &[u8], check: u8, weight: u32, kind: CodeKind) -> Result<(), CodeError> {
    if !digits.iter().all(u8::is_ascii_digit) {
        return Err(CodeError::Form(kind));
    }
    let sum: u32 = digits.iter().zip((0..=weight).rev()).map(|(d, w)| u32::from(d - b'0') * w).sum();
    let right = match (11 - sum % 11) % 11 {
        10 => 'X',
        digit => char::from(b'0' + digit as u8),
    };
    let found = char::from(check).to_ascii_uppercase();
    if found == right {
        Ok(())
    } else {
        Err(CodeError::CheckDigit { right, found })
    }
}

fn ean13(kind: CodeKind, number: &str, beside: Option<&str>) -> Made {
    if !number.bytes().all(|b| b.is_ascii_digit()) {
        return Err(CodeError::Form(kind));
    }
    let all = with_check_digit(kind, number.bytes().map(|b| b - b'0').collect(), 13)?;
    number_beside(kind, &all, beside)
}
