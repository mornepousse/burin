//! `ContentsForm`: what has been filled in for the contents of a code.

use super::ContentKind;
use crate::codes::contents::{email, phone, place, text_message, web, Contact, ContentError, Day, Event, Payment, Time, Wifi};

#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::ui::drawing::codes) struct ContentsForm {
    kind: ContentKind,
    /// The code's text as this form last wrote it, or as it was when the form was opened.
    written: String,
    /// What was filled in when the text was last written.
    written_from: Option<Filled>,
    pub(super) filled: Filled,
}

/// The boxes of the form.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Filled {
    pub(super) web: String,
    pub(super) wifi: Wifi,
    pub(super) contact: Contact,
    /// A contact's shorter writing.
    pub(super) short: bool,
    pub(super) phone: String,
    pub(super) email: String,
    pub(super) subject: String,
    pub(super) message: String,
    pub(super) latitude: f64,
    pub(super) longitude: f64,
    pub(super) event: EventBoxes,
    pub(super) payment: Payment,
}

/// The boxes of an event, its days and times as they are typed.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct EventBoxes {
    pub(super) name: String,
    pub(super) place: String,
    pub(super) note: String,
    pub(super) start: [String; 2],
    pub(super) end: [String; 2],
}

impl ContentsForm {
    pub(super) fn kind(&self) -> ContentKind {
        self.kind
    }

    /// Goes back to a text as it is once the code says something else than what this wrote.
    pub(super) fn follow(&mut self, text: &str) {
        if self.kind != ContentKind::Text && self.written != text {
            self.kind = ContentKind::Text;
        }
    }

    /// Fills in another kind of content, for a code that says `text` until then.
    pub(super) fn choose(&mut self, kind: ContentKind, text: &str) {
        (self.kind, self.written, self.written_from) = (kind, text.into(), None);
    }

    pub(in crate::ui::drawing::codes) fn fill_in_contact(&mut self, text: &str, [first_name, last_name, phone]: [String; 3]) {
        self.choose(ContentKind::Contact, text);
        self.filled.contact = Contact { first_name, last_name, phone, ..Default::default() };
    }

    /// Whether nothing has been filled in.
    pub(super) fn is_blank(&self) -> bool {
        self.filled == Filled::default()
    }

    /// Notes the text written. Whether it is another than before.
    pub(super) fn changed(&mut self, text: &str) -> bool {
        if self.written_from.as_ref() == Some(&self.filled) && self.written == text {
            return false;
        }
        self.written_from = Some(self.filled.clone());
        self.written = text.into();
        true
    }

    /// What the code is to say, or what is missing.
    pub(super) fn text(&self) -> Result<String, String> {
        let f = &self.filled;
        let made = match self.kind {
            ContentKind::Text => Ok(self.written.clone()),
            ContentKind::Web => web(&f.web),
            ContentKind::Wifi => f.wifi.text(),
            ContentKind::Contact if f.short => f.contact.mecard(),
            ContentKind::Contact => f.contact.vcard(),
            ContentKind::Phone => phone(&f.phone),
            ContentKind::Message => text_message(&f.phone, &f.message),
            ContentKind::Email => email(&f.email, &f.subject, &f.message),
            ContentKind::Place => place(f.latitude, f.longitude),
            ContentKind::Event => f.event.text(),
            ContentKind::Payment => f.payment.text(),
        };
        made.map_err(|why: ContentError| why.text().into())
    }
}

impl EventBoxes {
    fn text(&self) -> Result<String, ContentError> {
        let when = |boxes: &[String; 2]| Ok((day(&boxes[0])?, time(&boxes[1])?));
        let start = when(&self.start)?;
        // An event of one day needs no second one.
        let last = if self.end[0].trim().is_empty() { &self.start[0] } else { &self.end[0] };
        let end = (day(last)?, time(&self.end[1])?);
        Event { name: self.name.clone(), place: self.place.clone(), note: self.note.clone(), start, end }.text()
    }
}

/// A day typed as 24/12/2026 or 2026-12-24.
fn day(text: &str) -> Result<Day, ContentError> {
    let parts: Vec<&str> = text.trim().split(['/', '-', '.', ' ']).collect();
    let [a, b, c] = parts.as_slice() else { return Err(ContentError::Date) };
    let (year, month, day) = if a.len() == 4 { (a, b, c) } else { (c, b, a) };
    match (year.parse(), month.parse(), day.parse()) {
        (Ok(year), Ok(month), Ok(day)) if year >= 1000 => Ok(Day { year, month, day }),
        _ => Err(ContentError::Date),
    }
}

/// A time typed as 18:30, 18h30 or 18h; none when there is nothing.
fn time(text: &str) -> Result<Option<Time>, ContentError> {
    let text = text.trim().to_lowercase();
    if text.is_empty() {
        return Ok(None);
    }
    let (hour, minute) = text.split_once([':', 'h']).unwrap_or((&text, ""));
    let minute = if minute.is_empty() { Ok(0) } else { minute.trim().parse() };
    match (hour.trim().parse(), minute) {
        (Ok(hour), Ok(minute)) => Ok(Some(Time { hour, minute })),
        _ => Err(ContentError::Date),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_and_times_are_read_as_people_write_them() {
        let wanted = Day { year: 2026, month: 12, day: 24 };
        assert_eq!((day("24/12/2026"), day("2026-12-24"), day(" 24.12.2026 ")), (Ok(wanted), Ok(wanted), Ok(wanted)));
        assert!(day("24/12").is_err() && day("24/12/26").is_err() && day("").is_err());
        let half = Some(Time { hour: 18, minute: 30 });
        assert_eq!((time("18:30"), time("18h30"), time("18 H 30")), (Ok(half), Ok(half), Ok(half)));
        assert_eq!((time("18h"), time(" ")), (Ok(Some(Time { hour: 18, minute: 0 })), Ok(None)));
        assert!(time("soon").is_err());
    }

    #[test]
    fn a_text_changed_elsewhere_is_left_alone() {
        let mut form = ContentsForm::default();
        form.choose(ContentKind::Web, "A-0007");
        form.filled.web = "example.org".into();
        let text = form.text().unwrap();
        assert!(form.changed(&text) && !form.changed(&text));
        form.follow(&text);
        assert_eq!(form.kind(), ContentKind::Web);
        form.follow("another code");
        assert_eq!(form.kind(), ContentKind::Text);
    }
}
