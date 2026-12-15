//! A post processor file read in: its settings, number formats and blocks of lines.

use super::fields::{is_known_field, tokens_in};
use super::number_format::{parse_format, NumberFormat};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// Settings a post processor file may hold that Burin reads and does not apply: each gets a note saying so.
const SETTINGS_WITHOUT_EFFECT: [&str; 5] = ["DIRECT_OUTPUT", "ROTARY_WRAP_X", "ROTARY_WRAP_Y", "LASER_MODE", "SPINDLE_CONTROL"];

#[derive(Clone, Debug)]
pub struct PostDef {
    pub name: String,
    pub extension: String,
    /// `None` when the file doesn't say: the job's own unit is used.
    pub metric: Option<bool>,
    pub(super) line_ending: String,
    pub(super) line_start: f64,
    pub(super) line_step: f64,
    pub(super) line_max: f64,
    pub(super) formats: HashMap<String, NumberFormat>,
    pub blocks: HashMap<String, Vec<String>>,
    /// Things in the file this program doesn't act on, to show the user.
    pub notes: Vec<String>,
    /// Characters a text field must not contain, and what goes in their place.
    pub(super) substitute: Vec<(char, char)>,
    pub source: Option<PathBuf>,
    /// Comes down fast to just above the material. If not, the whole way down is at the plunge rate.
    pub(super) rapid_plunge: bool,
    /// A toolpath cut with the same tool as the one before doesn't say again what hasn't changed.
    pub(super) remembers: bool,
    /// A move that goes nowhere once its numbers are rounded isn't written.
    pub(super) skips_still: bool,
    /// A tool without a number goes by its place in the list of the file's tools.
    pub(super) numbers_tools: bool,
    /// Files for this machine are written with arcs unless the person turns them off.
    pub arcs_at_first: bool,
    /// Laid out like files the machine already runs, rather than from its documentation alone.
    pub proven: bool,
    /// Saved with one byte for each accented letter, rather than in UTF-8.
    one_byte_letters: bool,
}

impl PostDef {
    /// Without this section, a second tool in the same file would never be asked for.
    pub fn can_change_tool(&self) -> bool {
        self.blocks.contains_key("TOOLCHANGE")
    }

    /// Whether a new toolpath's lines give the spindle speed: then a toolpath with the same
    /// cutter at another speed needs no tool change, only its new speed.
    pub(super) fn new_segment_sets_speed(&self) -> bool {
        self.blocks.get("NEW_SEGMENT").is_some_and(|lines| lines.iter().any(|l| tokens_in(l).iter().any(|t| t == "S")))
    }

    /// Whether the file says how to write arcs both ways round, and how to write their centres:
    /// an arc without a proper centre would send the machine somewhere else entirely.
    pub fn can_write_arcs(&self) -> bool {
        let names = ["FIRST_CW_ARC_MOVE", "CW_ARC_MOVE", "FIRST_CCW_ARC_MOVE", "CCW_ARC_MOVE"];
        let centres_known = names.iter().filter_map(|n| self.blocks.get(*n)).flatten().all(|line| {
            tokens_in(line).iter().all(|t| !matches!(t.as_str(), "I" | "J" | "IA" | "JA" | "R") || self.formats.contains_key(t))
        });
        centres_known && names[..2].iter().any(|n| self.blocks.contains_key(*n)) && names[2..].iter().any(|n| self.blocks.contains_key(*n))
    }

    /// The bytes to save a file's text as. With one byte a letter, one that has no such byte becomes `?`.
    pub fn file_bytes(&self, text: String) -> Vec<u8> {
        if self.one_byte_letters {
            text.chars().map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?')).collect()
        } else {
            text.into_bytes()
        }
    }

    /// Reads a post processor. `base_loader` fetches a file named by `POST_BASE`.
    pub fn parse(text: &str, base_loader: &dyn Fn(&str) -> Option<String>) -> Result<PostDef, String> {
        Self::parse_inner(text, base_loader, 0)
    }

    fn parse_inner(text: &str, base_loader: &dyn Fn(&str) -> Option<String>, depth: usize) -> Result<PostDef, String> {
        // A file can build on another one: start from that, then let this file override it.
        let mut def = Self::base(text, base_loader, depth)?.unwrap_or_else(Self::blank);
        def.read_own(text);
        if depth == 0 {
            def.check_whole()?;
        }
        Ok(def)
    }

