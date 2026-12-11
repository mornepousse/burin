//! Code 128: the signs of a keyboard, digits two by two where that is shorter.

use super::{CodeError, CodeKind};

/// The widths of each sign's three bars and three gaps, in turn, the bar first.
pub(in crate::cam::codes) const PATTERNS: [&[u8; 6]; 106] = [
    b"212222", b"222122", b"222221", b"121223", b"121322", b"131222", b"122213", b"122312", b"132212", b"221213", b"221312", b"231212",
    b"112232", b"122132", b"122231", b"113222", b"123122", b"123221", b"223211", b"221132", b"221231", b"213212", b"223112", b"312131",
    b"311222", b"321122", b"321221", b"312212", b"322112", b"322211", b"212123", b"212321", b"232121", b"111323", b"131123", b"131321",
    b"112313", b"132113", b"132311", b"211313", b"231113", b"231311", b"112133", b"112331", b"132131", b"113123", b"113321", b"133121",
    b"313121", b"211331", b"231131", b"213113", b"213311", b"213131", b"311123", b"311321", b"331121", b"312113", b"312311", b"332111",
    b"314111", b"221411", b"431111", b"111224", b"111422", b"121124", b"121421", b"141122", b"141221", b"112214", b"112412", b"122114",
    b"122411", b"142112", b"142211", b"241211", b"221114", b"413111", b"241112", b"134111", b"111242", b"121142", b"121241", b"114212",
    b"124112", b"124211", b"411212", b"421112", b"421211", b"212141", b"214121", b"412121", b"111143", b"111341", b"131141", b"114113",
    b"114311", b"411113", b"411311", b"113141", b"114131", b"311141", b"411131", b"211412", b"211214", b"211232",
];
/// The sign that ends the code.
const STOP: &[u8; 7] = b"2331112";
/// The sign that starts in set A, B or C.
const STARTS: [u8; 3] = [103, 104, 105];
/// The sign that changes to set A, B or C.
const CHANGES: [u8; 3] = [101, 100, 99];
/// The sets, the one that reads as ordinary text first: it is taken when none is shorter.
const SETS: [usize; 3] = [1, 0, 2];

pub(in crate::cam::codes) fn widths(text: &str) -> Result<Vec<u8>, CodeError> {
    let signs = signs(text)?;
    let check = signs.iter().enumerate().map(|(k, s)| k.max(1) * *s as usize).sum::<usize>() % STARTS[0] as usize;
    let all = signs.iter().map(|s| *s as usize).chain([check]);
    Ok(all.flat_map(|s| *PATTERNS[s]).chain(*STOP).map(|w| w - b'0').collect())
}

/// The signs for the text, the starting one first: the fewest that write it.
fn signs(text: &str) -> Result<Vec<u8>, CodeError> {
    if let Some(c) = text.chars().find(|c| !c.is_ascii()) {
        return Err(CodeError::Character(CodeKind::Code128, c));
    }
    let text = text.as_bytes();
    let left = signs_left(text);
    let nearest = |at: usize, now: Option<usize>| {
        let cost = |set: &usize| left[at][*set].saturating_add(usize::from(now.is_some_and(|n| n != *set)));
        now.into_iter().chain(SETS).min_by_key(cost).unwrap_or(SETS[0])
    };
    let mut set = nearest(0, None);
    let mut out = vec![STARTS[set]];
    let mut at = 0;
    while at < text.len() {
        let to = nearest(at, Some(set));
        if to != set {
            out.push(CHANGES[to]);
            set = to;
        }
        let Some((sign, taken)) = sign_in(set, &text[at..]) else { break };
        out.push(sign);
        at += taken;
    }
    Ok(out)
}

/// How many signs it takes to write the text from each place on, when the next one is in set A, B
/// or C: `usize::MAX` when that set can't write it.
fn signs_left(text: &[u8]) -> Vec<[usize; 3]> {
    let mut left = vec![[usize::MAX; 3]; text.len()];
    left.push([0; 3]);
    for at in (0..text.len()).rev() {
        for set in SETS {
            if let Some((_, taken)) = sign_in(set, &text[at..]) {
                let after = left[at + taken];
                let cheapest = SETS.iter().map(|s| after[*s].saturating_add(usize::from(*s != set))).min();
                left[at][set] = cheapest.unwrap_or(usize::MAX).saturating_add(1);
            }
        }
    }
    left
}

/// The sign that starts this text in set A, B or C, and how many characters it writes.
fn sign_in(set: usize, text: &[u8]) -> Option<(u8, usize)> {
    match (set, text) {
        // Capitals, digits and the control characters.
        (0, [c @ 0..=31, ..]) => Some((c + 64, 1)),
        (0, [c @ 32..=95, ..]) => Some((c - 32, 1)),
        (1, [c @ 32..=127, ..]) => Some((c - 32, 1)),
        (2, [a @ b'0'..=b'9', b @ b'0'..=b'9', ..]) => Some(((a - b'0') * 10 + b - b'0', 2)),
        _ => None,
    }
}
