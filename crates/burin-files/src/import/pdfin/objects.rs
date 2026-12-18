//! A PDF's objects: found in the file, unpacked, and what their dictionaries say.

use super::commands::is_delimiter;
use super::find;
use super::streams::stream_data;
use crate::import::budget_local::Budget;
use std::collections::HashMap;

/// Objects read in at most.
const MOST_OBJECTS: usize = 200_000;

/// A PDF object: its dictionary's text (or the whole object's text), and where its stream lies.
#[derive(Clone)]
pub(super) struct Object {
    pub(super) text: Vec<u8>,
    pub(super) stream: Option<(usize, usize)>,
}

/// Every "n g obj ... endobj" in the file; later copies (updates) replace earlier ones.
pub(super) fn objects_of(bytes: &[u8]) -> HashMap<u32, Object> {
    let mut objects: HashMap<u32, Object> = HashMap::new();
    let mut i = 0;
    while let Some(at) = find(bytes, b" obj", i) {
        i = at + 4;
        if objects.len() >= MOST_OBJECTS {
            break;
        }
        let Some((num, _)) = number_pair_before(bytes, at) else { continue };
        let body_start = at + 4;
        let end = find(bytes, b"endobj", body_start).unwrap_or(bytes.len());
        // Looked for within the object only: an object with no stream doesn't send the search
        // on to the end of the file each time.
        let within = &bytes[..end];
        let stream = find(within, b"stream", body_start).filter(|s| !bytes[..*s].ends_with(b"end")).map(|s| {
            let mut from = s + 6;
            if bytes.get(from) == Some(&b'\r') {
                from += 1;
            }
            if bytes.get(from) == Some(&b'\n') {
                from += 1;
            }
            let to = find(within, b"endstream", from).unwrap_or(end);
            (from, to)
        });
        let text_end = stream.map_or(end, |(from, _)| from);
        objects.insert(num, Object { text: bytes[body_start..text_end].to_vec(), stream });
        i = end;
    }
    objects
}

/// Adds the objects packed in object streams. Each takes its place after the one before, as the
/// packs are written: objects said to lie over one another are not copied again and again.
pub(super) fn unpack_object_streams(bytes: &[u8], objects: &mut HashMap<u32, Object>, budget: &mut Budget) {
    let mut packs: Vec<Object> = objects.values().filter(|o| has_name(&o.text, b"/Type", b"/ObjStm")).cloned().collect();
    // The last written first: an object changed since is in a later one.
    packs.sort_by_key(|o| std::cmp::Reverse(o.stream));
    for o in packs {
        let Some(data) = stream_data(bytes, &o, budget) else { continue };
        let count = dict_number(&o.text, b"/N").unwrap_or(0.0) as usize;
        let first = dict_number(&o.text, b"/First").unwrap_or(0.0) as usize;
        let head = String::from_utf8_lossy(data.get(..first.min(data.len())).unwrap_or(&[])).to_string();
        let nums: Vec<usize> = head.split_whitespace().filter_map(|t| t.parse().ok()).collect();
        let mut taken_to = 0;
        for k in 0..count.min(nums.len() / 2) {
            if objects.len() >= MOST_OBJECTS {
                return;
            }
            let (num, off) = (nums[2 * k] as u32, nums[2 * k + 1]);
            let next = if 2 * k + 3 < nums.len() { nums[2 * k + 3] } else { data.len().saturating_sub(first) };
            if off < taken_to {
                continue;
            }
            if let Some(text) = data.get(first.saturating_add(off)..first.saturating_add(next).min(data.len())) {
                taken_to = next;
                objects.entry(num).or_insert_with(|| Object { text: text.to_vec(), stream: None });
            }
        }
    }
}

/// The object number and generation written just before `at` (" obj").
fn number_pair_before(bytes: &[u8], at: usize) -> Option<(u32, u32)> {
    let from = at.saturating_sub(24);
    // Leniently: the bytes before may be the file's binary marker line.
    let text = String::from_utf8_lossy(&bytes[from..at]).to_string();
    let mut it = text.split_whitespace().rev();
    let generation: u32 = it.next()?.parse().ok()?;
    let num: u32 = it.next()?.trim_start_matches(|c: char| !c.is_ascii_digit()).parse().ok()?;
    Some((num, generation))
}

pub(super) fn has_name(text: &[u8], key: &[u8], value: &[u8]) -> bool {
    let mut i = 0;
    while let Some(at) = find(text, key, i) {
        i = at + key.len();
        let rest = &text[i..];
        let rest = &rest[rest.iter().take_while(|c| c.is_ascii_whitespace()).count()..];
        if rest.starts_with(value) && rest.get(value.len()).is_none_or(|c| !c.is_ascii_alphanumeric()) {
            return true;
        }
    }
    false
}

pub(super) fn dict_number(text: &[u8], key: &[u8]) -> Option<f64> {
    let rest = String::from_utf8_lossy(after_key(text, key)?).to_string();
    rest.split(|c: char| c.is_whitespace() || c == '/' || c == '>').find(|t| !t.is_empty())?.parse().ok()
}

