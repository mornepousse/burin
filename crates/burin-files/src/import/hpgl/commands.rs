//! Cutting a plotter file into its commands: two letters, then numbers, whatever separates them
//! (commas, spaces, semicolons, new lines). What isn't a command is passed over.

use super::types::Command;

/// The byte that ends a label until the file chooses another (end of text).
const LABEL_END: u8 = 3;
/// The byte that begins a printer's own instruction, around or inside the commands.
const ESCAPE: u8 = 0x1b;

/// The commands of a file, one after the other.
pub(super) struct Commands<'a> {
    bytes: &'a [u8],
    at: usize,
    label_end: u8,
}

impl<'a> Commands<'a> {
    pub(super) fn new(bytes: &'a [u8]) -> Self {
        Commands { bytes, at: 0, label_end: LABEL_END }
    }

    fn byte(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    /// Passes over a printer's instruction: `ESC . X numbers :` or `ESC % numbers X`.
    fn skip_escape(&mut self) {
        self.at += 1;
        match self.byte() {
            Some(b'.') => {
                self.at += 2;
                while let Some(b) = self.byte() {
                    if !(b.is_ascii_digit() || b == b';') {
                        self.at += usize::from(b == b':');
                        break;
                    }
                    self.at += 1;
                }
            }
            Some(b'%') => {
                self.at += 1;
                while self.byte().is_some_and(|b| b.is_ascii_digit() || b == b'-' || b == b'+') {
                    self.at += 1;
                }
                self.at += 1;
            }
            _ => self.at += 1,
        }
    }

    /// Passes over everything up to `end`, and `end` itself.
    fn skip_to(&mut self, end: u8) {
        while let Some(b) = self.byte() {
            self.at += 1;
            if b == end {
                break;
            }
        }
    }

    /// The numbers after a command, up to a semicolon or the next command. Signs begin a number;
    /// any other byte separates them; a quoted text is passed over.
    fn numbers(&mut self) -> Vec<f64> {
        let mut numbers = Vec::new();
        let mut word = String::new();
        while let Some(b) = self.byte() {
            if b.is_ascii_alphabetic() || b == ESCAPE {
                break;
            }
            self.at += 1;
            match b {
                b';' => break,
                b'"' => self.skip_to(b'"'),
                b'0'..=b'9' | b'.' => word.push(b as char),
                b'+' | b'-' => {
                    push_number(&mut numbers, &mut word);
                    word.push(b as char);
                }
                _ => push_number(&mut numbers, &mut word),
            }
        }
        push_number(&mut numbers, &mut word);
        numbers
    }

    /// What follows a command's two letters, by the command.
    fn read(&mut self, name: [u8; 2]) -> Command {
        match &name {
            // A label's text runs to its end mark; an encoded line to its semicolon.
            b"LB" => self.skip_to(self.label_end),
            b"PE" => self.skip_to(b';'),
            b"DT" | b"SM" => {
                let mark = self.byte().filter(|b| *b != b';' && *b != ESCAPE);
                if name == *b"DT" {
                    self.label_end = mark.unwrap_or(LABEL_END);
                }
                self.at += usize::from(mark.is_some());
                self.numbers();
            }
            _ => return Command { name, numbers: self.numbers() },
        }
        Command { name, numbers: Vec::new() }
    }
}

impl Iterator for Commands<'_> {
    type Item = Command;

    fn next(&mut self) -> Option<Command> {
        loop {
            let first = self.byte()?;
            if first == ESCAPE {
                self.skip_escape();
                continue;
            }
            let second = self.bytes.get(self.at + 1).copied();
            match second {
                Some(second) if first.is_ascii_alphabetic() && second.is_ascii_alphabetic() => {
                    self.at += 2;
                    return Some(self.read([first.to_ascii_uppercase(), second.to_ascii_uppercase()]));
                }
                _ => self.at += 1,
            }
        }
    }
}

/// Adds the number written in `word`, if it is one that can be drawn with, and empties `word`.
fn push_number(numbers: &mut Vec<f64>, word: &mut String) {
    if let Ok(n) = word.parse::<f64>() {
        if n.is_finite() {
            numbers.push(n);
        }
    }
    word.clear();
}
