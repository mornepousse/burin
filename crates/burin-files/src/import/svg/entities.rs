//! The entities a drawing declares at its top (`<!ENTITY ns_svg "http://…">`), checked before it
//! is read. Drawing programs declare short names for their namespaces; a file made to fill the
//! memory declares entities made of other entities, or uses one a great many times. Only plain
//! ones are let through, and only as long as all their uses together stay small. The others are
//! dropped, with their uses, and the rest of the drawing is read.

use burin_base::i18n::tr;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::ops::Range;

/// How many bytes the entities of a drawing may add to it when they are written out, all their
/// uses together. Namespace names add a few hundred.
const GROWTH_ALLOWANCE: usize = 1_000_000;

/// How a DOCTYPE goes on: it ends, so many bytes from its start, or its internal subset begins there.
enum Doctype {
    Ends(usize),
    Subset(usize),
}

/// What an internal subset holds, each part from where it starts to where it ends in the subset.
struct Subset<'a> {
    /// Declarations, each from its `<!` to its `>`.
    declarations: Vec<(Range<usize>, &'a str)>,
    /// What is neither a declaration, a comment nor a processing instruction: a parameter entity's
    /// use or something else.
    others: Vec<Range<usize>>,
    /// How far the subset went, up to its `]`.
    used: usize,
}

/// The drawing's text as it is read: entities that hold markup, other entities or `%`, and
/// parameter entities, dropped with their uses and whatever else a subset holds besides
/// declarations, comments and processing instructions. Refused when the entities kept would add more
/// than `GROWTH_ALLOWANCE` bytes in all. Each part of the text is gone through once.
pub(super) fn check(text: &str) -> Result<Cow<'_, str>, String> {
    let mut kept: Vec<(&str, &str)> = Vec::new();
    let mut dropped_names: HashSet<&str> = HashSet::new();
    let mut dropped: Vec<Range<usize>> = Vec::new();
    let mut from = 0;
    while let Some(at) = text.get(from..).and_then(|t| t.find("<!DOCTYPE")).map(|found| from + found) {
        let rest = text.get(at..).unwrap_or("");
        from = at
            + match doctype(rest) {
                Doctype::Ends(end) => end,
                Doctype::Subset(start) => {
                    let subset = subset(rest.get(start..).unwrap_or(""));
                    let shift = |r: &Range<usize>| at + start + r.start..at + start + r.end;
                    for (range, declaration) in &subset.declarations {
                        let Some(rest) = declaration.strip_prefix("<!ENTITY") else { continue };
                        match entity(rest) {
                            Some(found) => kept.push(found),
                            None => {
                                dropped.push(shift(range));
                                dropped_names.extend(entity_name(rest));
                            }
                        }
                    }
                    dropped.extend(subset.others.iter().map(shift));
                    start + subset.used
                }
            }
            .max(1);
    }
    if kept.is_empty() && dropped.is_empty() {
        return Ok(Cow::Borrowed(text));
    }
    for (name, _) in &kept {
        dropped_names.remove(name);
    }
    dropped.sort_unstable_by_key(|r| r.start);
    let text = if dropped.is_empty() { Cow::Borrowed(text) } else { Cow::Owned(without(text, &dropped, &dropped_names)) };
    let uses = uses_by_name(&text);
    let added =
        kept.iter().fold(0usize, |sum, (name, value)| sum.saturating_add(uses.get(name).copied().unwrap_or(0).saturating_mul(value.len())));
    if added > GROWTH_ALLOWANCE {
        return Err(refused());
    }
    Ok(text)
}

fn refused() -> String {
    tr("This SVG file can't be read: it is made to grow far past its own size when read.").into()
}

/// The text with the `ranges` (in order of where they start, apart) taken out, and the uses (`&name;`) of the `names`.
fn without(text: &str, ranges: &[Range<usize>], names: &HashSet<&str>) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut from = 0;
    for range in ranges {
        kept.push_str(text.get(from..range.start).unwrap_or(""));
        from = range.end.max(from);
    }
    kept.push_str(text.get(from..).unwrap_or(""));
    if names.is_empty() {
        return kept;
    }
    let mut out = String::with_capacity(kept.len());
    let mut from = 0;
    for (at, name) in uses(&kept) {
        if names.contains(name) {
            out.push_str(kept.get(from..at).unwrap_or(""));
            from = at + name.len() + 2;
        }
    }
    out.push_str(kept.get(from..).unwrap_or(""));
    out
}

