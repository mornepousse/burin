//! A DXF file as its pairs of a code and a value, from its text or its binary form.

/// How a binary DXF begins.
const BINARY_START: &[u8] = b"AutoCAD Binary DXF\r\n\x1a\0";

/// The file as text: as it is, or written out from its binary form.
pub(super) fn as_text(bytes: &[u8]) -> String {
    match bytes.strip_prefix(BINARY_START) {
        Some(rest) => written_out(rest),
        None => crate::import::text::decoded(bytes),
    }
}

/// The pairs of the text. A line that should be a code and isn't is passed over.
pub(super) fn of(text: &str) -> Vec<(i32, &str)> {
    let mut lines = text.lines().map(str::trim);
    let mut pairs = Vec::new();
    while let Some(line) = lines.next() {
        if let Ok(code) = line.parse::<i32>() {
            let Some(value) = lines.next() else { break };
            pairs.push((code, value));
        }
    }
    pairs
}

/// What kind of value follows a code in the binary form.
#[derive(Clone, Copy)]
enum Kind {
    Text,
    Real,
    Short,
    Long,
    LongLong,
    Byte,
    /// A length in one byte, then that many bytes, of no use here.
    Lump,
}

/// A binary DXF's bytes being read.
struct Binary<'a> {
    bytes: &'a [u8],
    at: usize,
    /// Codes are two bytes; in the oldest files one, or 255 and then two.
    wide_codes: bool,
}

impl Binary<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let found = self.bytes.get(self.at..self.at.checked_add(N)?)?.try_into().ok()?;
        self.at += N;
        Some(found)
    }

    fn code(&mut self) -> Option<i32> {
        if !self.wide_codes {
            let [one] = self.take::<1>()?;
            if one != 255 {
                return Some(one as i32);
            }
        }
        self.take().map(|b| i16::from_le_bytes(b) as i32)
    }

    fn value(&mut self, kind: Kind) -> Option<String> {
        Some(match kind {
            Kind::Text => {
                let rest = self.bytes.get(self.at..)?;
                let len = rest.iter().position(|b| *b == 0)?;
                self.at += len + 1;
                crate::import::text::decoded(&rest[..len]).replace(['\n', '\r'], " ")
            }
            Kind::Real => f64::from_le_bytes(self.take()?).to_string(),
            Kind::Short => i16::from_le_bytes(self.take()?).to_string(),
            Kind::Long => i32::from_le_bytes(self.take()?).to_string(),
            Kind::LongLong => i64::from_le_bytes(self.take()?).to_string(),
            Kind::Byte => self.take::<1>()?[0].to_string(),
            Kind::Lump => {
                let [len] = self.take::<1>()?;
                self.at += len as usize;
                String::new()
            }
        })
    }
}

/// A binary DXF's pairs, written as the text form has them.
fn written_out(bytes: &[u8]) -> String {
    // The first pair is always 0 and SECTION: its code takes one byte or two.
    let mut from = Binary { bytes, at: 0, wide_codes: bytes.get(1) == Some(&0) };
    let mut text = String::new();
    while let Some(code) = from.code() {
        let Some(value) = from.value(kind_of(code)) else { break };
        text += &format!("{code}\n{value}\n");
    }
    text
}

fn kind_of(code: i32) -> Kind {
    match code {
        10..=59 | 110..=149 | 210..=239 | 460..=469 | 1010..=1059 => Kind::Real,
        60..=79 | 170..=179 | 270..=289 | 370..=389 | 400..=409 | 1060..=1070 => Kind::Short,
        90..=99 | 420..=429 | 440..=459 | 1071 => Kind::Long,
        160..=169 => Kind::LongLong,
        290..=299 => Kind::Byte,
        310..=319 | 1004 => Kind::Lump,
        _ => Kind::Text,
    }
}
