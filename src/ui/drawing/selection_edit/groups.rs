//! Groups and pieces: making them from the selection, and releasing them.

use crate::project::{Prim, Vector};
use crate::ui::app::*;

impl App {
    pub(crate) fn group_selected(&mut self) {
        self.keep_rules(App::group_inner);
    }

    fn group_inner(&mut self) {
        let chosen: Vec<u64> = self.selected.iter().copied().filter(|id| self.doc.vectors.iter().any(|v| v.id == *id)).collect();
        if chosen.len() < 2 {
            self.status = crate::i18n::tr("Select two or more shapes to group.").into();
            return;
        }
        self.checkpoint();
        self.group_now(chosen);
    }

    /// Puts these shapes in a new group, which ends up selected.
    pub(in crate::ui::drawing) fn group_now(&mut self, chosen: Vec<u64>) {
        self.selected.clear();
        let mut members = Vec::with_capacity(chosen.len());
        for id in chosen {
            if let Some(at) = self.doc.vectors.iter().position(|v| v.id == id) {
                members.push(self.doc.vectors.remove(at));
            }
        }
        // On the layer they share, or else on the active one; either way one that can be seen.
        let layer = if members.iter().all(|m| m.layer == members[0].layer) { members[0].layer } else { self.doc.active_layer };
        self.show_layer(layer);
        let id = self.doc.new_id();
        let paths = members.iter().flat_map(|m| m.paths.iter().cloned()).collect();
        let construction = members.iter().all(|m| m.construction);
        let turn = crate::project::shared_turn(members.iter());
        let piece = members[0].piece.filter(|p| members.iter().all(|m| m.piece == Some(*p)));
        self.doc.vectors.push(Vector {
            id,
            paths,
            layer,
            prim: Prim::Free,
            construction,
            members,
            dimension: None,
            on_curve: None,
            turn,
            piece,
            face: self.doc.active_face,
            sheet: self.doc.active_sheet,
        });
        self.selected = vec![id];
    }

    fn show_layer(&mut self, layer: usize) {
        if let Some(l) = self.doc.layers.get_mut(layer) {
            l.visible = true;
        }
    }

    /// Makes a piece of the selection. Groups in it come apart first, so each shape can be chosen.
    pub(crate) fn make_piece(&mut self) {
        if !self.can_make_piece() {
            self.status = crate::i18n::tr("Select two or more shapes, or a group, to make a piece.").into();
            return;
        }
        self.keep_rules(|a| {
            a.checkpoint();
            let groups: Vec<u64> = a.chosen_vectors().filter(|v| v.is_group()).map(|v| v.id).collect();
            a.selected.retain(|id| !groups.contains(id));
            for id in groups {
                if let Some(at) = a.doc.vectors.iter().position(|v| v.id == id) {
                    let group = a.doc.vectors.remove(at);
                    let released = a.release(group, true, true);
                    a.selected.extend(released);
                }
            }
            let name = a.doc.next_piece_name();
            let piece = a.doc.new_id();
            a.doc.piece_names.insert(piece, name);
            let count = a.selected.len();
            for v in a.doc.vectors.iter_mut().filter(|v| a.selected.contains(&v.id)) {
                v.piece = Some(piece);
            }
            a.status = tf!("Made a piece of {count} shapes: each can be selected alone, and they move together.");
        });
    }

    pub(crate) fn can_make_piece(&self) -> bool {
        self.selected.len() >= 2 || self.chosen_vectors().any(|v| v.is_group())
    }

    pub(crate) fn selection_in_piece(&self) -> bool {
        self.chosen_vectors().any(|v| v.piece.is_some())
    }

    /// The shapes stay as they are, but no longer move together.
    pub(crate) fn release_piece(&mut self) {
        if !self.selection_in_piece() {
            return;
        }
        self.checkpoint();
        let ids = self.doc.with_their_pieces(&self.selected);
        for v in self.doc.vectors.iter_mut().filter(|v| ids.contains(&v.id)) {
            v.piece = None;
        }
        self.adjust_piece = false;
    }

    pub(crate) fn select_piece(&mut self) {
        self.selected = self.doc.with_their_pieces(&self.selected);
    }

    /// Whether something selected can be taken apart.
    pub(crate) fn can_ungroup(&self) -> bool {
        self.chosen_vectors().any(|v| v.is_group() || v.paths.len() > 1)
    }

    /// Takes the selected groups apart by one level, each shape back on its own layer.
    pub(crate) fn ungroup_selected(&mut self) {
        self.ungroup_with(false, true);
    }

    /// `deep` takes apart the groups inside as well. Without `own_layers` everything stays on the
    /// layer the group was on.
    pub(crate) fn ungroup_with(&mut self, deep: bool, own_layers: bool) {
        self.keep_rules(|a| a.ungroup_inner(deep, own_layers));
    }

    fn ungroup_inner(&mut self, deep: bool, own_layers: bool) {
        let chosen: Vec<u64> = self.chosen_vectors().filter(|v| v.is_group() || v.paths.len() > 1).map(|v| v.id).collect();
        if chosen.is_empty() {
            self.status = crate::i18n::tr("Select a group to ungroup.").into();
            return;
        }
        self.checkpoint();
        self.selected.retain(|id| !chosen.contains(id));
        for id in chosen {
            if let Some(at) = self.doc.vectors.iter().position(|v| v.id == id) {
                let group = self.doc.vectors.remove(at);
                let released = self.release(group, deep, own_layers);
                self.selected.extend(released);
            }
        }
    }

    /// Puts what a group holds back on the sheet, and says what's there now.
    fn release(&mut self, group: Vector, deep: bool, own_layers: bool) -> Vec<u64> {
        let members = match group.members_now() {
            Some(members) => members,
            // Lines that were never separate shapes, or a group whose lines have since been changed.
            None => group
                .paths
                .iter()
                .map(|p| Vector {
                    id: self.doc.new_id(),
                    paths: vec![p.clone()],
                    layer: group.layer,
                    prim: Prim::Free,
                    construction: group.construction,
                    members: Vec::new(),
                    dimension: None,
                    on_curve: None,
                    turn: 0.0,
                    piece: None,
                    face: group.face,
                    sheet: group.sheet,
                })
                .collect(),
        };
        let mut ids = Vec::with_capacity(members.len());
        for mut member in members {
            if deep && member.is_group() {
                ids.extend(self.release(member, deep, own_layers));
                continue;
            }
            // A copy of a group holds shapes that go by the same names as the first one's.
            if self.doc.top_of(member.id).is_some() {
                member.id = self.doc.new_id();
            }
            if !own_layers || member.layer >= self.doc.layers.len() {
                member.layer = group.layer;
            }
            self.show_layer(member.layer);
            ids.push(member.id);
            self.doc.vectors.push(member);
        }
        // A toolpath made from the group goes on with what was in it.
        for t in &mut self.doc.toolpaths {
            if let Some(at) = t.op.source.iter().position(|s| *s == group.id) {
                t.op.source.splice(at..=at, ids.iter().copied());
            }
        }
        ids
    }
}
