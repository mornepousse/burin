//! Groups of shapes: putting shapes in one, and taking it apart.

use crate::project::{shared_turn, Doc, Prim, Vector};

impl Doc {
    /// Puts these shapes in a new group, in this order. The group's number.
    pub fn group(&mut self, chosen: &[u64]) -> u64 {
        let mut members = Vec::with_capacity(chosen.len());
        for id in chosen {
            if let Some(at) = self.vectors.iter().position(|v| v.id == *id) {
                members.push(self.vectors.remove(at));
            }
        }
        // On the layer they share, or else on the active one; either way one that can be seen.
        let layer = if members.iter().all(|m| m.layer == members[0].layer) { members[0].layer } else { self.active_layer };
        self.show_layer(layer);
        let id = self.new_id();
        let paths = members.iter().flat_map(|m| m.paths.iter().cloned()).collect();
        let construction = members.iter().all(|m| m.construction);
        let turn = shared_turn(members.iter());
        let piece = members[0].piece.filter(|p| members.iter().all(|m| m.piece == Some(*p)));
        self.vectors.push(Vector {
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
            face: self.active_face,
            sheet: self.active_sheet,
        });
        id
    }

    /// Takes these groups apart: in `selected`, what each held takes its place, at the end.
    /// `deep` takes apart the groups inside as well. Without `own_layers` everything stays on the
    /// layer the group was on.
    pub fn take_apart(&mut self, selected: &mut Vec<u64>, groups: &[u64], deep: bool, own_layers: bool) {
        selected.retain(|id| !groups.contains(id));
        for id in groups {
            if let Some(at) = self.vectors.iter().position(|v| v.id == *id) {
                let group = self.vectors.remove(at);
                let released = self.release(group, deep, own_layers);
                selected.extend(released);
            }
        }
    }

    /// Makes a piece of these shapes. Groups among them come apart first, so each shape can be chosen.
    pub fn make_piece(&mut self, selected: &mut Vec<u64>) {
        let groups: Vec<u64> = self.vectors.iter().filter(|v| selected.contains(&v.id) && v.is_group()).map(|v| v.id).collect();
        self.take_apart(selected, &groups, true, true);
        let name = self.next_piece_name();
        let piece = self.new_id();
        self.piece_names.insert(piece, name);
        for v in self.vectors.iter_mut().filter(|v| selected.contains(&v.id)) {
            v.piece = Some(piece);
        }
    }

    /// The pieces these shapes are in come apart: their shapes stay, and no longer move together.
    pub fn release_pieces(&mut self, selected: &[u64]) {
        let ids = self.with_their_pieces(selected);
        for v in self.vectors.iter_mut().filter(|v| ids.contains(&v.id)) {
            v.piece = None;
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
                    id: self.new_id(),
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
            if self.top_of(member.id).is_some() {
                member.id = self.new_id();
            }
            if !own_layers || member.layer >= self.layers.len() {
                member.layer = group.layer;
            }
            self.show_layer(member.layer);
            ids.push(member.id);
            self.vectors.push(member);
        }
        // A toolpath made from the group goes on with what was in it.
        for t in &mut self.toolpaths {
            if let Some(at) = t.op.source.iter().position(|s| *s == group.id) {
                t.op.source.splice(at..=at, ids.iter().copied());
            }
        }
        ids
    }

    fn show_layer(&mut self, layer: usize) {
        if let Some(l) = self.layers.get_mut(layer) {
            l.visible = true;
        }
    }
}
