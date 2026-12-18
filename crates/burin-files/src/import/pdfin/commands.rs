//! Drawing commands read word by word: numbers waiting for their command, names, and what is passed over.

/// Drawing commands being read: how far the reading is, the numbers waiting for their command,
/// the last name met (the form a `Do` draws) and how many braces are open.
pub(super) struct Commands<'a> {
    pub(super) data: &'a [u8],
    pub(super) i: usize,
    pub(super) stack: Vec<f64>,
    pub(super) last_name: Vec<u8>,
    /// The name before that one.
    pub(super) name_before: Vec<u8>,
    pub(super) braces: usize,
    /// Where the outermost brace opened.
    body_start: usize,
    /// A procedure just closed: the name written before it, and its text.
    pub(super) procedure: Option<(Vec<u8>, &'a [u8])>,
}

impl<'a> Commands<'a> {
    pub(super) fn new(data: &'a [u8]) -> Commands<'a> {
        Commands {
            data,
            i: 0,
            stack: Vec::new(),
            last_name: Vec::new(),
            name_before: Vec::new(),
            braces: 0,
            body_start: 0,
            procedure: None,
        }
    }

    /// A command is done: the numbers and names before it are no longer waiting.
    pub(super) fn done(&mut self) {
        self.stack.clear();
        self.last_name.clear();
        self.name_before.clear();
    }

    /// Passes what stands at the reading place when it is neither a number nor a command: a
    /// comment, a string, brackets, a name, a blank. False when it is none of these.
    pub(super) fn skip(&mut self) -> bool {
        let (data, n) = (self.data, self.data.len());
        let c = data[self.i];
        match c {
            b'%' => {
                while self.i < n && data[self.i] != b'\n' && data[self.i] != b'\r' {
                    self.i += 1;
                }
            }
            b'(' => self.skip_string(),
            b'<' if data.get(self.i + 1) == Some(&b'<') => self.i += 2,
            b'>' if data.get(self.i + 1) == Some(&b'>') => self.i += 2,
            b'<' => {
                while self.i < n && data[self.i] != b'>' {
                    self.i += 1;
                }
                self.i += 1;
            }
            b'{' => {
                if self.braces == 0 {
                    self.body_start = self.i + 1;
                }
                self.braces += 1;
                self.i += 1;
            }
            b'}' => {
                if self.braces == 1 {
                    self.procedure = Some((std::mem::take(&mut self.last_name), &data[self.body_start..self.i]));
                }
                self.braces = self.braces.saturating_sub(1);
                self.i += 1;
                self.stack.clear();
            }
            b'[' | b']' => self.i += 1,
            b'/' => {
                let from = self.i;
                self.i += 1;
                while self.i < n && !is_delimiter(data[self.i]) {
                    self.i += 1;
                }
                // Names inside a procedure are its own.
                if self.braces == 0 {
                    self.name_before = std::mem::replace(&mut self.last_name, data[from..self.i].to_vec());
                }
            }
            _ if c.is_ascii_whitespace() => self.i += 1,
            _ => return false,
        }
        true
    }

    /// A string: skipped, nested brackets and escapes too.
    fn skip_string(&mut self) {
        let mut depth = 0;
        while self.i < self.data.len() {
            match self.data[self.i] {
                b'\\' => self.i += 1,
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                _ => {}
            }
            self.i += 1;
        }
        self.i += 1;
        self.stack.clear();
    }

    /// The word at the reading place, up to the next delimiter; none when a stray delimiter
    /// stands there, which is passed.
    pub(super) fn word(&mut self) -> Option<&'a [u8]> {
        let from = self.i;
        while self.i < self.data.len() && !is_delimiter(self.data[self.i]) {
            self.i += 1;
        }
        if self.i == from {
            self.i += 1;
            return None;
        }
        Some(&self.data[from..self.i])
    }

    /// Whether the word is a number: it then waits for its command, with the 63 before it at most.
    pub(super) fn number(&mut self, word: &[u8]) -> bool {
        let Some(v) = std::str::from_utf8(word).ok().and_then(|w| w.parse::<f64>().ok()) else { return false };
        self.stack.push(v);
        if self.stack.len() > 64 {
            self.stack.remove(0);
        }
        true
    }

    /// The last `k` numbers, when there are that many.
    pub(super) fn take(&self, k: usize) -> Option<Vec<f64>> {
        (self.stack.len() >= k).then(|| self.stack[self.stack.len() - k..].to_vec())
    }
}

/// Whether a byte ends a word or a name.
pub(super) fn is_delimiter(c: u8) -> bool {
    c.is_ascii_whitespace() || matches!(c, b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%')
}