    /// A post processor with nothing read yet: what a file that leaves a setting out gets.
    fn blank() -> PostDef {
        PostDef {
            name: String::new(),
            extension: "nc".into(),
            metric: None,
            line_ending: "\n".into(),
            line_start: 0.0,
            line_step: 1.0,
            line_max: 999_999.0,
            formats: HashMap::new(),
            blocks: HashMap::new(),
            notes: Vec::new(),
            substitute: Vec::new(),
            source: None,
            rapid_plunge: true,
            remembers: false,
            skips_still: false,
            numbers_tools: false,
            arcs_at_first: false,
            proven: false,
            one_byte_letters: false,
        }
    }

    /// The file named by `POST_BASE`, read in, without its name; None when the file builds on no other.
    fn base(text: &str, base_loader: &dyn Fn(&str) -> Option<String>, depth: usize) -> Result<Option<PostDef>, String> {
        let base_name = text.lines().find_map(|l| {
            let (key, value) = l.split_once('=')?;
            key.trim().eq_ignore_ascii_case("POST_BASE").then(|| unquote(value))
        });
        let Some(name) = base_name else { return Ok(None) };
        if depth >= 5 {
            return Err(burin_base::i18n::tr("It builds on too many other files in a row.").into());
        }
        let base_text = base_loader(&name).ok_or_else(|| tf!("It builds on \"{name}\", which isn't next to it."))?;
        let mut def = Self::parse_inner(&base_text, base_loader, depth + 1)?;
        def.name = String::new();
        Ok(Some(def))
    }

