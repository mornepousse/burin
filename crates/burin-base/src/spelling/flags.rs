//! The flags written after a word or an affix, in the three ways dictionaries write them.

use super::Flag;

/// How the flags after a word are written.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum FlagKind {
    Letter,
    Two,
    Number,
}

pub(super) struct Flags {
    pub(super) kind: FlagKind,
    /// Sets of flags, said by their number.
    pub(super) sets: Vec<Vec<Flag>>,
}

impl Flags {
    pub(super) fn plain(&self, text: &str) -> Vec<Flag> {
        match self.kind {
            FlagKind::Letter => text.chars().map(|c| c as Flag).collect(),
            FlagKind::Two => {
                let c: Vec<char> = text.chars().collect();
                c.as_chunks::<2>().0.iter().map(|p| ((p[0] as Flag) << 11) ^ p[1] as Flag).collect()
            }
            FlagKind::Number => text.split(',').filter_map(|n| n.trim().parse().ok()).collect(),
        }
    }

    pub(super) fn read(&self, text: &str) -> Vec<Flag> {
        if self.sets.is_empty() {
            return self.plain(text);
        }
        let set = text.parse::<usize>().ok().and_then(|n| self.sets.get(n.checked_sub(1)?));
        set.cloned().unwrap_or_else(|| self.plain(text))
    }
}
