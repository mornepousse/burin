//! An event to put in a calendar.

use super::{line, ContentError};

/// How many days each month has, in a year that isn't a leap year.
const DAYS: [u8; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Day {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Time {
    pub hour: u8,
    pub minute: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub name: String,
    pub place: String,
    pub note: String,
    /// From when to when, at the time of where it takes place; without times, whole days, the
    /// last one included.
    pub start: (Day, Option<Time>),
    pub end: (Day, Option<Time>),
}

impl Event {
    /// As a calendar (RFC 5545).
    pub fn text(&self) -> Result<String, ContentError> {
        if self.name.trim().is_empty() {
            return Err(ContentError::Name);
        }
        let mut out = vec!["BEGIN:VCALENDAR".to_string(), "VERSION:2.0".into(), "BEGIN:VEVENT".into()];
        out.push(format!("SUMMARY:{}", line(&self.name)));
        out.extend(self.when()?);
        for (name, text) in [("LOCATION", &self.place), ("DESCRIPTION", &self.note)] {
            if !text.trim().is_empty() {
                out.push(format!("{name}:{}", line(text)));
            }
        }
        out.extend(["END:VEVENT".into(), "END:VCALENDAR".into()]);
        Ok(out.join("\r\n") + "\r\n")
    }

    fn when(&self) -> Result<[String; 2], ContentError> {
        let ((first, start), (last, end)) = (self.start, self.end);
        if !first.exists() || !last.exists() {
            return Err(ContentError::Date);
        }
        match (start, end) {
            (Some(start), Some(end)) if start.exists() && end.exists() => {
                if (last, end) <= (first, start) {
                    return Err(ContentError::Order);
                }
                Ok([format!("DTSTART:{}T{}", first.digits(), start.digits()), format!("DTEND:{}T{}", last.digits(), end.digits())])
            }
            (None, None) => {
                if last < first {
                    return Err(ContentError::Order);
                }
                // The standard gives the day after the last.
                let after = last.next();
                Ok([format!("DTSTART;VALUE=DATE:{}", first.digits()), format!("DTEND;VALUE=DATE:{}", after.digits())])
            }
            _ => Err(ContentError::Date),
        }
    }
}

impl Day {
    fn exists(self) -> bool {
        (1..9999).contains(&self.year) && (1..=12).contains(&self.month) && (1..=self.days_in_month()).contains(&self.day)
    }

    fn days_in_month(self) -> u8 {
        let leap = self.year.is_multiple_of(4) && (!self.year.is_multiple_of(100) || self.year.is_multiple_of(400));
        DAYS[usize::from(self.month) - 1] + u8::from(leap && self.month == 2)
    }

    /// The day after.
    fn next(self) -> Day {
        let Day { year, month, day } = self;
        if day < self.days_in_month() {
            Day { day: day + 1, ..self }
        } else if month < 12 {
            Day { month: month + 1, day: 1, year }
        } else {
            Day { year: year + 1, month: 1, day: 1 }
        }
    }

    fn digits(self) -> String {
        format!("{:04}{:02}{:02}", self.year, self.month, self.day)
    }
}

impl Time {
    fn exists(self) -> bool {
        self.hour < 24 && self.minute < 60
    }

    fn digits(self) -> String {
        format!("{:02}{:02}00", self.hour, self.minute)
    }
}
