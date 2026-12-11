//! Groups of shapes: putting shapes in one, and taking it apart.

use super::Shapes;
use crate::project::toolpaths::Toolpaths;
use crate::project::{shared_turn, Layer, NextId, Prim, Side, Vector};

/// The groups of shapes, to change: what they hold, and what goes with it.
pub struct ShapeGroupsMut<'a> {
    pub(in crate::project) shapes: &'a mut Shapes,
    pub(in crate::project) layers: &'a mut [Layer],
    /// The toolpaths made from groups go on with what was in them.
    pub(in crate::project) toolpaths: &'a mut Toolpaths,
    pub(in crate::project) next_id: &'a mut NextId,
    pub(in crate::project) active_layer: usize,
    pub(in crate::project) side: Side,
}

impl ShapeGroupsMut<'_> {
    /// Puts these shapes in a new group, in this order. The group's number.
    pub fn make(&mut self, chosen: &[u64]) -> u64 {
        let mut members = Vec::with_capacity(chosen.len());
        for id in chosen {
            if let Some(at) = self.shapes.iter().position(|v| v.id == *id) {
                members.push(self.shapes.remove(at));
            }
        }
        // On the layer they share, or else on the active one; either way one that can be seen.
        let layer = if members.iter().all(|m| m.layer == members[0].layer) { members[0].layer } else { self.active_layer };
        self.show_layer(layer);
        let id = self.next_id.take();
        let paths = members.iter().flat_map(|m| m.paths.iter().cloned()).collect();
        let construction = members.iter().all(|m| m.construction);
        let turn = shared_turn(members.iter());
        let piece = members[0].piece.filter(|p| members.iter().all(|m| m.piece == Some(*p)));
        self.shapes.push(Vector {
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
            face: self.side.face,
            sheet: self.side.sheet,
        });
        id
    }

    /// Takes these groups apart: in `selected`, what each held takes its place, at the end.
    /// `deep` takes apart the groups inside as well. Without `own_layers` everything stays on the
    /// layer the group was on.
    pub fn take_apart(&mut self, selected: &mut Vec<u64>, groups: &[u64], deep: bool, own_layers: bool) {
        selected.retain(|id| !groups.contains(id));
        for id in groups {
            if let Some(at) = self.shapes.iter().position(|v| v.id == *id) {
                let group = self.shapes.remove(at);
                let released = self.release(group, deep, own_layers);
                selected.extend(released);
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
                    id: self.next_id.take(),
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
            if self.shapes.top_of(member.id).is_some() {
                member.id = self.next_id.take();
            }
            if !own_layers || member.layer >= self.layers.len() {
                member.layer = group.layer;
            }
            self.show_layer(member.layer);
            ids.push(member.id);
            self.shapes.push(member);
        }
        // A toolpath made from the group goes on with what was in it.
        for t in self.toolpaths.iter_mut() {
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
