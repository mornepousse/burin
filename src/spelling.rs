//! Checking the spelling of a text against a dictionary kept on the computer, in the two files
//! most programs share: a list of words (.dic) and the endings and beginnings they take (.aff).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// The biggest dictionary file read, in bytes (32 MB).
const BIGGEST_DICTIONARY: u64 = 32 << 20;
/// How many spellings are proposed for a word, at most.
const MOST_PROPOSED: usize = 3;
/// Longer "words" aren't looked into.
const LONGEST_WORD: usize = 60;

type Flag = u32;

/// How the flags after a word are written.
#[derive(Clone, Copy, PartialEq)]
enum FlagKind {
    Letter,
    Two,
    Number,
}

/// One character of an affix's condition.
enum Spot {
    Any,
    One(char),
    Among(Vec<char>),
    NotAmong(Vec<char>),
}

impl Spot {
    fn takes(&self, c: char) -> bool {
        match self {
            Spot::Any => true,
            Spot::One(o) => *o == c,
            Spot::Among(l) => l.contains(&c),
            Spot::NotAmong(l) => !l.contains(&c),
        }
    }
}

/// A beginning or an ending some words take.
struct Affix {
    flag: Flag,
    /// What it takes the place of.
    strip: String,
    when: Vec<Spot>,
    /// It can go with one at the other end.
    crosses: bool,
    /// The affixes the word so made takes in turn.
    then: Vec<Flag>,
}

/// A dictionary.
#[derive(Default)]
pub struct Speller {
    words: HashMap<String, Vec<Flag>>,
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
        let sets: Vec<Vec<Flag>> = aff
            .lines()
            .filter_map(|l| l.strip_prefix("AF "))
            .skip(1)
            .map(|l| flags.plain(l.split_whitespace().next().unwrap_or("")))
            .collect();
        flags.sets = sets;
        let mut crossing: HashMap<(bool, Flag), bool> = HashMap::new();
        for line in aff.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            match parts.as_slice() {
                ["TRY", letters, ..] => out.letters = letters.chars().take(60).collect(),
                ["REP", from, to, ..] => out.slips.push((from.to_string(), to.replace('_', " "))),
                ["NEEDAFFIX" | "PSEUDOROOT" | "ONLYINCOMPOUND", f, ..] => out.unfinished.extend(flags.plain(f).first()),
                ["FORBIDDENWORD", f, ..] => out.forbidden = flags.plain(f).first().copied(),
                [end @ ("SFX" | "PFX"), name, rest @ ..] => {
                    let ending = *end == "SFX";
                    let Some(flag) = flags.plain(name).first().copied() else { continue };
                    let Some(crosses) = crossing.get(&(ending, flag)).copied() else {
                        // The line that says how many lines there are for this one.
                        crossing.insert((ending, flag), rest.first() == Some(&"Y"));
                        continue;
                    };
                    let [strip, add, rest @ ..] = rest else { continue };
                    let (add, then) = add.split_once('/').map_or((*add, Vec::new()), |(a, f)| (a, flags.read(f)));
                    let nothing = |t: &str| if t == "0" { String::new() } else { t.replace('’', "'") };
                    let affix = Affix { flag, strip: nothing(strip), when: condition(rest.first().copied().unwrap_or(".")), crosses, then };
                    let list = if ending { &mut out.endings } else { &mut out.beginnings };
                    list.entry(nothing(add)).or_default().push(affix);
                }
                _ => {}
            }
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
            return Err(crate::i18n::tr("There are no words in this dictionary.").to_string());
        }
        Ok(out)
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
        let with = |k: usize, upto: usize, put: &[char]| -> String { letters[..k].iter().chain(put).chain(&letters[upto..]).collect() };
        let n = letters.len();
        // The same letters with other accents.
        for (k, letter) in letters.iter().enumerate() {
            for c in self.letters.iter().filter(|c| bare(**c) == bare(*letter)) {
                offer(with(k, k + 1, &[*c]));
            }
        }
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
        for k in 1..n {
            offer(with(k - 1, k + 1, &[letters[k], letters[k - 1]]));
        }
        for k in 0..n {
            offer(with(k, k + 1, &[]));
        }
        for k in 0..=n {
            for c in self.letters.iter().filter(|c| !c.is_uppercase()) {
                offer(with(k, k, &[*c]));
            }
        }
        for k in 0..n {
            for c in self.letters.iter().filter(|c| !c.is_uppercase()) {
                offer(with(k, k + 1, &[*c]));
            }
        }
        // Two words run together.
        for k in 2..n.saturating_sub(1) {
            offer(with(k, k, &[' ']));
        }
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
}

