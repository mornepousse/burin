//! One group of the tool list drawn as a tree: its name, the groups inside it and its tools, dragged from one group to another.

use super::tree::listed;
use super::GROUP_SEPARATOR;
use crate::cam::toolpath::Tool;
use egui::{Sense, Ui};

/// A group being dragged in the tool list.
#[derive(Clone)]
pub(super) struct GroupDrag(pub(super) String);

/// Draws the user's groups in the tool list, each holding its own groups and tools.
pub(super) struct GroupTree<'a> {
    pub(super) tools: &'a [Tool],
    pub(super) groups: &'a [String],
    pub(super) index: &'a mut usize,
    pub(super) picked: &'a mut Option<String>,
    pub(super) dropped: &'a mut Option<(usize, String)>,
    pub(super) moved: &'a mut Option<(String, String)>,
    /// Only the tools with rates of their own for this material, when given.
    pub(super) material: Option<&'a str>,
}

impl GroupTree<'_> {
    pub(super) fn show(&mut self, ui: &mut Ui, group: &str) {
        let name = group.rsplit(GROUP_SEPARATOR).next().unwrap_or(group);
        let id = ui.make_persistent_id(("tool-group", group));
        let state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true);
        let (_, header, _) = state
            .show_header(ui, |ui| {
                let r = ui.selectable_label(self.picked.as_deref() == Some(group), name).interact(Sense::click_and_drag());
                r.dnd_set_drag_payload(GroupDrag(group.to_string()));
                if r.clicked() {
                    *self.picked = Some(group.to_string());
                }
                if let Some(i) = r.dnd_release_payload::<usize>() {
                    *self.dropped = Some((*i, group.to_string()));
                }
                if let Some(g) = r.dnd_release_payload::<GroupDrag>() {
                    *self.moved = Some((g.0.clone(), group.to_string()));
                }
            })
            .body(|ui| {
                let prefix = format!("{group}{GROUP_SEPARATOR}");
                for inner in self.groups.iter().filter(|g| g.strip_prefix(&prefix).is_some_and(|rest| !rest.contains(GROUP_SEPARATOR))) {
                    self.show(ui, inner);
                }
                for i in (0..self.tools.len()).filter(|i| self.tools[*i].group == group && listed(&self.tools[*i], self.material)) {
                    let r = ui
                        .selectable_label(*self.index == i && self.picked.is_none(), self.tools[i].name.as_str())
                        .interact(Sense::click_and_drag());
                    // Where the tool sits among the groups.
                    let r = r.on_hover_text(group.replace(GROUP_SEPARATOR, " > "));
                    r.dnd_set_drag_payload(i);
                    if r.clicked() {
                        *self.index = i;
                        *self.picked = None;
                    }
                }
            });
        let _ = header;
    }
}
