//! Reads a language's file. It's in the `.po` format of the gettext tools, the one translators'
//! programs open:
//!
//! ```text
//! msgid "{} shape"            the English text of the code
//! msgid_plural "{} shapes"    the same for several things, for a text that changes with a number
//! msgstr[0] "{} forme"        its wordings, one for each of the language's plurals
//! msgstr[1] "{} formes"       (an ordinary text has one, after a plain `msgstr`)
//! ```
//!
//! An English word said in several ways starts with a `msgctxt` line, which tells which one is meant.
//! A text can go on over several lines, each between quotes. Lines in `#` are comments, except
//! `#, fuzzy`: a wording its translator isn't sure of, which isn't used. The entry of the empty
//! text is the file's header.

/// What a language's file says.
#[derive(Default)]
pub(super) struct Po {
    pub(super) entries: Vec<Entry>,
    /// What couldn't be read, with the line it's on. Those entries are left out, and the others kept.
    pub(super) faults: Vec<(usize, &'static str)>,
    header: String,
}

/// One text of the program with its wording.
#[derive(Default)]
pub(super) struct Entry {
    /// Which meaning of the English text it is, when it has several.
    pub(super) context: Option<String>,
    pub(super) english: String,
    /// The English text for several things, when there is one.
    pub(super) several: Option<String>,
    pub(super) wordings: Vec<String>,
    unsure: bool,
    broken: bool,
}

/// The part of an entry being read, which the lines in quotes that follow go on with.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Nothing,
    Context,
    English,
    Several,
    Wording(usize),
}

/// Where the reading is at.
struct Reader {
    po: Po,
    entry: Entry,
    part: Part,
    line: usize,
}

/// The most plurals a language is taken to have (Arabic has six), so a file that's damaged can't ask for millions.
const MOST_PLURALS: usize = 10;

impl Po {
    /// A line of the header, such as `Plural-Forms`.
    pub(super) fn header(&self, name: &str) -> Option<&str> {
        self.header.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix(':')).map(str::trim)
    }
}

impl Entry {
    /// Whether the interface can use it: none of its wordings is missing or in doubt.
    pub(super) fn is_ready(&self) -> bool {
        !self.unsure && !self.wordings.is_empty() && self.wordings.iter().all(|w| !w.is_empty())
    }

    /// What its wordings are found by.
    pub(super) fn key(&self) -> String {
        match &self.context {
            Some(context) => super::wordings::in_context(context, &self.english),
            None => self.english.clone(),
        }
    }

    fn part(&mut self, part: Part) -> Option<&mut String> {
        match part {
            Part::Nothing => None,
            Part::Context => Some(self.context.get_or_insert_default()),
            Part::English => Some(&mut self.english),
            Part::Several => Some(self.several.get_or_insert_default()),
            Part::Wording(i) => {
                if self.wordings.len() <= i {
                    self.wordings.resize(i + 1, String::new());
                }
                self.wordings.get_mut(i)
            }
        }
    }
}

impl Reader {
    fn line(&mut self, line: &str) {
        if line.is_empty() || line.starts_with('#') {
            self.end_if_worded();
        }
        if let Some(comment) = line.strip_prefix('#') {
            if comment.starts_with(',') && comment.contains("fuzzy") {
                self.entry.unsure = true;
            }
        } else if line.starts_with('"') {
            self.text(line);
        } else if let Some((word, text)) = line.split_once(char::is_whitespace) {
            self.start_part(word);
            self.text(text.trim());
        } else if !line.is_empty() {
            self.fault("a line that is neither a text nor a comment");
        }
    }

    /// A line that starts with a word such as `msgid`.
    fn start_part(&mut self, word: &str) {
        let starts = match word {
            "msgctxt" => true,
            "msgid" => self.part != Part::Context,
            _ => false,
        };
        if starts && (self.entry.broken || self.part != Part::Nothing) {
            self.end_entry();
        }
        self.part = match word {
            "msgctxt" => Part::Context,
            "msgid" => Part::English,
            "msgid_plural" => Part::Several,
            "msgstr" => Part::Wording(0),
            _ => match plural_number(word) {
                Some(i) => Part::Wording(i),
                None => {
                    self.fault("a line that starts with an unknown word");
                    Part::Nothing
                }
            },
        };
    }

    /// Adds a text in quotes to the part being read.
    fn text(&mut self, quoted: &str) {
        match (unquoted(quoted), self.entry.part(self.part)) {
            (Some(text), Some(part)) => part.push_str(&text),
            (None, _) => self.fault("a text that isn't well between quotes"),
            (Some(_), None) => self.fault("a text that belongs to nothing"),
        }
    }

    fn fault(&mut self, what: &'static str) {
        self.po.faults.push((self.line, what));
        self.entry.broken = true;
    }

    /// The entry being read is over once it has a wording, or a fault: what comes next belongs to another.
    fn end_if_worded(&mut self) {
        if self.entry.broken || matches!(self.part, Part::Wording(_)) {
            self.end_entry();
        }
    }

    fn end_entry(&mut self) {
        let mut entry = std::mem::take(&mut self.entry);
        self.part = Part::Nothing;
        if entry.broken {
            return;
        }
        if entry.english.is_empty() {
            if let Some(header) = entry.wordings.pop() {
                self.po.header = header;
            }
        } else {
            self.po.entries.push(entry);
        }
    }
}

/// Reads a whole file, whatever state it's in.
pub(super) fn read(file: &str) -> Po {
    let mut reader = Reader { po: Po::default(), entry: Entry::default(), part: Part::Nothing, line: 0 };
    for line in file.lines() {
        reader.line += 1;
        reader.line(line.trim().trim_start_matches('\u{feff}'));
    }
    reader.end_entry();
    reader.po
}

/// The number in `msgstr[2]`.
fn plural_number(word: &str) -> Option<usize> {
    word.strip_prefix("msgstr[")?.strip_suffix(']')?.parse().ok().filter(|i| *i < MOST_PLURALS)
}

/// The text between quotes, its signs such as `\n` made into what they stand for.
fn unquoted(quoted: &str) -> Option<String> {
    let inside = quoted.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::with_capacity(inside.len());
    let mut letters = inside.chars();
    while let Some(c) = letters.next() {
        out.push(match c {
            '"' => return None,
            '\\' => match letters.next()? {
                'n' => '\n',
                't' => '\t',
                'r' => '\r',
                other => other,
            },
            c => c,
        });
    }
    Some(out)
}
