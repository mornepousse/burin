//! A single-line font read and ready to write with.

use super::{accents, catalogue::OTHER_LETTERS, read};
use crate::geometry::geom::P;
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};

/// Where a font that has both a long s and a round one keeps the long one (convert.py puts it there).
pub(super) const LONG_S: char = '\u{e000}';

/// A font's drawing as the program carries it: a Hershey font's text, or packed strokes.
pub(super) enum Drawing {
    Jhf(&'static str),
    Packed(&'static [u8]),
}

impl Drawing {
    /// The font, read the first time and kept.
    pub(super) fn read(&self) -> &'static StrokeFont {
        static READ: OnceLock<Mutex<HashMap<usize, &'static StrokeFont>>> = OnceLock::new();
        let key = match self {
            Drawing::Jhf(text) => text.as_ptr() as usize,
            Drawing::Packed(bytes) => bytes.as_ptr() as usize,
        };
        let mut fonts = READ.get_or_init(Default::default).lock().unwrap_or_else(PoisonError::into_inner);
        fonts.entry(key).or_insert_with(|| {
            let mut font = match self {
                Drawing::Jhf(text) => read::jhf(text),
                Drawing::Packed(bytes) => read::packed(bytes),
            };
            accents::complete(&mut font);
            Box::leak(Box::new(font))
        })
    }
}

/// A single-line letter: its left and right edges, and its strokes, in the font's units with y going up.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct StrokeLetter {
    left: f64,
    right: f64,
    strokes: Vec<Vec<P>>,
}

impl StrokeLetter {
    pub(super) fn new(left: f64, right: f64, strokes: Vec<Vec<P>>) -> StrokeLetter {
        StrokeLetter { left, right, strokes }
    }

    pub(super) fn left(&self) -> f64 {
        self.left
    }

    pub(super) fn right(&self) -> f64 {
        self.right
    }

    /// How far on the next letter starts.
    pub(super) fn width(&self) -> f64 {
        self.right - self.left
    }

    pub(super) fn strokes(&self) -> &[Vec<P>] {
        &self.strokes
    }

    /// The letter with every point moved by `place`, its edges too.
    pub(super) fn moved(&self, place: impl Fn(P) -> P) -> StrokeLetter {
        let strokes = self.strokes.iter().map(|s| s.iter().map(|p| place(*p)).collect()).collect();
        StrokeLetter { left: place([self.left, 0.0])[0], right: place([self.right, 0.0])[0], strokes }
    }
}

/// A font's letters, its baseline and the top of its capitals, in units of its own.
#[derive(Clone, Debug)]
pub(super) struct StrokeFont {
    letters: HashMap<char, StrokeLetter>,
    base: f64,
    top: f64,
}

impl StrokeFont {
    pub(super) fn new(letters: HashMap<char, StrokeLetter>, base: f64, top: f64) -> StrokeFont {
        StrokeFont { letters, base, top }
    }

    /// The baseline.
    pub(super) fn base(&self) -> f64 {
        self.base
    }

    /// The height of a capital.
    pub(super) fn capital(&self) -> f64 {
        (self.top - self.base).max(1.0)
    }

    /// A letter the font has, or one built from those it has.
    pub(super) fn own(&self, ch: char) -> Option<&StrokeLetter> {
        self.letters.get(&ch)
    }

    /// Adds a letter unless the font has it.
    pub(super) fn add(&mut self, ch: char, letter: StrokeLetter) {
        self.letters.entry(ch).or_insert(letter);
    }

    /// The letters of a line as the font writes them: one with a long s has it inside words, and
    /// its round one at their ends.
    pub(super) fn as_written(&self, line: &str) -> Vec<char> {
        let mut letters: Vec<char> = line.chars().collect();
        if self.own(LONG_S).is_some() {
            for i in 1..letters.len() {
                if letters[i - 1] == 's' && letters[i].is_alphabetic() {
                    letters[i - 1] = LONG_S;
                }
            }
        }
        letters
    }

    /// The letter to write `ch` with: the font's, else a plain one from the font that has the most
    /// letters, else a question mark.
    pub(super) fn letter(&self, ch: char) -> Option<Cow<'_, StrokeLetter>> {
        if let Some(letter) = self.own(ch) {
            return Some(Cow::Borrowed(letter));
        }
        let other = OTHER_LETTERS.read();
        if let Some(letter) = other.own(ch) {
            let k = self.capital() / other.capital();
            return Some(Cow::Owned(letter.moved(|p| [p[0] * k, (p[1] - other.base) * k + self.base])));
        }
        self.own('?').map(Cow::Borrowed)
    }
}
