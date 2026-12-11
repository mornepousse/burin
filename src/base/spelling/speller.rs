//! A dictionary: its words and affixes read from the two files, whether a word is known, and what a wrong one may be meant for.

use super::affix::{condition, Affix};
use super::flags::{FlagKind, Flags};
use super::Flag;
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// The biggest dictionary file read, in bytes (32 MB).
const BIGGEST_DICTIONARY: u64 = 32 << 20;
/// How many spellings are proposed for a word, at most.
const MOST_PROPOSED: usize = 3;
/// Longer "words" aren't looked into.
const LONGEST_WORD: usize = 60;

/// A dictionary.
#[derive(Default)]
pub struct Speller {
    pub(super) words: HashMap<String, Vec<Flag>>,
    /// By what they add.
    endings: HashMap<String, Vec<Affix>>,
    beginnings: HashMap<String, Vec<Affix>>,
    /// What is often written for something else.
    slips: Vec<(String, String)>,
    /// The letters of the language, the commonest first.
    letters: Vec<char>,
    /// A word with this flag isn't one on its own, or isn't one at all.
    unfinished: Vec<Flag>,
    forbidden: Option<Flag>,
}

impl Speller {
    /// Reads a dictionary by its list of words; its endings are in the file beside it.
    pub fn open(dic: &Path) -> Result<Speller, String> {
        let read = |p: &Path| -> Result<Vec<u8>, String> {
            let says = |e: std::io::Error| format!("{}: {e}", p.display());
            if std::fs::metadata(p).map_err(says)?.len() > BIGGEST_DICTIONARY {
                return Err(tf!("{} is too big for a dictionary.", p.display()));
            }
            std::fs::read(p).map_err(says)
        };
        Speller::parse(&read(&dic.with_extension("aff"))?, &read(dic)?)
    }