struct Flags {
    kind: FlagKind,
    /// Sets of flags, said by their number.
    sets: Vec<Vec<Flag>>,
}

impl Flags {
    fn plain(&self, text: &str) -> Vec<Flag> {
        match self.kind {
            FlagKind::Letter => text.chars().map(|c| c as Flag).collect(),
            FlagKind::Two => {
                let c: Vec<char> = text.chars().collect();
                c.chunks_exact(2).map(|p| ((p[0] as Flag) << 11) ^ p[1] as Flag).collect()
            }
            FlagKind::Number => text.split(',').filter_map(|n| n.trim().parse().ok()).collect(),
        }
    }

    fn read(&self, text: &str) -> Vec<Flag> {
        if self.sets.is_empty() {
            return self.plain(text);
        }
        let set = text.parse::<usize>().ok().and_then(|n| self.sets.get(n.checked_sub(1)?));
        set.cloned().unwrap_or_else(|| self.plain(text))
    }
}

/// The words of a text and where each is (in bytes): without what stands for data (`##name##`),
/// numbers and letters on their own.
pub fn words(text: &str) -> Vec<(usize, &str)> {
    let joins = |c: char| matches!(c, '\'' | '’' | '-');
    let mut out = Vec::new();
    let mut hidden = false;
    let mut at = 0;
    for piece in text.split_inclusive("##") {
        let (from, said) = (at, piece.trim_end_matches("##"));
        at += piece.len();
        if hidden {
            hidden = !piece.ends_with("##");
            continue;
        }
        hidden = piece.ends_with("##");
        let mut start: Option<usize> = None;
        for (k, c) in said.char_indices().chain([(said.len(), ' ')]) {
            if c.is_alphanumeric() || joins(c) {
                start = start.or(Some(k));
            } else if let Some(s) = start.take() {
                let word = &said[s..k];
                let trimmed = word.trim_start_matches(joins);
                let s = s + word.len() - trimmed.len();
                let word = trimmed.trim_end_matches(joins);
                if word.chars().count() > 1 && word.chars().all(|c| c.is_alphabetic() || joins(c)) {
                    out.push((from + s, word));
                }
            }
        }
    }
    out
}

/// The dictionaries of this computer: each one's name and its list of words.
pub fn installed() -> Vec<(String, PathBuf)> {
    if crate::platform::WEB {
        return Vec::new();
    }
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let mut places: Vec<PathBuf> = Vec::new();
    if let Some(home) = var("HOME") {
        places.extend([home.join(".local/share/hunspell"), home.join("Library/Spelling"), home.join(".nix-profile/share/hunspell")]);
    }
    if let Some(all) = std::env::var_os("XDG_DATA_DIRS") {
        places.extend(std::env::split_paths(&all).map(|p| p.join("hunspell")));
    }
    for p in [
        "/usr/share/hunspell",
        "/usr/local/share/hunspell",
        "/usr/share/myspell/dicts",
        "/run/current-system/sw/share/hunspell",
        "/opt/homebrew/share/hunspell",
        "/Library/Spelling",
    ] {
        places.push(p.into());
    }
    // An office suite brings its own, a folder for each language.
    for office in [
        var("ProgramFiles").map(|p| p.join("LibreOffice/share/extensions")),
        Some("/usr/lib/libreoffice/share/extensions".into()),
        Some("/opt/libreoffice/share/extensions".into()),
        Some("/Applications/LibreOffice.app/Contents/Resources/extensions".into()),
    ]
    .into_iter()
    .flatten()
    {
        places.extend(std::fs::read_dir(office).into_iter().flatten().flatten().map(|e| e.path()));
    }
    let mut out: Vec<(String, PathBuf)> = Vec::new();
    for place in places {
        let mut here: Vec<PathBuf> = std::fs::read_dir(place).into_iter().flatten().flatten().map(|e| e.path()).collect();
        here.sort();
        for dic in here {
            let name = dic.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let hyphens = name.starts_with("hyph") || name.starts_with("th_");
            if dic.extension().is_some_and(|e| e == "dic")
                && !hyphens
                && dic.with_extension("aff").is_file()
                && !out.iter().any(|(n, _)| *n == name)
            {
                out.push((name, dic));
            }
        }
    }
    out
}

