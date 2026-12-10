//! The layers of a PDF that don't show.

use super::objects::{after_key, dict_refs, resolve_dict, Object};
use std::collections::{HashMap, HashSet};

/// The layers the document starts with hidden, by their object's number.
pub(super) fn hidden_layers(objects: &HashMap<u32, Object>, root: &[u8]) -> HashSet<u32> {
    let Some(layers) = resolve_dict(objects, root, b"/OCProperties") else { return HashSet::new() };
    let Some(shown) = resolve_dict(objects, &layers, b"/D") else { return HashSet::new() };
    if after_key(&shown, b"/BaseState").is_some_and(|rest| rest.trim_ascii_start().starts_with(b"/OFF")) {
        let on: HashSet<u32> = dict_refs(&shown, b"/ON").into_iter().collect();
        return dict_refs(&layers, b"/OCGs").into_iter().filter(|l| !on.contains(l)).collect();
    }
    dict_refs(&shown, b"/OFF").into_iter().collect()
}