    pub fn parse(aff: &[u8], dic: &[u8]) -> Result<Speller, String> {
        let encoding = encoding_of(aff);
        let (aff, dic) = (text_of(aff, &encoding)?, text_of(dic, &encoding)?);
        let mut out = Speller::default();
        let flags = flags_of(&aff);
        let mut crossing: HashMap<(bool, Flag), bool> = HashMap::new();
        for line in aff.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            out.rule(&parts, &flags, &mut crossing);
        }
        // The first line only says how many words there are.
        for line in dic.lines().skip(1) {
            let word = line.split(['\t', ' ']).next().unwrap_or("").trim();
            if word.is_empty() || word.starts_with('#') {
                continue;
            }
            let (word, taken) = word.split_once('/').map_or((word, Vec::new()), |(w, f)| (w, flags.read(f)));
            out.words.entry(word.replace('’', "'")).or_default().extend(taken);
        }
        if out.words.len() < 2 {
            return Err(crate::base::i18n::tr("There are no words in this dictionary.").to_string());
        }
        Ok(out)
    }

    /// One line of the rules file, split in its words: the language's letters, a usual slip, a
    /// flag that marks words, or an affix.
    fn rule(&mut self, parts: &[&str], flags: &Flags, crossing: &mut HashMap<(bool, Flag), bool>) {
        match parts {
            ["TRY", letters, ..] => self.letters = letters.chars().take(60).collect(),
            ["REP", from, to, ..] => self.slips.push((from.to_string(), to.replace('_', " "))),
            ["NEEDAFFIX" | "PSEUDOROOT" | "ONLYINCOMPOUND", f, ..] => self.unfinished.extend(flags.plain(f).first()),
            ["FORBIDDENWORD", f, ..] => self.forbidden = flags.plain(f).first().copied(),
            [end @ ("SFX" | "PFX"), name, rest @ ..] => self.affix_rule(*end == "SFX", name, rest, flags, crossing),
            _ => {}
        }
    }

    /// A line about an ending (or a beginning) called `name`: the first such line says whether it
    /// goes with one at the other end, each following one is an affix.
    fn affix_rule(&mut self, ending: bool, name: &str, rest: &[&str], flags: &Flags, crossing: &mut HashMap<(bool, Flag), bool>) {
        let Some(flag) = flags.plain(name).first().copied() else { return };
        let Some(crosses) = crossing.get(&(ending, flag)).copied() else {
            // The line that says how many lines there are for this one.
            crossing.insert((ending, flag), rest.first() == Some(&"Y"));
            return;
        };
        let [strip, add, rest @ ..] = rest else { return };
        let (add, then) = add.split_once('/').map_or((*add, Vec::new()), |(a, f)| (a, flags.read(f)));
        let nothing = |t: &str| if t == "0" { String::new() } else { t.replace('’', "'") };
        let affix = Affix { flag, strip: nothing(strip), when: condition(rest.first().copied().unwrap_or(".")), crosses, then };
        let list = if ending { &mut self.endings } else { &mut self.beginnings };
        list.entry(nothing(add)).or_default().push(affix);
    }

    /// Whether a word of the list takes all of these affixes.
    fn listed(&self, word: &str, with: &[Flag]) -> bool {
        let Some(flags) = self.words.get(word) else { return false };
        if self.forbidden.is_some_and(|f| flags.contains(&f)) {
            return false;
        }
        with.iter().all(|f| flags.contains(f)) && (!with.is_empty() || !self.unfinished.iter().any(|f| flags.contains(f)))
    }

    /// What a word can be without one of the endings, and which ending that is.
    fn without_ending<'a>(&'a self, word: &'a str) -> impl Iterator<Item = (String, &'a Affix)> + 'a {
        let cuts = word.char_indices().map(|(k, _)| k).chain([word.len()]);
        cuts.filter_map(move |k| Some((&word[..k], self.endings.get(&word[k..])?))).flat_map(|(head, list)| {
            list.iter().filter_map(move |a| {
                let stem = format!("{head}{}", a.strip);
                let mut last = stem.chars().rev();
                let fits = a.when.iter().rev().all(|s| last.next().is_some_and(|c| s.takes(c)));
                (fits && !stem.is_empty()).then_some((stem, a))
            })
        })
    }

    fn without_beginning<'a>(&'a self, word: &'a str) -> impl Iterator<Item = (String, &'a Affix)> + 'a {
        let cuts = word.char_indices().map(|(k, _)| k).chain([word.len()]);
        cuts.filter_map(move |k| Some((&word[k..], self.beginnings.get(&word[..k])?))).flat_map(|(tail, list)| {
            list.iter().filter_map(move |a| {
                let stem = format!("{}{tail}", a.strip);
                let mut first = stem.chars();
                let fits = a.when.iter().all(|s| first.next().is_some_and(|c| s.takes(c)));
                (fits && !stem.is_empty()).then_some((stem, a))
            })
        })
    }

    /// Whether this is a word, letter for letter.
    fn exact(&self, word: &str) -> bool {
        if self.words.get(word).is_some_and(|f| self.forbidden.is_some_and(|no| f.contains(&no))) {
            return false;
        }
        if self.listed(word, &[]) {
            return true;
        }
        for (stem, end) in self.without_ending(word) {
            if self.listed(&stem, &[end.flag]) {
                return true;
            }
            for (root, start) in self.without_beginning(&stem) {
                let taken = end.crosses && start.crosses && self.listed(&root, &[end.flag, start.flag]);
                if taken || (end.then.contains(&start.flag) && self.listed(&root, &[end.flag])) {
                    return true;
                }
            }
            // An ending on an ending.
            for (root, inner) in self.without_ending(&stem).filter(|(_, inner)| inner.then.contains(&end.flag)) {
                if self.listed(&root, &[inner.flag]) {
                    return true;
                }
            }
        }
        self.without_beginning(word).any(|(stem, start)| self.listed(&stem, &[start.flag]))
    }

    /// Whether this is a word, a name at the start of a sentence, or one all in capitals.
    fn word(&self, word: &str) -> bool {
        if self.exact(word) {
            return true;
        }
        let low = word.to_lowercase();
        if low != word && self.exact(&low) {
            return true;
        }
        let all_capitals = word.chars().count() > 1 && !word.chars().any(char::is_lowercase);
        all_capitals && self.exact(&capitalised(&low))
    }

    /// Whether a word is spelt right, joined words (with hyphens) taken one by one if need be.
    pub fn knows(&self, word: &str) -> bool {
        let word = word.replace('’', "'");
        if word.chars().count() > LONGEST_WORD || self.word(&word) {
            return true;
        }
        let parts: Vec<&str> = word.split(['-', '\'']).filter(|p| !p.is_empty()).collect();
        // What a word is shortened to before another ("l'", "'s") passes.
        parts.len() > 1 && parts.iter().all(|p| p.chars().count() < 3 || self.word(p))
    }

    /// Spellings a wrong word may be meant for, the likeliest first.
    pub fn proposals(&self, word: &str) -> Vec<String> {
        let wrong = word.replace('’', "'");
        let low = wrong.to_lowercase();
        let letters: Vec<char> = low.chars().collect();
        let mut out: Vec<String> = Vec::new();
        let mut seen: HashSet<String> = HashSet::from([low.clone()]);
        let mut offer = |try_it: String| {
            if out.len() < MOST_PROPOSED && seen.insert(try_it.clone()) && try_it.split(' ').all(|w| !w.is_empty() && self.word(w)) {
                out.push(try_it);
            }
        };
        let n = letters.len();
        self.other_accents(&letters, &mut offer);
        self.usual_slips(&low, &mut offer);
        self.small_changes(&letters, &mut offer);
        let shout = n > 1 && !word.chars().any(char::is_lowercase);
        let name = word.chars().next().is_some_and(char::is_uppercase);
        let like = |w: String| {
            if shout {
                w.to_uppercase()
            } else if name {
                capitalised(&w)
            } else {
                w
            }
        };
        out.into_iter().map(like).collect()
    }

    /// Offers the same letters with other accents.
    fn other_accents(&self, letters: &[char], offer: &mut dyn FnMut(String)) {
        for (k, letter) in letters.iter().enumerate() {
            for c in self.letters.iter().filter(|c| bare(**c) == bare(*letter)) {
                offer(spliced(letters, k, k + 1, &[*c]));
            }
        }
    }

    /// Offers the word with what is often written by mistake put right.
    fn usual_slips(&self, low: &str, offer: &mut dyn FnMut(String)) {
        for (from, to) in &self.slips {
            let (start, end) = (from.starts_with('^'), from.ends_with('$'));
            let from = from.trim_start_matches('^').trim_end_matches('$');
            if from.is_empty() {
                continue;
            }
            for (k, _) in low.match_indices(from) {
                if (!start || k == 0) && (!end || k + from.len() == low.len()) {
                    offer(format!("{}{to}{}", &low[..k], &low[k + from.len()..]));
                }
            }
        }
    }

    /// Offers the word with two letters swapped, one letter less, one more, one changed, and cut in two.
    fn small_changes(&self, letters: &[char], offer: &mut dyn FnMut(String)) {
        let n = letters.len();
        for k in 1..n {
            offer(spliced(letters, k - 1, k + 1, &[letters[k], letters[k - 1]]));
        }
        for k in 0..n {
            offer(spliced(letters, k, k + 1, &[]));
        }
        for k in 0..=n {
            for c in self.letters.iter().filter(|c| !c.is_uppercase()) {
                offer(spliced(letters, k, k, &[*c]));
            }
        }
        for k in 0..n {
            for c in self.letters.iter().filter(|c| !c.is_uppercase()) {
                offer(spliced(letters, k, k + 1, &[*c]));
            }
        }
        // Two words run together.
        for k in 2..n.saturating_sub(1) {
            offer(spliced(letters, k, k, &[' ']));
        }
    }
}

