//! The toolpaths a project saved, moves included.

use super::bytes::{f64_at, u32_at};
use super::moves::{read_moves, Stored};
use super::saved_options::{read_options, SavedOptions};
use super::saved_tool::{read_tool, SavedTool};
use super::settings::{read_settings, Setting};
use burin_cam::arcs::Step;

/// How far, in bytes, settings that are not right after their group are looked for on each side
/// of their head.
const SETTINGS_REACH: usize = 40_000;

/// A toolpath as the project saved it, moves included.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedToolpath {
    pub name: String,
    /// "Profile Inside", "Drill", "Pocket" and so on.
    pub kind: String,
    pub tool: Option<SavedTool>,
    pub start_depth: f64,
    pub cut_depth: f64,
    pub allowance: f64,
    pub dwell: f64,
    /// The depth of each pass when the file lists them; empty otherwise.
    pub passes: Vec<f64>,
    pub options: SavedOptions,
    /// Which shapes it was made from.
    pub sources: Vec<[u8; 16]>,
    /// Each move's end, and whether it is a fast one. The first is the home position.
    pub moves: Vec<([f64; 3], bool)>,
    /// The same path with its curves as the true arcs the file records.
    pub steps: Vec<Step>,
    /// How high it travels and how close to the material it comes down fast.
    pub safe_z: f64,
    pub plunge_gap: f64,
    pub home: [f64; 3],
    /// The toolpath's own notes: its `ToolpathNotes` setting, text (type 3), empty when there
    /// are none.
    pub notes: String,
}

/// One group of stored moves found in the stream.
struct Group {
    start: usize,
    sources: Vec<[u8; 16]>,
    stored: Stored,
    end: usize,
}

/// A project's toolpath stream: its groups of moves, where each toolpath's settings start (its
/// `ToolpathType`), and which settings go with each group and whether they follow it.
struct Stream<'a> {
    d: &'a [u8],
    groups: Vec<Group>,
    heads: Vec<usize>,
    owner: Vec<Option<usize>>,
    follows: Vec<bool>,
}

