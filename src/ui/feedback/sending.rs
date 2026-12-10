//! Sending a report: through the relay, as a mail, or as a draft on the project's page.

use super::*;
use crate::i18n::tr;

/// What a report sent by the relay holds, as JSON: what kind, its title and text, which version.
pub(super) fn relay_message(kind: &str, title: &str, text: &str) -> String {
    let language = if crate::i18n::language() == crate::i18n::Lang::French { "fr" } else { "en" };
    serde_json::json!({ "kind": kind, "title": title, "text": text, "version": env!("CARGO_PKG_VERSION"), "language": language })
        .to_string()
}

/// How a relay's answer reads: sent, or why not, in words for the person.
pub(in crate::ui) fn relay_answer(code: u16, reached: bool) -> Result<(), String> {
    match (reached, code) {
        (true, 200..=299) => Ok(()),
        (true, 429) => {
            Err(tr("Several reports were already sent from here in the last hour. Try again later, or send it another way below.")
                .to_string())
        }
        (true, 413) => Err(tr("The text is too long to send. Shorten it, or copy it and send it another way.").to_string()),
        (true, _) => Err(tf!("The report service answered with an error ({}). Try again later, or send it another way below.", code)),
        (false, _) => {
            Err(tr("Burin couldn't reach the report service: are you connected to the internet? Try again, or send it another way below.")
                .to_string())
        }
    }
}

/// Posts a report to the relay and says how it went (curl, as for the update check).
pub(super) fn post_report(url: &str, message: &str) -> Result<(), String> {
    let options = ["-sS", "--max-time", "20", "-w", "\n%{http_code}", "-H", "Content-Type: application/json", "--data-binary", "@-", url];
    let Some((_, answer)) = crate::platform::curl(&options, message.as_bytes()) else { return relay_answer(0, false) };
    // The answer's body, then the status code on the last line.
    let code: u16 = answer.lines().last().and_then(|l| l.trim().parse().ok()).unwrap_or(0);
    relay_answer(code, code != 0)
}

/// Web address text, with everything that could end a value made safe.
fn url_encoded(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// The address of a draft, and whether the text was too long to go in it.
pub(super) fn draft_address(page: &str, title: &str, body: &str) -> (String, bool) {
    let base = format!("{page}?title={}", url_encoded(title));
    let whole = format!("{base}&body={}", url_encoded(body));
    if whole.len() <= LONGEST_ADDRESS {
        (whole, false)
    } else {
        (format!("{base}&body={}", url_encoded(tr("Paste the text from Burin here: it has been copied."))), true)
    }
}

/// A link that opens a message to `to` in the mail program, and whether the text was too long to
/// go in it (then the message asks for it to be pasted).
pub(in crate::ui) fn mail_link(to: &str, subject: &str, body: &str) -> (String, bool) {
    let base = format!("mailto:{}?subject={}", url_encoded(to).replace("%40", "@"), url_encoded(subject));
    let whole = format!("{base}&body={}", url_encoded(body));
    if whole.len() <= LONGEST_MAIL_LINK {
        (whole, false)
    } else {
        (format!("{base}&body={}", url_encoded(tr("Paste the text from Burin here: it has been copied."))), true)
    }
}