/// The letters with those from `k` up to `upto` replaced by `put`.
fn spliced(letters: &[char], k: usize, upto: usize, put: &[char]) -> String {
    letters[..k].iter().chain(put).chain(&letters[upto..]).collect()
}

/// How flags are written, and the sets of flags said by their number, from the rules file.
fn flags_of(aff: &str) -> Flags {
    let mut flags = Flags { kind: FlagKind::Letter, sets: Vec::new() };
    // How flags are written comes first, wherever it's said.
    for line in aff.lines() {
        match line.split_whitespace().collect::<Vec<_>>().as_slice() {
            ["FLAG", "long", ..] => flags.kind = FlagKind::Two,
            ["FLAG", "num", ..] => flags.kind = FlagKind::Number,
            _ => {}
        }
    }
    // The first of these only says how many follow.
    let sets: Vec<Vec<Flag>> =
        aff.lines().filter_map(|l| l.strip_prefix("AF ")).skip(1).map(|l| flags.plain(l.split_whitespace().next().unwrap_or(""))).collect();
    flags.sets = sets;
    flags
}

/// The text of a dictionary's file, by the encoding its first lines give.
fn text_of(bytes: &[u8], encoding: &str) -> Result<String, String> {
    let name = encoding.trim().to_ascii_uppercase();
    match name.as_str() {
        "" | "UTF-8" | "UTF8" => Ok(String::from_utf8_lossy(bytes).into_owned()),
        "ISO8859-1" | "ISO-8859-1" | "ISO8859-15" | "ISO-8859-15" | "MICROSOFT-CP1252" | "CP1252" => {
            let late = name.ends_with("15");
            Ok(bytes
                .iter()
                .map(|b| match (b, late) {
                    (0xbd, true) => 'œ',
                    (0xbc, true) => 'Œ',
                    (0x9c, false) => 'œ',
                    (0x8c, false) => 'Œ',
                    (0x92, _) => '’',
                    (b, _) => *b as char,
                })
                .collect())
        }
        _ => Err(tf!("This dictionary is written in a way Burin doesn't read ({}).", name)),
    }
}

fn encoding_of(bytes: &[u8]) -> String {
    let head = String::from_utf8_lossy(bytes);
    head.lines().find_map(|l| l.trim_start_matches('\u{feff}').strip_prefix("SET ")).unwrap_or("").trim().to_string()
}

fn capitalised(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map_or_else(String::new, |c| c.to_uppercase().chain(letters).collect())
}

/// A letter without its accent.
fn bare(c: char) -> char {
    match c {
        'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' | 'í' | 'ì' => 'i',
        'ô' | 'ö' | 'ó' | 'ò' | 'õ' => 'o',
        'ù' | 'û' | 'ü' | 'ú' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        'ÿ' => 'y',
        c => c,
    }
}
