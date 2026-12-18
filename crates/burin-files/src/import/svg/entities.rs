//! The entities a drawing declares at its top (`<!ENTITY ns_svg "http://…">`), checked before it
//! is read. Drawing programs declare short names for their namespaces; a file made to fill the
//! memory declares entities made of other entities, or uses one a great many times. Only plain
//! ones are let through, and only as long as all their uses together stay small.

use burin_base::i18n::tr;
use std::collections::HashMap;

/// How many bytes the entities of a drawing may add to it when they are written out, all their
/// uses together. Namespace names add a few hundred.
const GROWTH_ALLOWANCE: usize = 1_000_000;

/// How a DOCTYPE goes on: it ends, so many bytes from its start, or its internal subset begins there.
enum Doctype {
    Ends(usize),
    Subset(usize),
}

/// Refuses a drawing whose entities hold markup or other entities, or would add more than
/// `GROWTH_ALLOWANCE` bytes in all. Each part of the text is gone through once.
pub(super) fn check(text: &str) -> Result<(), String> {
    let mut declared: Vec<(&str, &str)> = Vec::new();
    let mut from = 0;
    while let Some(at) = text.get(from..).and_then(|t| t.find("<!DOCTYPE")).map(|found| from + found) {
        let rest = text.get(at..).unwrap_or("");
        from = at
            + match doctype(rest) {
                Doctype::Ends(end) => end,
                Doctype::Subset(start) => {
                    let (found, used) = declarations(rest.get(start..).unwrap_or(""));
                    for declaration in found {
                        if let Some(rest) = declaration.strip_prefix("<!ENTITY") {
                            declared.push(entity(rest).ok_or_else(refused)?);
                        }
                    }
                    start + used
                }
            }
            .max(1);
    }
    if declared.is_empty() {
        return Ok(());
    }
    let uses = uses_by_name(text);
    let added = declared
        .iter()
        .fold(0usize, |sum, (name, value)| sum.saturating_add(uses.get(name).copied().unwrap_or(0).saturating_mul(value.len())));
    if added > GROWTH_ALLOWANCE {
        return Err(refused());
    }
    Ok(())
}

fn refused() -> String {
    tr("This SVG file can't be read: it is made to grow far past its own size when read.").into()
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

/// The declarations of an internal subset, each from its `<!` to its `>`, up to the `]` that ends
/// the subset, and how far they went. Comments and processing instructions are passed over.
fn declarations(subset: &str) -> (Vec<&str>, usize) {
    let mut out = Vec::new();
    let mut rest = subset;
    loop {
        rest = rest.trim_start();
        if rest.is_empty() || rest.starts_with(']') {
            return (out, subset.len() - rest.len());
        }
        let end = if rest.starts_with("<!--") {
            rest.find("-->").map(|e| e + 3)
        } else if rest.starts_with("<?") {
            rest.find("?>").map(|e| e + 2)
        } else if rest.starts_with("<!") {
            let end = declaration_end(rest);
            out.extend(end.and_then(|e| rest.get(..e)));
            end
        } else {
            // A parameter entity's use, or something else: passed over up to the next mark.
            rest.get(1..).and_then(|r| r.find(['<', ']'])).map(|e| e + 1)
        };
        let Some(next) = end.and_then(|e| rest.get(e..)) else { return (out, subset.len()) };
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

/// How many times each name is used as `&name;` in the text.
fn uses_by_name(text: &str) -> HashMap<&str, usize> {
    let mut uses = HashMap::new();
    for (at, _) in text.match_indices('&') {
        let Some(after) = text.get(at + 1..) else { continue };
        let Some(end) = after.find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | ':'))) else { continue };
        let name = after.get(..end).filter(|n| !n.is_empty());
        if let Some(name) = name.filter(|_| after.get(end..).is_some_and(|r| r.starts_with(';'))) {
            *uses.entry(name).or_insert(0) += 1;
        }
    }
    uses
}
