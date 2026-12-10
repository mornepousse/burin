//! A PDF's objects: found in the file, unpacked, and searched for the first page and what it draws.

use super::painter::Painter;
use super::streams::stream_data;
use super::{dedupe, find, Drawing};
use std::collections::HashMap;

/// Objects read in at most.
const MOST_OBJECTS: usize = 200_000;

/// A PDF object: its dictionary's text (or the whole object's text), and where its stream lies.
#[derive(Clone)]
pub(super) struct Object {
    pub(super) text: Vec<u8>,
    pub(super) stream: Option<(usize, usize)>,
}

pub(super) fn read_pdf(bytes: &[u8], scale: f64, sag: f64) -> Result<Drawing, String> {
    let mut objects = objects_of(bytes);
    unpack_object_streams(bytes, &mut objects);
    let pages = pages_of(&objects);
    let Some(&page) = pages.first() else {
        return Err(crate::i18n::tr("No page was found in this PDF file.").into());
    };
    let mut d = Drawing::default();
    if pages.len() > 1 {
        d.left_out.push(crate::i18n::tr("Only the first page was read.").into());
    }
    let media = media_box(&objects, page);
    let page_obj = objects[&page].clone();
    let content = page_content(bytes, &objects, &page_obj);
    let resources = resolve_dict(&objects, &page_obj.text, b"/Resources");
    let start = [scale, 0.0, 0.0, scale, -media[0] * scale, -media[1] * scale];
    let mut painter = Painter::new(start, sag);
    let mut forms = |name: &[u8], res: &[u8]| form_named(bytes, &objects, name, res);
    painter.resources = resources.unwrap_or_default();
    painter.run(&content, false, &mut forms);
    d.objects = dedupe(painter.objects);
    Ok(d)
}

/// Every "n g obj ... endobj" in the file; later copies (updates) replace earlier ones.
fn objects_of(bytes: &[u8]) -> HashMap<u32, Object> {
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
        let stream = find(bytes, b"stream", body_start).filter(|s| *s < end && !bytes[..*s].ends_with(b"end")).map(|s| {
            let mut from = s + 6;
            if bytes.get(from) == Some(&b'\r') {
                from += 1;
            }
            if bytes.get(from) == Some(&b'\n') {
                from += 1;
            }
            let to = find(bytes, b"endstream", from).filter(|e| *e <= end).unwrap_or(end);
            (from, to)
        });
        let text_end = stream.map_or(end, |(from, _)| from);
        objects.insert(num, Object { text: bytes[body_start..text_end].to_vec(), stream });
        i = end;
    }
    objects
}

/// Adds the objects packed in object streams.
fn unpack_object_streams(bytes: &[u8], objects: &mut HashMap<u32, Object>) {
    let packs: Vec<(u32, Object)> =
        objects.iter().filter(|(_, o)| has_name(&o.text, b"/Type", b"/ObjStm")).map(|(k, o)| (*k, o.clone())).collect();
    for (_, o) in packs {
        let Some(data) = stream_data(bytes, &o) else { continue };
        let count = dict_number(&o.text, b"/N").unwrap_or(0.0) as usize;
        let first = dict_number(&o.text, b"/First").unwrap_or(0.0) as usize;
        let head = String::from_utf8_lossy(data.get(..first.min(data.len())).unwrap_or(&[])).to_string();
        let nums: Vec<usize> = head.split_whitespace().filter_map(|t| t.parse().ok()).collect();
        for k in 0..count.min(nums.len() / 2) {
            let (num, off) = (nums[2 * k] as u32, nums[2 * k + 1]);
            let next = if 2 * k + 3 < nums.len() { nums[2 * k + 3] } else { data.len().saturating_sub(first) };
            if let Some(text) = data.get(first.saturating_add(off)..first.saturating_add(next).min(data.len())) {
                objects.entry(num).or_insert(Object { text: text.to_vec(), stream: None });
            }
        }
    }
}

/// The numbers of the objects that are pages, lowest first.
fn pages_of(objects: &HashMap<u32, Object>) -> Vec<u32> {
    let mut p: Vec<u32> = objects
        .iter()
        .filter(|(_, o)| has_name(&o.text, b"/Type", b"/Page") && !has_name(&o.text, b"/Type", b"/Pages"))
        .map(|(k, _)| *k)
        .collect();
    p.sort_unstable();
    p
}

