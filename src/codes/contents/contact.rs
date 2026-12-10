//! A person or a firm to keep among one's contacts.

use super::simple::{email_address, phone_number, web};
use super::{escaped, line, ContentError};

/// Whatever is left empty is left out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Contact {
    pub first_name: String,
    pub last_name: String,
    pub company: String,
    pub job: String,
    pub phone: String,
    pub email: String,
    pub web: String,
    pub street: String,
    pub postcode: String,
    pub city: String,
    pub country: String,
    pub note: String,
}

impl Contact {
    /// As a vCard (version 3, RFC 2426), which holds everything.
    pub fn vcard(&self) -> Result<String, ContentError> {
        let mut out = vec!["BEGIN:VCARD".to_string(), "VERSION:3.0".into()];
        out.push(format!("N:{};{};;;", line(&self.last_name), line(&self.first_name)));
        out.push(format!("FN:{}", line(&self.shown_name()?)));
        for (name, text) in [("ORG", &self.company), ("TITLE", &self.job)] {
            if !text.trim().is_empty() {
                out.push(format!("{name}:{}", line(text)));
            }
        }
        out.extend(self.reached()?.into_iter().map(|(name, text)| format!("{name}:{text}")));
        let place = [&self.street, &self.city, &self.postcode, &self.country].map(|t| line(t));
        if place.iter().any(|t| !t.is_empty()) {
            let [street, city, postcode, country] = place;
            out.push(format!("ADR:;;{street};{city};;{postcode};{country}"));
        }
        if !self.note.trim().is_empty() {
            out.push(format!("NOTE:{}", line(&self.note)));
        }
        out.push("END:VCARD".into());
        Ok(out.join("\r\n") + "\r\n")
    }

    /// As a MeCard, which is shorter: for a small code. It leaves the firm and the job out.
    pub fn mecard(&self) -> Result<String, ContentError> {
        let part = |text: &str| escaped(&text.trim().replace(['\r', '\n'], " "), "\\;:\",");
        let name = match (self.last_name.trim(), self.first_name.trim()) {
            ("", "") => part(&self.shown_name()?),
            ("", name) | (name, "") => part(name),
            (last, first) => format!("{},{}", part(last), part(first)),
        };
        let mut out = format!("MECARD:N:{name};");
        for (name, text) in self.reached()? {
            out.push_str(&format!("{name}:{};", part(&text)));
        }
        let place = [&self.street, &self.city, &self.postcode, &self.country].map(|t| part(t));
        if place.iter().any(|t| !t.is_empty()) {
            let [street, city, postcode, country] = place;
            out.push_str(&format!("ADR:,,{street},{city},,{postcode},{country};"));
        }
        if !self.note.trim().is_empty() {
            out.push_str(&format!("MEMO:{};", part(&self.note)));
        }
        out.push(';');
        Ok(out)
    }

    /// The name people see: the person's, or the firm's.
    fn shown_name(&self) -> Result<String, ContentError> {
        let person = format!("{} {}", self.first_name.trim(), self.last_name.trim());
        let name = if person.trim().is_empty() { self.company.trim() } else { person.trim() };
        if name.is_empty() {
            Err(ContentError::Name)
        } else {
            Ok(name.to_string())
        }
    }

    /// How to reach them.
    fn reached(&self) -> Result<Vec<(&'static str, String)>, ContentError> {
        let given = |text: &str| !text.trim().is_empty();
        let mut out = Vec::new();
        if given(&self.phone) {
            out.push(("TEL", phone_number(&self.phone)?));
        }
        if given(&self.email) {
            out.push(("EMAIL", email_address(&self.email)?.to_string()));
        }
        if given(&self.web) {
            out.push(("URL", web(&self.web)?));
        }
        Ok(out)
    }
}
