//! The groups of the tool list as paths: every group there is, and moving one into another.

use super::GROUP_SEPARATOR;
use crate::cam::toolpath::Tool;

/// Every group, with the groups holding them, sorted so each comes before what's inside it.
pub(crate) fn group_paths(empty: &[String], tools: &[Tool]) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for g in empty.iter().chain(tools.iter().map(|t| &t.group)).filter(|g| !g.is_empty()) {
        let mut at = 0;
        while let Some(k) = g[at..].find(GROUP_SEPARATOR) {
            all.push(g[..at + k].to_string());
            at += k + 1;
        }
        all.push(g.clone());
    }
    all.sort();
    all.dedup();
    all
}

/// Puts `group`, with everything inside it, into `into` (the top when empty). Refused into itself
/// or into a group inside it. Gives the group's new name.
pub(crate) fn move_group(groups: &mut Vec<String>, tools: &mut [Tool], group: &str, into: &str) -> Option<String> {
    let inside = |g: &str, of: &str| g == of || g.strip_prefix(of).is_some_and(|rest| rest.starts_with(GROUP_SEPARATOR));
    if inside(into, group) {
        return None;
    }
    let leaf = group.rsplit(GROUP_SEPARATOR).next().unwrap_or(group);
    let now = if into.is_empty() { leaf.to_string() } else { format!("{into}{GROUP_SEPARATOR}{leaf}") };
    if now == group {
        return None;
    }
    let rename = |g: &mut String| {
        if inside(g, group) {
            *g = format!("{now}{}", &g[group.len()..]);
        }
    };
    // Groups that only held others keep existing through what's inside them; empty ones are listed.
    for g in groups.iter_mut() {
        rename(g);
    }
    if !groups.iter().any(|g| inside(g, &now)) {
        groups.push(now.clone());
    }
    for t in tools.iter_mut() {
        rename(&mut t.group);
    }
    groups.sort();
    groups.dedup();
    Some(now)
}