/// The page's box: its own, or its parents'.
fn media_box(objects: &HashMap<u32, Object>, page: u32) -> [f64; 4] {
    let mut media = [0.0, 0.0, 612.0, 792.0];
    let mut at = Some(page);
    for _ in 0..16 {
        let Some(o) = at.and_then(|k| objects.get(&k)) else { break };
        if let Some(b) = dict_array(&o.text, b"/MediaBox") {
            if b.len() == 4 {
                media = [b[0], b[1], b[2], b[3]];
                break;
            }
        }
        at = dict_ref(&o.text, b"/Parent");
    }
    media
}

/// The page's contents: one stream or several, in order.
fn page_content(bytes: &[u8], objects: &HashMap<u32, Object>, page_obj: &Object) -> Vec<u8> {
    let mut content = Vec::new();
    for r in dict_refs(&page_obj.text, b"/Contents") {
        if let Some(o) = objects.get(&r) {
            // An array of streams held by reference.
            if o.stream.is_none() {
                for inner in refs_in(&o.text) {
                    if let Some(data) = objects.get(&inner).and_then(|o| stream_data(bytes, o)) {
                        content.extend_from_slice(&data);
                        content.push(b'\n');
                    }
                }
            } else if let Some(data) = stream_data(bytes, o) {
                content.extend_from_slice(&data);
                content.push(b'\n');
            }
        }
    }
    content
}

/// The form called `name` among the resources `res`: its content, its matrix and its own resources.
fn form_named(bytes: &[u8], objects: &HashMap<u32, Object>, name: &[u8], res: &[u8]) -> Option<(Vec<u8>, [f64; 6], Vec<u8>)> {
    let xobjects = resolve_dict(objects, res, b"/XObject")?;
    let r = dict_ref(&xobjects, name)?;
    let o = objects.get(&r)?;
    if !has_name(&o.text, b"/Subtype", b"/Form") {
        return None;
    }
    let m = dict_array(&o.text, b"/Matrix")
        .filter(|m| m.len() == 6)
        .map_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0], |m| [m[0], m[1], m[2], m[3], m[4], m[5]]);
    let res = resolve_dict(objects, &o.text, b"/Resources").unwrap_or_default();
    Some((stream_data(bytes, o)?, m, res))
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

fn has_name(text: &[u8], key: &[u8], value: &[u8]) -> bool {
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

fn dict_number(text: &[u8], key: &[u8]) -> Option<f64> {
    let rest = String::from_utf8_lossy(after_key(text, key)?).to_string();
    rest.split(|c: char| c.is_whitespace() || c == '/' || c == '>').find(|t| !t.is_empty())?.parse().ok()
}

fn dict_array(text: &[u8], key: &[u8]) -> Option<Vec<f64>> {
    let rest = after_key(text, key)?;
    let rest = &rest[rest.iter().take_while(|c| c.is_ascii_whitespace()).count()..];
    if !rest.starts_with(b"[") {
        return None;
    }
    let end = rest.iter().position(|c| *c == b']')?;
    let inner = String::from_utf8_lossy(&rest[1..end]).to_string();
    Some(inner.split_whitespace().filter_map(|t| t.parse().ok()).collect())
}

/// One reference after a key, or every reference in the array after it.
fn dict_refs(text: &[u8], key: &[u8]) -> Vec<u32> {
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
fn resolve_dict(objects: &HashMap<u32, Object>, text: &[u8], key: &[u8]) -> Option<Vec<u8>> {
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
fn dict_ref(text: &[u8], key: &[u8]) -> Option<u32> {
    let rest = after_key(text, key)?;
    let s = String::from_utf8_lossy(&rest[..rest.len().min(40)]).to_string();
    let mut it = s.split_whitespace();
    let num: u32 = it.next()?.parse().ok()?;
    let _generation: u32 = it.next()?.parse().ok()?;
    (it.next()?.starts_with('R')).then_some(num)
}

/// Every "n g R" in some text.
fn refs_in(text: &[u8]) -> Vec<u32> {
    let s = String::from_utf8_lossy(text).replace(['[', ']'], " ");
    let t: Vec<&str> = s.split_whitespace().collect();
    (0..t.len().saturating_sub(2)).filter(|&k| t[k + 2] == "R").filter_map(|k| t[k].parse().ok()).collect()
}