/// Where the DOCTYPE starting `text` ends, or where its internal subset (after `[`) begins.
fn doctype(text: &str) -> Doctype {
    let mut quote = None;
    for (i, c) in text.char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '>') => return Doctype::Ends(i + 1),
            (None, '[') => return Doctype::Subset(i + 1),
            _ => {}
        }
    }
    Doctype::Ends(text.len())
}

/// The parts of an internal subset, up to the `]` that ends it. Comments and processing
/// instructions are passed over.
fn subset(text: &str) -> Subset<'_> {
    let mut found = Subset { declarations: Vec::new(), others: Vec::new(), used: text.len() };
    let mut rest = text;
    loop {
        rest = rest.trim_start();
        let at = text.len() - rest.len();
        if rest.is_empty() || rest.starts_with(']') {
            found.used = at;
            return found;
        }
        let end = if rest.starts_with("<!--") {
            rest.find("-->").map(|e| e + 3)
        } else if rest.starts_with("<?") {
            rest.find("?>").map(|e| e + 2)
        } else if rest.starts_with("<!") {
            let end = declaration_end(rest);
            found.declarations.extend(end.and_then(|e| Some((at..at + e, rest.get(..e)?))));
            end
        } else {
            // A parameter entity's use, or something else: passed over up to the next mark.
            let end = rest.get(1..).and_then(|r| r.find(['<', ']'])).map(|e| e + 1);
            found.others.push(at..at + end.unwrap_or(rest.len()));
            end
        };
        let Some(next) = end.and_then(|e| rest.get(e..)) else { return found };
        rest = next;
    }
}

/// Where a declaration ends, just after its `>`, quotes taken into account.
fn declaration_end(text: &str) -> Option<usize> {
    let mut quote = None;
    for (i, c) in text.char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '>') => return Some(i + 1),
            _ => {}
        }
    }
    None
}

/// The name and the value of an entity declared by `rest` (what follows `<!ENTITY`). None for a
/// parameter entity, or a value holding markup or another entity. One given by an outside file
/// has no value here: nothing is read from outside.
fn entity(rest: &str) -> Option<(&str, &str)> {
    let rest = rest.trim_start();
    if rest.starts_with('%') {
        return None;
    }
    let name_end = rest.find(char::is_whitespace)?;
    let (name, rest) = rest.split_at(name_end);
    let rest = rest.trim_start();
    let Some(quote) = rest.chars().next().filter(|c| matches!(c, '"' | '\'')) else { return Some((name, "")) };
    let value = rest.get(1..)?;
    let value = value.get(..value.find(quote)?)?;
    (!value.contains(['&', '<', '%'])).then_some((name, value))
}

/// The name of an entity declared by `rest` (what follows `<!ENTITY`), a parameter entity's too.
fn entity_name(rest: &str) -> Option<&str> {
    let rest = rest.trim_start();
    let rest = rest.strip_prefix('%').map_or(rest, str::trim_start);
    rest.split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '>')).next().filter(|n| !n.is_empty())
}

/// How many times each name is used as `&name;` in the text.
fn uses_by_name(text: &str) -> HashMap<&str, usize> {
    let mut count = HashMap::new();
    for (_, name) in uses(text) {
        *count.entry(name).or_insert(0) += 1;
    }
    count
}

/// Each use of an entity (`&name;`) in the text: where its `&` is, and the name.
fn uses(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.match_indices('&').filter_map(|(at, _)| {
        let after = text.get(at + 1..)?;
        let end = after.find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | ':')))?;
        let name = after.get(..end).filter(|n| !n.is_empty())?;
        after.get(end..).is_some_and(|r| r.starts_with(';')).then_some((at, name))
    })
}
