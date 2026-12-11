//! A beginning or an ending some words take, and the condition a word must meet to take it.

use super::Flag;

/// One character of an affix's condition.
pub(super) enum Spot {
    Any,
    One(char),
    Among(Vec<char>),
    NotAmong(Vec<char>),
}

impl Spot {
    pub(super) fn takes(&self, c: char) -> bool {
        match self {
            Spot::Any => true,
            Spot::One(o) => *o == c,
            Spot::Among(l) => l.contains(&c),
            Spot::NotAmong(l) => !l.contains(&c),
        }
    }
}

/// A beginning or an ending some words take.
pub(super) struct Affix {
    pub(super) flag: Flag,
    /// What it takes the place of.
    pub(super) strip: String,
    pub(super) when: Vec<Spot>,
    /// It can go with one at the other end.
    pub(super) crosses: bool,
    /// The affixes the word so made takes in turn.
    pub(super) then: Vec<Flag>,
}

pub(super) fn condition(text: &str) -> Vec<Spot> {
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