pub(super) fn dict_array(objects: &HashMap<u32, Object>, text: &[u8], key: &[u8]) -> Option<Vec<f64>> {
    let rest = after_key(text, key)?;
    // Written in place, or an object of its own.
    let rest = dict_ref(text, key).and_then(|r| objects.get(&r)).map_or(rest, |o| &o.text[..]);
    let rest = &rest[rest.iter().take_while(|c| c.is_ascii_whitespace()).count()..];
    if !rest.starts_with(b"[") {
        return None;
    }
    let end = rest.iter().position(|c| *c == b']')?;
    let inner = String::from_utf8_lossy(&rest[1..end]).to_string();
    Some(inner.split_whitespace().filter_map(|t| t.parse().ok()).collect())
}

/// One reference after a key, or every reference in the array after it.
pub(super) fn dict_refs(text: &[u8], key: &[u8]) -> Vec<u32> {
    let Some(rest) = after_key(text, key) else { return Vec::new() };
    let rest = &rest[rest.iter().take_while(|c| c.is_ascii_whitespace()).count()..];
    if rest.starts_with(b"[") {
        let end = rest.iter().position(|c| *c == b']').unwrap_or(rest.len());
        refs_in(&rest[..end])
    } else {
        dict_ref(text, key).into_iter().collect()
    }
}

/// A dictionary given after `key`, written in place (<< >>) or held by reference.
pub(super) fn resolve_dict(objects: &HashMap<u32, Object>, text: &[u8], key: &[u8]) -> Option<Vec<u8>> {
    let rest = after_key(text, key)?;
    let rest = &rest[rest.iter().take_while(|c| c.is_ascii_whitespace()).count()..];
    if rest.starts_with(b"<<") {
        // Up to the matching >>.
        let mut depth = 0;
        let mut k = 0;
        while k + 1 < rest.len() {
            if &rest[k..k + 2] == b"<<" {
                depth += 1;
                k += 2;
                continue;
            }
            if &rest[k..k + 2] == b">>" {
                depth -= 1;
                k += 2;
                if depth == 0 {
                    return Some(rest[..k].to_vec());
                }
                continue;
            }
            k += 1;
        }
        Some(rest.to_vec())
    } else {
        let r = dict_ref(text, key)?;
        objects.get(&r).map(|o| o.text.clone())
    }
}

/// What follows `key` in a dictionary's text, up to the next key or the end.
pub(super) fn after_key<'a>(text: &'a [u8], key: &[u8]) -> Option<&'a [u8]> {
    let mut i = 0;
    while let Some(at) = find(text, key, i) {
        let end = at + key.len();
        i = end;
        // The whole key, not the start of a longer one.
        if text.get(end).is_some_and(|c| c.is_ascii_alphanumeric()) {
            continue;
        }
        return Some(&text[end..]);
    }
    None
}

/// The object a key refers to ("n 0 R").
pub(super) fn dict_ref(text: &[u8], key: &[u8]) -> Option<u32> {
    let rest = after_key(text, key)?;
    let s = String::from_utf8_lossy(&rest[..rest.len().min(40)]).to_string();
    let mut it = s.split_whitespace();
    let num: u32 = it.next()?.parse().ok()?;
    let _generation: u32 = it.next()?.parse().ok()?;
    (it.next()?.starts_with('R')).then_some(num)
}

/// Every "n g R" in some text.
pub(super) fn refs_in(text: &[u8]) -> Vec<u32> {
    let s = String::from_utf8_lossy(text).replace(['[', ']'], " ");
    let t: Vec<&str> = s.split_whitespace().collect();
    (0..t.len().saturating_sub(2)).filter(|&k| t[k + 2] == "R").filter_map(|k| t[k].parse().ok()).collect()
}

/// Each name of a dictionary that refers to an object ("/Name n g R"), as first said: read once,
/// then looked up by name.
pub(super) fn named_refs(text: &[u8]) -> HashMap<Vec<u8>, u32> {
    let mut named = HashMap::new();
    for w in words_of(text).windows(4) {
        let [name, number, generation, r] = w else { continue };
        if !name.starts_with(b"/") || *r != b"R" || generation.is_empty() || !generation.iter().all(u8::is_ascii_digit) {
            continue;
        }
        if let Some(n) = std::str::from_utf8(number).ok().and_then(|s| s.parse().ok()) {
            named.entry(name.to_vec()).or_insert(n);
        }
    }
    named
}

/// The words of some text: names with their slash, other delimiters on their own.
fn words_of(text: &[u8]) -> Vec<&[u8]> {
    let mut words = Vec::new();
    let mut i = 0;
    while i < text.len() {
        if text[i].is_ascii_whitespace() {
            i += 1;
            continue;
        }
        let from = i;
        i += 1;
        if text[from] == b'/' || !is_delimiter(text[from]) {
            while i < text.len() && !is_delimiter(text[i]) {
                i += 1;
            }
        }
        words.push(&text[from..i]);
    }
    words
}
