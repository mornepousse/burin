//! Toolpath groups: toolpaths listed together under a name, folded away, shown or hidden together,
//! renamed, taken apart or deleted together. A group's toolpaths are kept next to each other in the
//! list, which is also the order they are cut in.

use crate::i18n::tr;
use crate::ui::app::*;

pub(super) mod header;
pub(in crate::ui) mod optimized;

/// Where a toolpath dragged in the list was dropped.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum TpDrop {
    /// Before or after another toolpath: it goes there, in that toolpath's group (or none).
    Row { target: usize, after: bool },
    /// On a group's line: it goes at the end of that group.
    Group(String),
    /// Under the list: it goes last, in no group.
    End,
}

/// Moves toolpath `src` where it was dropped. The list stays the cutting order, a group's
/// toolpaths together.
pub(crate) fn drop_toolpath(work: &mut Work, model3d: &mut Model3d, src: usize, drop: TpDrop) {
    if src >= work.doc.toolpaths.len() {
        return;
    }
    match drop {
        TpDrop::Group(name) => {
            if work.doc.toolpaths[src].group.as_deref() != Some(name.as_str()) {
                put_in_group(work, src, Some(name));
            }
        }
        TpDrop::Row { target, after } => {
            if target == src || target >= work.doc.toolpaths.len() {
                return;
            }
            let group = work.doc.toolpaths[target].group.clone();
            // Among a group's toolpaths only one with the group's tool can go.
            if let Some(g) = &group {
                if !work.doc.toolpath_groups().fits(src, g) {
                    refuse_group(work, src, g);
                    return;
                }
            }
            work.checkpoint();
            let mut t = work.doc.toolpaths.remove(src);
            let target = if src < target { target - 1 } else { target };
            let at = (target + usize::from(after)).min(work.doc.toolpaths.len());
            t.group = group;
            let name = t.op.name.clone();
            work.doc.toolpaths.insert(at, t);
            work.selection.toolpath = Some(at);
            tidy_toolpath_groups(work);
            work.notices.status = tf!("{} moved.", name);
        }
        TpDrop::End => {
            work.checkpoint();
            let mut t = work.doc.toolpaths.remove(src);
            t.group = None;
            work.doc.toolpaths.push(t);
            work.selection.toolpath = Some(work.doc.toolpaths.len() - 1);
            tidy_toolpath_groups(work);
        }
    }
    model3d.view.reset_preview();
}

/// Brings each group's toolpaths together, where its first one is, keeping their order.
pub(super) fn tidy_toolpath_groups(work: &mut Work) {
    let selected = work.selection.toolpath.map(|i| work.doc.toolpaths[i].op.name.clone());
    work.doc.toolpath_groups_mut().tidy();
    if let Some(name) = selected {
        work.selection.toolpath = work.doc.toolpaths.iter().position(|t| t.op.name == name).or(work.selection.toolpath);
    }
}

fn refuse_group(work: &mut Work, i: usize, name: &str) {
    let tool = work.doc.toolpath_groups().tool(name, Some(i)).map(|t| t.name).unwrap_or_default();
    let own = work.doc.toolpaths.get(i).map(|t| t.op.tool.name.clone()).unwrap_or_default();
    work.notices.status = tf!(
        "{} uses {}, and the toolpaths of {} use {}: a group holds toolpaths with the same tool only.",
        work.doc.toolpaths.get(i).map(|t| t.op.name.clone()).unwrap_or_default(),
        own,
        name,
        tool
    );
}

/// Puts the visible toolpaths of this side in a new group.
pub(crate) fn group_visible_toolpaths(work: &mut Work) {
    let chosen: Vec<usize> = (0..work.doc.toolpaths.len())
        .filter(|i| work.doc.toolpaths[*i].visible && work.doc.side().has_toolpath(&work.doc.toolpaths[*i]))
        .collect();
    if chosen.is_empty() {
        work.notices.status = tr("No visible toolpaths!").into();
        return;
    }
    if !work.doc.toolpath_groups().visible_share_a_tool() {
        let mut tools: Vec<String> = Vec::new();
        for i in &chosen {
            let name = work.doc.toolpaths[*i].op.tool.name.clone();
            if !tools.contains(&name) {
                tools.push(name);
            }
        }
        work.notices.message = Some(tf!("A group holds toolpaths with the same tool only, and the visible ones use several:\n\n{}\n\nShow only those of one tool, then group them.", tools.join("\n")));
        return;
    }
    work.checkpoint();
    let name = work.doc.toolpath_groups().next_name();
    for i in &chosen {
        work.doc.toolpaths[*i].group = Some(name.clone());
    }
    tidy_toolpath_groups(work);
    work.notices.status = tn!(chosen.len(), "{} toolpath grouped in {}.", "{} toolpaths grouped in {}.", chosen.len(), name);
}

/// Puts toolpath `i` in group `name` (a new group when None), at the end of that group.
pub(crate) fn put_in_group(work: &mut Work, i: usize, name: Option<String>) {
    if i >= work.doc.toolpaths.len() {
        return;
    }
    if let Some(g) = &name {
        if !work.doc.toolpath_groups().fits(i, g) {
            refuse_group(work, i, g);
            return;
        }
    }
    work.checkpoint();
    work.selection.toolpath = Some(work.doc.toolpath_groups_mut().put_in(i, name));
}

/// Takes toolpath `i` out of its group, just after the group.
pub(crate) fn take_out_of_group(work: &mut Work, i: usize) {
    if work.doc.toolpaths.get(i).is_none_or(|t| t.group.is_none()) {
        return;
    }
    work.checkpoint();
    work.selection.toolpath = Some(work.doc.toolpath_groups_mut().take_out(i));
}

pub(crate) fn ungroup_toolpaths(work: &mut Work, name: &str) {
    work.checkpoint();
    work.doc.toolpath_groups_mut().take_apart(name);
}

pub(crate) fn delete_toolpath_group(work: &mut Work, model3d: &mut Model3d, name: &str) {
    let members = work.doc.toolpath_groups().toolpaths_of(name);
    if members.is_empty() {
        return;
    }
    work.checkpoint();
    work.doc.toolpath_groups_mut().remove(name);
    work.selection.toolpath = (!work.doc.toolpaths.is_empty()).then(|| members[0].min(work.doc.toolpaths.len() - 1));
    model3d.view.reset_preview();
    work.notices.status = tn!(members.len(), "{} deleted with its {} toolpath.", "{} deleted with its {} toolpaths.", name, members.len());
}

impl ToolpathListState {
    pub(crate) fn rename_toolpath_group(&mut self, work: &mut Work, old: &str, new: &str) {
        let new = new.trim();
        if new.is_empty() || new == old {
            return;
        }
        // Renamed as another group, it joins it: only with the same tool.
        if let (Some(a), Some(b)) = (work.doc.toolpath_groups().tool(old, None), work.doc.toolpath_groups().tool(new, None)) {
            if !a.same_cutter(&b) {
                work.notices.status =
                    tf!("{} already holds toolpaths with another tool: a group holds toolpaths with the same tool only.", new);
                return;
            }
        }
        work.checkpoint();
        work.doc.toolpath_groups_mut().rename(old, new);
        if let Some(f) = self.folded.iter_mut().find(|f| *f == old) {
            *f = new.to_string();
        }
        tidy_toolpath_groups(work);
    }
}
