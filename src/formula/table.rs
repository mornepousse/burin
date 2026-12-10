//! Tables of data as spreadsheets save them (CSV): the text of the file, and its lines split in columns.

/// What Windows-1252 writes with the bytes 0x80 to 0x9F. Those it leaves out stand for themselves.
const WINDOWS_1252: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž', '\u{8F}', '\u{90}', '‘', '’', '“', '”', '•', '–',
    '—', '˜', '™', 'š', '›', 'œ', '\u{9D}', 'ž', 'Ÿ',
];
/// The mark some programs put at the start of a text file.
const BYTE_ORDER_MARK: char = '\u{FEFF}';

/// What separates the columns of a table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Separator {
    Comma,
    Tab,
    Semicolon,
    /// Any number of blanks.
    Space,
}

impl Separator {
    /// The one a table uses, by its first line: tab, then semicolon, else comma.
    pub fn of(table: &str) -> Separator {
        let first = first_line(table);
        [Separator::Tab, Separator::Semicolon].into_iter().find(|s| s.is_in(first)).unwrap_or(Separator::Comma)
    }

    /// Whether it separates columns in this line: what is in quotes doesn't count.
    pub fn is_in(self, line: &str) -> bool {
        let parts: Vec<&str> = line.split('"').collect();
        // Quotes that don't pair up are only signs.
        let step = if parts.len().is_multiple_of(2) { 1 } else { 2 };
        parts.iter().step_by(step).any(|part| part.contains(|c| self.separates(c)))
    }

    fn separates(self, c: char) -> bool {
        match self {
            Separator::Comma => c == ',',
            Separator::Tab => c == '\t',
            Separator::Semicolon => c == ';',
            Separator::Space => c.is_whitespace(),
        }
    }

    /// The lines of a table, each split in columns; empty ones are left out. A cell in quotes can
    /// hold the separator, several lines, and quotes written twice.
    pub fn lines(self, table: &str) -> Vec<Vec<String>> {
        let mut cells = Cells { rest: table.trim_start_matches(BYTE_ORDER_MARK), separator: self };
        std::iter::from_fn(|| cells.next_line()).filter(|line| !line.is_empty()).collect()
    }
}

/// A table being read.
struct Cells<'a> {
    rest: &'a str,
    separator: Separator,
}

impl Cells<'_> {
    /// The cells of the next line, none when it is empty; None at the end of the table.
    fn next_line(&mut self) -> Option<Vec<String>> {
        if self.rest.is_empty() {
            return None;
        }
        let line = self.rest.split('\n').next().unwrap_or("");
        if line.trim().is_empty() {
            self.rest = self.rest.get(line.len() + 1..).unwrap_or("");
            return Some(Vec::new());
        }
        let mut out = Vec::new();
        loop {
            self.skip_blanks();
            if self.separator == Separator::Space && (self.rest.is_empty() || self.rest.starts_with('\n')) {
                break;
            }
            let cell = self.quoted().unwrap_or_else(|| self.plain());
            out.push(cell);
            match self.rest.chars().next() {
                Some(c) if c != '\n' => self.rest = &self.rest[c.len_utf8()..],
                _ => break,
            }
        }
        self.rest = self.rest.strip_prefix('\n').unwrap_or(self.rest);
        Some(out)
    }

    /// The blanks in front of a cell, which aren't part of it.
    fn skip_blanks(&mut self) {
        let separator = self.separator;
        self.rest = self
            .rest
            .trim_start_matches(|c: char| c.is_whitespace() && c != '\n' && (separator == Separator::Space || !separator.separates(c)));
    }

    /// A cell in quotes, up to what ends it. None when it isn't one: no closing quote, or more
    /// text after it.
    fn quoted(&mut self) -> Option<String> {
        let mut rest = self.rest.strip_prefix('"')?;
        let mut cell = String::new();
        loop {
            let end = rest.find('"')?;
            cell.push_str(&rest[..end]);
            rest = &rest[end + 1..];
            match rest.strip_prefix('"') {
                Some(after) => {
                    cell.push('"');
                    rest = after;
                }
                None => break,
            }
        }
        let ends = |c: char| c == '\n' || self.separator.separates(c);
        let blanks = rest.find(|c: char| ends(c) || !c.is_whitespace()).unwrap_or(rest.len());
        let after = &rest[blanks..];
        if !after.is_empty() && !after.starts_with(ends) {
            return None;
        }
        self.rest = after;
        Some(cell.replace("\r\n", "\n"))
    }

    /// A cell as it is written, without the blanks around it.
    fn plain(&mut self) -> String {
        let end = self.rest.find(|c: char| c == '\n' || self.separator.separates(c)).unwrap_or(self.rest.len());
        let (cell, rest) = self.rest.split_at(end);
        self.rest = rest;
        cell.trim().to_string()
    }
}

/// The text of a file of data: UTF-8 (or UTF-16 that says so), or else what older spreadsheets on
/// Windows write.
pub fn text_of_file(bytes: &[u8]) -> String {
    let utf16 = |order: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = bytes[2..].chunks(2).filter_map(|pair| pair.try_into().ok()).map(order).collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xFF, 0xFE, ..] => return utf16(u16::from_le_bytes),
        [0xFE, 0xFF, ..] => return utf16(u16::from_be_bytes),
        _ => {}
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => text.trim_start_matches(BYTE_ORDER_MARK).to_string(),
        Err(_) => bytes.iter().map(|b| windows_1252(*b)).collect(),
    }
}

fn windows_1252(byte: u8) -> char {
    match byte {
        0x80..=0x9F => WINDOWS_1252[usize::from(byte - 0x80)],
        _ => char::from(byte),
    }
}

/// The first line with something in it, and what follows it as far as its quotes go.
pub fn first_line(table: &str) -> &str {
    let table = table.trim_start_matches(|c: char| c == BYTE_ORDER_MARK || c == '\r' || c == '\n');
    let Some(alone) = table.lines().find(|l| !l.trim().is_empty()) else { return "" };
    let from = &table[table.find(alone).unwrap_or(0)..];
    let mut in_quotes = false;
    let end = from.find(|c: char| {
        in_quotes ^= c == '"';
        c == '\n' && !in_quotes
    });
    // Quotes that don't pair up in the whole table are only signs.
    match end {
        Some(end) => &from[..end],
        None if in_quotes => alone,
        None => from,
    }
}
