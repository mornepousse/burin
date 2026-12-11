//! Ready-made contents for a QR code or another square code: the text a phone understands as a
//! web address, a Wi-Fi network, a person to keep.

use crate::base::formula::outside_marks;
pub use contact::Contact;
pub use content_error::ContentError;
pub use event::{Day, Event, Time};
pub use payment::Payment;
pub use simple::{email, phone, place, text_message, web};
pub use wifi::{Wifi, WifiSecurity};

mod contact;
mod content_error;
mod event;
mod payment;
mod simple;
#[cfg(test)]
mod tests;
mod wifi;

/// The text with a backslash before each of these signs, which would otherwise end or split it.
fn escaped(text: &str, signs: &str) -> String {
    outside_marks(text, |text| {
        let mut out = String::new();
        for c in text.chars() {
            if signs.contains(c) {
                out.push('\\');
            }
            out.push(c);
        }
        out
    })
}

/// The text of a line of a contact card or a calendar, with its own line ends written `\n`.
fn line(text: &str) -> String {
    escaped(&text.trim().replace("\r\n", "\n"), "\\;,").replace('\n', "\\n").replace('\r', "")
}
