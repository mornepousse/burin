//! Checking the spelling of a text against a dictionary kept on the computer, in the two files
//! most programs share: a list of words (.dic) and the endings and beginnings they take (.aff).

pub use installed::installed;
pub use speller::Speller;

mod affix;
mod flags;
mod installed;
mod speller;

type Flag = u32;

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

#[cfg(test)]
mod tests;