    /// Takes the file's own lines: its blocks, number formats and settings, over what is there already.
    fn read_own(&mut self, text: &str) {
        let mut block: Option<String> = None;
        let mut own: Vec<(String, Vec<String>)> = Vec::new();
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('+') {
                continue;
            }
            let lower = line.to_lowercase();
            if lower == "begin" || lower.starts_with("begin ") || lower.starts_with("begin\t") {
                let name = line[5..].trim().to_uppercase();
                own.push((name.clone(), Vec::new()));
                block = Some(name);
                continue;
            }
            if block.is_some() && line.starts_with('"') {
                if let Some((_, lines)) = own.last_mut() {
                    lines.push(unquote(line));
                }
                continue;
            }
            if let Some(rest) = line.strip_prefix("VAR ").or_else(|| line.strip_prefix("var ")) {
                block = None;
                let Some((_, body)) = rest.split_once('=') else { continue };
                // The prefix may start with a space, so only the outer edge is trimmed.
                if let Some((token, format)) = parse_format(body) {
                    self.formats.insert(token, format);
                }
                continue;
            }
            let Some((key, value)) = line.split_once('=') else { continue };
            block = None;
            let (key, value) = (key.trim().to_uppercase(), unquote(value));
            self.set(&key, value);
        }
        for (name, lines) in own {
            self.blocks.insert(name, lines);
        }
    }

    /// Takes one setting of the file, `key = value`.
    fn set(&mut self, key: &str, value: String) {
        match key {
            "POST_NAME" => self.name = value,
            "FILE_EXTENSION" => self.extension = value.trim_start_matches('.').to_string(),
            "UNITS" => {
                let v = value.to_uppercase();
                self.metric = if v.contains("MM") || v.contains("METRIC") {
                    Some(true)
                } else if v.contains("INCH") {
                    Some(false)
                } else {
                    None
                };
            }
            "LINE_ENDING" => self.line_ending = parse_line_ending(&value),
            "LINE_NUMBER_START" => self.line_start = value.trim().parse().unwrap_or(0.0),
            "LINE_NUMBER_INCREMENT" => self.line_step = value.trim().parse().unwrap_or(1.0),
            "LINE_NUMBER_MAXIMUM" => self.line_max = value.trim().parse().unwrap_or(999_999.0),
            "POST_BASE" => {}
            "SUBSTITUTE" => self.substitute = parse_substitutions(&value),
            "RAPID_PLUNGE_TO_STARTZ" => self.rapid_plunge = !value.trim().eq_ignore_ascii_case("NO"),
            "REMEMBER_BETWEEN_TOOLPATHS" => self.remembers = is_yes(&value),
            "SKIP_STILL_MOVES" => self.skips_still = is_yes(&value),
            "NUMBER_TOOLS" => self.numbers_tools = is_yes(&value),
            "ARCS_AT_FIRST" => self.arcs_at_first = is_yes(&value),
            "PROVEN" => self.proven = is_yes(&value),
            "ENCODING" => self.one_byte_letters = value.trim().eq_ignore_ascii_case("LATIN1"),
            k if SETTINGS_WITHOUT_EFFECT.contains(&k) => self.notes.push(tf!("{k} is not applied.")),
            _ => {}
        }
    }

    /// What only the file asked for is held to, not those it builds on: a name, the blocks no file
    /// can do without, and the list of what Burin leaves blank.
    fn check_whole(&mut self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err(burin_base::i18n::tr("It has no POST_NAME, so it isn't a post processor.").into());
        }
        let has_rapid = ["INITIAL_RAPID_MOVE", "FIRST_RAPID_MOVE", "RAPID_MOVE"].iter().any(|b| self.blocks.contains_key(*b));
        if !has_rapid || !(self.blocks.contains_key("FEED_MOVE") || self.blocks.contains_key("FIRST_FEED_MOVE")) {
            return Err(burin_base::i18n::tr("It has no blocks for fast moves and cutting moves.").into());
        }
        self.note_unknown_fields();
        self.notes.sort();
        self.notes.dedup();
        Ok(())
    }

    fn note_unknown_fields(&mut self) {
        let mut unknown = BTreeSet::new();
        for (name, lines) in &self.blocks {
            if name.contains("ARC") || name.contains("HELICAL") || name.contains("SPIRAL") {
                continue;
            }
            for line in lines {
                for token in tokens_in(line) {
                    if !self.formats.contains_key(&token) && !is_known_field(&token) {
                        unknown.insert(token);
                    }
                }
            }
        }
        for t in unknown {
            self.notes.push(tf!("[{t}] is left blank."));
        }
    }

    /// Reads a post processor file, and any file it builds on from the same folder.
    pub fn load(path: &Path) -> Result<PostDef, String> {
        let bytes = burin_base::platform::read(path).map_err(|e| tf!("Could not read it: {e}"))?;
        let dir = path.parent().map(Path::to_path_buf);
        let loader = move |name: &str| -> Option<String> {
            let dir = dir.as_ref()?;
            let file = Path::new(name).file_name()?;
            burin_base::platform::read(dir.join(file)).ok().map(|b| decode(&b))
        };
        let mut def = PostDef::parse(&decode(&bytes), &loader)?;
        def.source = Some(path.to_path_buf());
        Ok(def)
    }
}

/// Bytes to text; older files aren't always UTF-8.
pub(super) fn decode(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => bytes.iter().map(|b| *b as char).collect(),
    }
}

/// `SUBSTITUTE`'s pairs: each character, then what it becomes. A number in brackets is a character code.
fn parse_substitutions(text: &str) -> Vec<(char, char)> {
    let text = unquote(text);
    let mut chars: Vec<char> = Vec::new();
    let mut rest = text.as_str();
    while let Some(c) = rest.chars().next() {
        let code =
            rest.strip_prefix('[').and_then(|r| r.split_once(']')).and_then(|(n, after)| n.trim().parse::<u8>().ok().map(|n| (n, after)));
        if let Some((n, after)) = code {
            chars.push(n as char);
            rest = after;
        } else {
            chars.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    chars.as_chunks::<2>().0.iter().map(|p| (p[0], p[1])).collect()
}

fn parse_line_ending(text: &str) -> String {
    let mut out = String::new();
    for piece in text.split('[').skip(1) {
        if let Some(code) = piece.split(']').next().and_then(|c| c.trim().parse::<u8>().ok()) {
            out.push(code as char);
        }
    }
    if out.is_empty() {
        "\n".to_string()
    } else {
        out
    }
}

fn is_yes(text: &str) -> bool {
    text.trim().eq_ignore_ascii_case("YES")
}

fn unquote(text: &str) -> String {
    let t = text.trim();
    t.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(t).to_string()
}