impl<'a> Stream<'a> {
    fn of(d: &'a [u8]) -> Stream<'a> {
        let groups = find_groups(d);
        let label: Vec<u8> = "ToolpathType".encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        let heads: Vec<usize> =
            d.windows(label.len()).enumerate().filter(|(_, w)| *w == label.as_slice()).map(|(i, _)| i.saturating_sub(4)).collect();
        let (owner, follows) = settings_owners(d, &groups, &heads);
        Stream { d, groups, heads, owner, follows }
    }

    /// The settings of the group numbered `k`.
    fn settings_of(&self, k: usize) -> Vec<(String, Setting)> {
        let (d, groups, heads) = (self.d, &self.groups, &self.heads);
        let g = &groups[k];
        let next = groups.get(k + 1).map_or(d.len(), |n| n.start);
        self.owner[k].map_or_else(Vec::new, |index| {
            // Some settings, the name among them, come just ahead of the type.
            if self.follows[k] {
                return read_settings(d.get(g.end..next).unwrap_or(&[]));
            }
            let head = heads[index];
            let mut found = read_settings(d.get(head..next.min(head + SETTINGS_REACH)).unwrap_or(&[]));
            // Nearest first, and only back to where the toolpath before it ended.
            let back = if k > 0 { groups[k - 1].end.min(head) } else { head.saturating_sub(SETTINGS_REACH) };
            let mut earlier = read_settings(d.get(back.max(head.saturating_sub(SETTINGS_REACH))..head).unwrap_or(&[]));
            earlier.reverse();
            found.extend(earlier);
            found
        })
    }

    /// The shapes the group numbered `k` was made from.
    fn sources_of(&self, k: usize) -> Vec<[u8; 16]> {
        let (groups, heads) = (&self.groups, &self.heads);
        let g = &groups[k];
        if g.sources.is_empty() && !self.follows[k] {
            let back = if k > 0 { groups[k - 1].end } else { 0 };
            self.owner[k].map_or_else(Vec::new, |index| sources_ahead_of(self.d, back.min(heads[index]), heads[index]))
        } else {
            g.sources.clone()
        }
    }

    /// The toolpath that starts with the group numbered `k`, cut with `tool`: the `nth` of the stream.
    fn toolpath(&self, k: usize, tool: Option<SavedTool>, nth: usize) -> SavedToolpath {
        let g = &self.groups[k];
        let settings = self.settings_of(k);
        let find = |tail: &str| settings.iter().find(|(n, _)| n.ends_with(tail)).map(|(_, v)| v);
        let number = |tail: &str| match find(tail) {
            Some(Setting::Number(v)) => *v,
            _ => 0.0,
        };
        // The name goes into machine files: no line break of the file's own reaches them.
        let name = match find("ToolpathName") {
            Some(Setting::Text(t)) => burin_cam::toolpath::one_line(t),
            _ => format!("Toolpath {nth}"),
        };
        let kind = match find("ToolpathType") {
            Some(Setting::Text(t)) => t.clone(),
            _ => String::new(),
        };
        let uses_dwell = !matches!(find("UseDwell"), Some(Setting::Flag(false)));
        let notes = match find("ToolpathNotes") {
            Some(Setting::Text(t)) => t.clone(),
            _ => String::new(),
        };
        let home = g.stored.moves.first().map_or([0.0; 3], |m| m.0);
        let (safe_z, plunge_gap) = read_heights(self.d, g.start, home).unwrap_or((5.0, 1.0));
        let options = read_options(&settings, &kind);
        SavedToolpath {
            notes,
            name,
            kind,
            options,
            tool,
            start_depth: number("StartDepth"),
            cut_depth: number("CutDepth"),
            allowance: own_allowance(&settings),
            dwell: if uses_dwell { g.stored.dwell } else { 0.0 },
            passes: listed_passes(&settings, number("CutDepth")),
            sources: self.sources_of(k),
            moves: g.stored.moves.clone(),
            steps: g.stored.steps.clone(),
            safe_z,
            plunge_gap,
            home,
        }
    }
}

/// Height, gap and home. They sit just before a group of moves, ahead of `at`,
/// and the home position is the one the moves start from.
fn read_heights(d: &[u8], at: usize, home: [f64; 3]) -> Option<(f64, f64)> {
    let mut wanted = [0u8; 12];
    for (i, v) in home.iter().enumerate() {
        wanted[i * 4..i * 4 + 4].copy_from_slice(&(*v as f32).to_le_bytes());
    }
    let from = at.saturating_sub(64);
    let window = d.get(from..at)?;
    let found = window.windows(12).rposition(|w| w == wanted)?;
    let place = (from + found).checked_sub(16)?;
    let (safe, gap) = (f64_at(d, place)?, f64_at(d, place + 8)?);
    (safe.is_finite() && gap.is_finite() && safe.abs() < 1e6 && gap.abs() < 1e6).then_some((safe, gap))
}

/// Pockets list their shapes just ahead of their settings instead. Takes the nearest list there.
pub(super) fn sources_ahead_of(d: &[u8], from: usize, head: usize) -> Vec<[u8; 16]> {
    for start in (from..head.saturating_sub(24)).rev() {
        if d[start..start + 5] != [2, 0, 0, 0, 0] {
            continue;
        }
        let Some(n) = u32_at(d, start + 5).map(|n| n as usize).filter(|n| *n >= 1) else { continue };
        let end = start + 9 + n.saturating_mul(16);
        if end <= head {
            return d[start + 9..end].as_chunks::<16>().0.to_vec();
        }
    }
    Vec::new()
}

/// Finds the shapes a group says it came from, written just ahead of its size and after `floor`,
/// where the group before it ended. A list that would reach back past there is none: the group
/// then starts at its size, so no group starts before the one ahead of it ends.
fn group_sources(d: &[u8], size_at: usize, floor: usize) -> (usize, Vec<[u8; 16]>) {
    for n in 0..20_000usize {
        let Some(start) = size_at.checked_sub(9 + n * 16).filter(|s| *s >= floor) else { break };
        if d[start..start + 5] == [2, 0, 0, 0, 0] && u32_at(d, start + 5) == Some(n as u32) {
            let marks = d[start + 9..size_at].as_chunks::<16>().0.to_vec();
            return (start, marks);
        }
    }
    (size_at, Vec::new())
}

fn find_groups(d: &[u8]) -> Vec<Group> {
    let mut groups = Vec::new();
    let mut i = 0;
    while i + 40 < d.len() {
        // A size, then the first record, always "at home", then the size of the next.
        if d[i + 4..i + 8] == [9, 0, 0, 0] && matches!(u32_at(d, i + 32), Some(0x20 | 0x58 | 0x28)) {
            if let Some(total) = u32_at(d, i).map(|t| t as usize).filter(|t| *t >= 28 && i + 8 + *t <= d.len() + 28) {
                if let Some((stored, end)) = read_moves(d, i + 4, total) {
                    let floor = groups.last().map_or(0, |g: &Group| g.end);
                    let (start, sources) = group_sources(d, i, floor);
                    groups.push(Group { start, sources, stored, end });
                    i = end;
                    continue;
                }
            }
        }
        i += 1;
    }
    groups
}

/// Every toolpath in a project's toolpath stream. Most are one group of moves with their
/// settings after them. A pocket or V-carve has its settings first, then several groups.
pub(super) fn read_toolpaths(d: &[u8]) -> Vec<SavedToolpath> {
    let stream = Stream::of(d);
    let mut out: Vec<SavedToolpath> = Vec::new();
    let mut seen: Vec<Option<usize>> = Vec::new();
    let mut before = 0;
    for (k, g) in stream.groups.iter().enumerate() {
        let tool = read_tool(d.get(before..g.start).unwrap_or(&[]));
        before = g.end;
        // Further groups of the same toolpath carry on from the one before.
        if k > 0 && stream.owner[k].is_some() && seen.last() == Some(&stream.owner[k]) {
            if let Some(last) = out.last_mut() {
                carry_on(last, g);
                continue;
            }
        }
        seen.push(stream.owner[k]);
        let nth = out.len() + 1;
        out.push(stream.toolpath(k, tool, nth));
    }
    out
}

/// Which settings go with each group, and whether they follow it. A group's own settings
/// follow it directly. Settings with a tool between them and the group belong to the toolpath
/// that starts there. The heads are in the order of the stream, so each is found by halving.
fn settings_owners(d: &[u8], groups: &[Group], heads: &[usize]) -> (Vec<Option<usize>>, Vec<bool>) {
    let mut owner: Vec<Option<usize>> = Vec::with_capacity(groups.len());
    let mut follows: Vec<bool> = Vec::with_capacity(groups.len());
    // The heads a group before has taken as the settings following it.
    let mut claimed = vec![false; heads.len()];
    for (k, g) in groups.iter().enumerate() {
        let next = groups.get(k + 1).map_or(d.len(), |n| n.start);
        // Parts of a pocket say nothing about their shapes, and never have settings of their own.
        let whole = !g.sources.is_empty();
        let first_after = heads.partition_point(|h| *h < g.end);
        let after = heads
            .get(first_after)
            .filter(|h| whole && **h < next && read_tool(d.get(g.end..**h).unwrap_or(&[])).is_none())
            .map(|_| first_after);
        follows.push(after.is_some());
        let earlier = heads.partition_point(|h| *h < g.start).checked_sub(1).filter(|i| !claimed[*i]);
        if let Some(i) = after {
            claimed[i] = true;
        }
        owner.push(after.or(earlier));
    }
    (owner, follows)
}

/// A further group of the same toolpath carries on from the one before.
fn carry_on(last: &mut SavedToolpath, g: &Group) {
    let trim = |moves: &[([f64; 3], bool)]| moves[1..moves.len().saturating_sub(1).max(1)].to_vec();
    last.moves.pop();
    last.steps.pop();
    last.moves.extend(trim(&g.stored.moves));
    last.moves.extend(g.stored.moves.last().copied());
    if g.stored.steps.len() > 1 {
        last.steps.extend_from_slice(&g.stored.steps[1..]);
    }
    last.sources.extend_from_slice(&g.sources);
    last.dwell = last.dwell.max(g.stored.dwell);
}

/// A toolpath's own allowance. The last pass has an allowance of its own, written first.
fn own_allowance(settings: &[(String, Setting)]) -> f64 {
    settings
        .iter()
        .find_map(|(n, v)| match v {
            Setting::Number(a) if n.ends_with("Allowance") && !n.starts_with("lpa") && !n.contains("Raster") => Some(*a),
            _ => None,
        })
        .unwrap_or(0.0)
}

/// The depth of each pass, when the settings list them down to the depth `cut`.
fn listed_passes(settings: &[(String, Setting)], cut: f64) -> Vec<f64> {
    settings
        .iter()
        .find_map(|(_, v)| match v {
            Setting::Text(t) => pass_list(t, cut),
            _ => None,
        })
        .unwrap_or_default()
}

/// Reads a list of pass depths such as "3.45;6.9;10.35;13.8;". Only one that goes down in steps
/// and ends exactly at the cut depth counts as one. Both count from the start depth.
pub(super) fn pass_list(text: &str, cut: f64) -> Option<Vec<f64>> {
    if !text.contains(';') {
        return None;
    }
    let list: Vec<f64> = text.split(';').filter(|s| !s.trim().is_empty()).map(|s| s.trim().parse().ok()).collect::<Option<_>>()?;
    let (first, last) = (*list.first()?, *list.last()?);
    let rising = list.windows(2).all(|w| w[1] > w[0]);
    (rising && first > 0.0 && (last - cut).abs() < burin_geometry::geom::NEAR).then_some(list)
}
