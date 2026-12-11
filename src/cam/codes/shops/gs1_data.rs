//! Data for goods: pieces, each after the number that says what it is.

use super::super::bars::check_digit::check_digit;
use super::gs1_numbers::{kind_of_data, More};
use super::CodeError;

/// What ends a piece of data that can be of several lengths.
pub(super) const SEPARATOR: u8 = 0x1D;
/// The letters and signs a piece of data can hold, besides digits.
const SIGNS: &str = "!\"%&'()*+,-./:;<=>?_ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
/// The first two digits of the numbers whose data has one length, which nothing need end.
const OF_ONE_LENGTH: [&str; 22] =
    ["00", "01", "02", "03", "04", "11", "12", "13", "14", "15", "16", "17", "18", "19", "20", "31", "32", "33", "34", "35", "36", "41"];

/// The pieces, each with its number.
pub(super) struct Gs1Data(Vec<(String, String)>);

impl Gs1Data {
    /// Reads `(01)09501101530003(10)ABC`, and sees to each piece.
    pub(super) fn read(text: &str) -> Result<Gs1Data, CodeError> {
        let mut rest = text.trim();
        let mut pieces = Vec::new();
        while !rest.is_empty() {
            let (number, after) = number_in_front(rest).ok_or(CodeError::Gs1Form)?;
            // As far as the next number in brackets: a piece may have brackets of its own.
            let end = after.char_indices().map(|(k, _)| k).find(|k| number_in_front(&after[*k..]).is_some()).unwrap_or(after.len());
            let value = after[..end].trim();
            check(number, value)?;
            pieces.push((number.to_string(), value.to_string()));
            rest = &after[end..];
        }
        if pieces.is_empty() {
            return Err(CodeError::Gs1Form);
        }
        Ok(Gs1Data(pieces))
    }

    /// The pieces one after the other, as they are written in a code.
    pub(super) fn joined(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for (k, (number, value)) in self.0.iter().enumerate() {
            out.extend([number.as_bytes(), value.as_bytes()].concat());
            let ends = OF_ONE_LENGTH.contains(&&number[..2]) || k + 1 == self.0.len();
            if !ends {
                out.push(SEPARATOR);
            }
        }
        out
    }

    /// What is written under the code for people.
    pub(super) fn readable(&self) -> String {
        self.0.iter().map(|(number, value)| format!("({number}){value}")).collect()
    }
}

/// The number in brackets a text starts with, and what follows.
fn number_in_front(text: &str) -> Option<(&str, &str)> {
    let (number, after) = text.strip_prefix('(')?.split_once(')')?;
    let digits = (2..=4).contains(&number.len()) && number.bytes().all(|b| b.is_ascii_digit());
    digits.then_some((number, after))
}

/// Sees that a piece of data is what its number says.
fn check(number: &str, value: &str) -> Result<(), CodeError> {
    let kind = kind_of_data(number).ok_or_else(|| CodeError::Gs1Unknown(number.into()))?;
    let wrong = || CodeError::Gs1Value(number.into());
    let (digits, more) = value.split_at_checked(kind.digits).ok_or_else(wrong)?;
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(wrong());
    }
    let digit = |c: char| c.is_ascii_digit();
    let fits = match kind.more {
        More::None => more.is_empty(),
        More::Digits(least, most) => (least..=most).contains(&more.len()) && more.chars().all(digit),
        More::DigitsOf(numbers) => numbers.contains(&more.len()) && more.chars().all(digit),
        More::Letters(least, most) => (least..=most).contains(&more.len()) && more.chars().all(|c| digit(c) || SIGNS.contains(c)),
    };
    if !fits || kind.is_date && !is_date(digits) {
        return Err(wrong());
    }
    if kind.checked {
        let all: Vec<u8> = digits.bytes().map(|b| b - b'0').collect();
        let (found, right) = (all[kind.digits - 1], check_digit(&all[..kind.digits - 1]));
        if found != right {
            let shown = |d: u8| char::from(b'0' + d);
            return Err(CodeError::CheckDigit { right: shown(right), found: shown(found) });
        }
    }
    Ok(())
}

/// Whether six digits are a year, a month and a day, 00 being no day in particular.
fn is_date(digits: &str) -> bool {
    let part = |at: usize| digits.get(at..at + 2).and_then(|d| d.parse::<u32>().ok());
    matches!((part(2), part(4)), (Some(1..=12), Some(0..=31)))
}