fn condition(text: &str) -> Vec<Spot> {
    let mut out = Vec::new();
    let mut letters = text.chars();
    while let Some(c) = letters.next() {
        out.push(match c {
            '.' => Spot::Any,
            '[' => {
                let mut list: Vec<char> = letters.by_ref().take_while(|c| *c != ']').collect();
                if list.first() == Some(&'^') {
                    list.remove(0);
                    Spot::NotAmong(list)
                } else {
                    Spot::Among(list)
                }
            }
            c => Spot::One(c),
        });
    }
    // Anything at all asks for nothing.
    if matches!(out.as_slice(), [Spot::Any]) {
        out.clear();
    }
    out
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A small invented rules file: the flags, a replacement, one beginning and two endings.
    const AFF: &str = "SET UTF-8\nTRY esianrtolé\nFLAG long\nNEEDAFFIX ()\nFORBIDDENWORD {}\nREP 1\nREP ^Ca$ Ça\n\
        PFX L' Y 1\nPFX L' 0 l' [aeiou]\nSFX S. Y 2\nSFX S. 0 0 .\nSFX S. 0 s [^sxz]\nSFX V. Y 1\nSFX V. er ons/S. [^g]er\n";
    /// The invented word list that goes with it.
    const DIC: &str = "6\natelier/S.()L'\nbois\nscier/V.\nfaux{}/{}\nélan/S.\nParis\n";

    fn small() -> Speller {
        Speller::parse(AFF.as_bytes(), DIC.as_bytes()).unwrap()
    }

    #[test]
    fn words_are_known_with_their_endings() {
        let s = small();
        for right in
            ["atelier", "ateliers", "l'atelier", "l’atelier", "L'atelier", "BOIS", "Bois", "scions", "Paris", "PARIS", "bois-ateliers"]
        {
            assert!(s.knows(right), "{right}");
        }
        for wrong in ["attelier", "boiss", "scieons", "faux", "paris", "l'attelier"] {
            assert!(!s.knows(wrong), "{wrong}");
        }
        assert_eq!(s.proposals("ateleir"), ["atelier"]);
        assert_eq!(s.proposals("Elan"), ["Élan"]);
        assert_eq!(s.proposals("BIOS"), ["BOIS"]);
        assert!(s.proposals("zzzz").is_empty());
    }

    #[test]
    fn the_words_of_a_text_are_found() {
        let said: Vec<&str> = words("L'atelier d'Anne, ##nom## 12 mm M8 'bois'\nà a ## rien").iter().map(|w| w.1).collect();
        assert_eq!(said, ["L'atelier", "d'Anne", "mm", "bois"]);
        let text = "été ##x## neige";
        for (at, w) in words(text) {
            assert_eq!(&text[at..at + w.len()], w);
        }
        assert!(words("").is_empty());
    }

    #[test]
    fn what_is_no_dictionary_is_refused() {
        assert!(Speller::parse(b"", b"").is_err());
        assert!(Speller::parse(b"SET KOI8-R", b"2\na\nb").is_err());
        assert!(Speller::open(Path::new("/nowhere/at/all.dic")).is_err());
        for odd in ["SFX", "SFX a", "SFX a Y 1\nSFX a 0", "FLAG long\nSFX a", "AF 1\nAF", "PFX \u{e9}\u{e9} Y", "SFX a Y 1\nSFX a 0 b [^"] {
            let _ = Speller::parse(odd.as_bytes(), "2\na/\nb/99\n/x\n".as_bytes()).map(|s| s.knows("ab"));
        }
    }

    /// With a real dictionary of this computer: `cargo test real_dictionary -- --ignored --nocapture`
    #[test]
    #[ignore = "reads local files: the spelling dictionaries installed on this computer"]
    fn real_dictionary() {
        for (name, dic) in installed() {
            let began = std::time::Instant::now();
            let s = Speller::open(&dic).unwrap();
            println!("{name}: {} words, {:?}", s.words.len(), began.elapsed());
            for w in [
                "l'atelier",
                "chevaux",
                "fabriquons",
                "Bienvenue",
                "qu'elles",
                "aujourd'hui",
                "workshop",
                "boards",
                "doesn't",
                "bienvenu",
                "attelier",
                "chéval",
                "maison",
                "recieve",
            ] {
                let began = std::time::Instant::now();
                let p = if s.knows(w) { vec![] } else { s.proposals(w) };
                println!("  {w} {} {p:?} {:?}", s.knows(w), began.elapsed());
            }
        }
    }
}
