//! The contents that are a line: a web address, a telephone number, a message, a place.

use super::ContentError;
use crate::base::formula::{has_marks, outside_marks};
use std::fmt::Write;

/// The longest and shortest telephone numbers.
const PHONE_DIGITS: std::ops::RangeInclusive<usize> = 2..=15;

/// A web address: `https://` is put in front when nothing is.
pub fn web(address: &str) -> Result<String, ContentError> {
    let address = address.trim();
    // Filled in for each copy, with what belongs in front.
    if address.starts_with(['{', '#']) && has_marks(address) {
        return Ok(address.into());
    }
    let after = address.split_once("://").map_or(address, |(_, after)| after);
    if after.is_empty() || after.starts_with(['/', '.']) || address.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(ContentError::Address);
    }
    Ok(if after.len() == address.len() { format!("https://{address}") } else { address.to_string() })
}

/// A telephone number, to call (RFC 3966).
pub fn phone(number: &str) -> Result<String, ContentError> {
    Ok(format!("tel:{}", phone_number(number)?))
}

/// A message to send to a telephone number.
pub fn text_message(number: &str, message: &str) -> Result<String, ContentError> {
    Ok(format!("SMSTO:{}:{}", phone_number(number)?, message.trim()))
}

/// An e-mail to write (RFC 6068).
pub fn email(address: &str, subject: &str, message: &str) -> Result<String, ContentError> {
    let mut out = format!("mailto:{}", email_address(address)?);
    let mut sign = '?';
    for (name, text) in [("subject", subject.trim()), ("body", message.trim())] {
        if !text.is_empty() {
            out.push_str(&format!("{sign}{name}={}", outside_marks(text, percent)));
            sign = '&';
        }
    }
    Ok(out)
}

/// A place on the map, in degrees north and east (RFC 5870).
pub fn place(latitude: f64, longitude: f64) -> Result<String, ContentError> {
    if !(-90.0..=90.0).contains(&latitude) || !(-180.0..=180.0).contains(&longitude) {
        return Err(ContentError::Place);
    }
    // To a tenth of a metre, without zeros at the end.
    let round = |degrees: f64| (degrees * 1e6).round() / 1e6 + 0.0;
    Ok(format!("geo:{},{}", round(latitude), round(longitude)))
}

/// A telephone number without what is only there to make it easy to read.
pub(super) fn phone_number(number: &str) -> Result<String, ContentError> {
    // The (0) of +33 (0)4: only dialled without the +33.
    let number = number.trim();
    if has_marks(number) {
        return Ok(number.into());
    }
    let number = if number.starts_with('+') { number.replace("(0)", "") } else { number.to_string() };
    let number: String = number.chars().filter(|c| !matches!(c, ' ' | '.' | '-' | '/' | '(' | ')' | '\u{a0}' | '\u{202f}')).collect();
    let digits = number.strip_prefix('+').unwrap_or(&number);
    if digits.bytes().all(|b| b.is_ascii_digit()) && PHONE_DIGITS.contains(&digits.len()) {
        Ok(number)
    } else {
        Err(ContentError::Phone)
    }
}

/// An e-mail address that looks like one.
pub(super) fn email_address(address: &str) -> Result<&str, ContentError> {
    let address = address.trim();
    if has_marks(address) {
        return Ok(address);
    }
    let clean = !address.chars().any(|c| c.is_whitespace() || c.is_control() || "?&:;,<>\"\\".contains(c));
    match address.split_once('@') {
        Some((name, host)) if clean && !name.is_empty() && !host.contains('@') && host.len() > 2 && host[1..].contains('.') => Ok(address),
        _ => Err(ContentError::Email),
    }
}

/// A text with everything but letters, digits and a few signs written as `%` and their number.
fn percent(text: &str) -> String {
    text.bytes().fold(String::new(), |mut out, b| {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(char::from(b));
        } else {
            // Writing in a text never fails.
            let _ = write!(out, "%{b:02X}");
        }
        out
    })
}
