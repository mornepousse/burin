//! What stands for a long thing in the recording: a short number made from all of it.

use std::io::Write;

/// What a project's decimal numbers are multiplied by before being rounded. Computers may differ in
/// a number's very last digits: far fewer are kept. Not a round number, so that the sizes people
/// type never fall between two.
const NUMBER_SCALE: f64 = 98_765.432_1;

/// A number made from bytes (FNV-1a), the same everywhere.
struct Print(u64);

impl Print {
    fn new() -> Print {
        Print(0xcbf2_9ce4_8422_2325)
    }

    fn eat(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 = (self.0 ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3);
        }
    }
}

/// Reads JSON as it is written and prints it, its decimal numbers rounded.
struct JsonPrint {
    print: Print,
    /// The number being read.
    number: Vec<u8>,
    in_text: bool,
    escaped: bool,
}

impl JsonPrint {
    fn end_number(&mut self) {
        let text = std::str::from_utf8(&self.number).unwrap_or_default();
        match text.parse::<f64>().ok().filter(|_| text.contains(['.', 'e'])) {
            Some(v) => self.print.eat(&((v * NUMBER_SCALE).round() as i64).to_le_bytes()),
            None => self.print.eat(text.as_bytes()),
        }
        self.number.clear();
    }

    fn take(&mut self, b: u8) {
        if !self.in_text && (b.is_ascii_digit() || matches!(b, b'-' | b'+' | b'.') || (matches!(b, b'e' | b'E') && !self.number.is_empty()))
        {
            self.number.push(b);
            return;
        }
        if !self.number.is_empty() {
            self.end_number();
        }
        if b == b'"' && !self.escaped {
            self.in_text = !self.in_text;
        }
        self.escaped = self.in_text && b == b'\\' && !self.escaped;
        self.print.eat(&[b]);
    }
}

impl Write for JsonPrint {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        bytes.iter().for_each(|b| self.take(*b));
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Stands for a project as it is saved.
pub(super) fn project_print(doc: &impl serde::Serialize) -> String {
    let mut out = JsonPrint { print: Print::new(), number: Vec::new(), in_text: false, escaped: false };
    serde_json::to_writer(&mut out, doc).expect("a project can be saved");
    format!("{:08x}", out.print.0 as u32)
}

/// Stands for a text.
pub(super) fn text_print(text: &str) -> String {
    let mut print = Print::new();
    print.eat(text.as_bytes());
    format!("{:04x}", (print.0 >> 16) as u16)
}
