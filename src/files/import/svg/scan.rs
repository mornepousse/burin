//! Numbers, commands and arc flags read out of an attribute's text.

/// Reads numbers, commands and arc flags out of an attribute.
pub(super) struct Scan<'a> {
    text: &'a [u8],
    pub(super) at: usize,
}

impl<'a> Scan<'a> {
    pub(super) fn new(text: &'a str) -> Self {
        Scan { text: text.as_bytes(), at: 0 }
    }

    fn skip_gaps(&mut self) {
        while self.at < self.text.len() && (self.text[self.at].is_ascii_whitespace() || self.text[self.at] == b',') {
            self.at += 1;
        }
    }

    pub(super) fn command(&mut self) -> Option<u8> {
        self.skip_gaps();
        let c = *self.text.get(self.at)?;
        if c.is_ascii_alphabetic() {
            self.at += 1;
            Some(c)
        } else {
            None
        }
    }

    pub(super) fn more_numbers(&mut self) -> bool {
        self.skip_gaps();
        self.text.get(self.at).is_some_and(|c| c.is_ascii_digit() || matches!(c, b'-' | b'+' | b'.'))
    }

    pub(super) fn number(&mut self) -> Option<f64> {
        self.skip_gaps();
        let start = self.at;
        if matches!(self.text.get(self.at), Some(b'-' | b'+')) {
            self.at += 1;
        }
        let mut seen_dot = false;
        while let Some(c) = self.text.get(self.at) {
            if c.is_ascii_digit() {
                self.at += 1;
            } else if *c == b'.' && !seen_dot {
                seen_dot = true;
                self.at += 1;
            } else {
                break;
            }
        }
        if matches!(self.text.get(self.at), Some(b'e' | b'E')) {
            let mut look = self.at + 1;
            if matches!(self.text.get(look), Some(b'-' | b'+')) {
                look += 1;
            }
            if self.text.get(look).is_some_and(u8::is_ascii_digit) {
                self.at = look;
                while self.text.get(self.at).is_some_and(u8::is_ascii_digit) {
                    self.at += 1;
                }
            }
        }
        std::str::from_utf8(&self.text[start..self.at]).ok()?.parse().ok()
    }

    /// An arc flag is one digit and may touch the next number.
    pub(super) fn flag(&mut self) -> Option<bool> {
        self.skip_gaps();
        let c = *self.text.get(self.at)?;
        self.at += 1;
        match c {
            b'0' => Some(false),
            b'1' => Some(true),
            _ => None,
        }
    }
}

pub(super) fn numbers(text: &str) -> Vec<f64> {
    let mut scan = Scan::new(text);
    let mut out = Vec::new();
    while scan.more_numbers() {
        match scan.number() {
            Some(v) => out.push(v),
            None => break,
        }
    }
    out
}
