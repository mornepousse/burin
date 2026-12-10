//! `Vector`: a shape on the sheet, or a group of them.

use super::{is_zero, Prim};

use crate::geom::{self, BoolOp, Path};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(in crate::ui) struct Vector {
    pub id: u64,
    pub paths: Vec<Path>,
    pub layer: usize,
    pub prim: Prim,
    /// Guides the drawing, but is never cut.
    #[serde(default)]
    pub construction: bool,
    /// When this is a group: what it holds, each as it was put in. `paths` is theirs together, in
    /// this order, so a group moves, draws and cuts like one shape.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<Vector>,
    /// The piece this belongs to: its shapes stay separate and can each be selected, but move together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub piece: Option<u64>,
    /// The side of a two-sided job it is on: 0 the top, 1 the bottom (`SetActiveSide`).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub face: u8,
    /// The sheet it is on, counted from 0 ("Sheet 1").
    #[serde(default, skip_serializing_if = "is_zero")]
    pub sheet: u8,
    /// When this is a dimension drawn on the sheet: what its lines don't say by themselves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dimension: Option<Box<crate::ui::drawing::dimhandle::Mark>>,
    /// When this is a text set along a curve: which, and how.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_curve: Option<Box<crate::curvetext::CurveText>>,
    /// How far its box is turned (`turnedbox.rs`), in degrees.
    #[serde(default, skip_serializing_if = "crate::geom::is_nought")]
    pub turn: f64,
}

impl Vector {
    pub(in crate::ui) fn is_group(&self) -> bool {
        !self.members.is_empty()
    }

    /// The outline of all it covers, as one: overlapping letters of a text, or shapes of a group,
    /// welded, each keeping its own insides.
    pub(in crate::ui) fn solid_outline(&self) -> Vec<Path> {
        if matches!(self.prim, Prim::Text { .. }) {
            return geom::letters_welded(&self.paths);
        }
        let mut members = self.members.iter();
        match members.next() {
            None => self.paths.clone(),
            Some(first) => members.fold(first.solid_outline(), |all, m| geom::boolean(&all, &m.solid_outline(), BoolOp::Weld)),
        }
    }

    /// How many of the group's lines belong to this.
    fn line_count(&self) -> usize {
        if self.is_group() {
            self.members.iter().map(Vector::line_count).sum()
        } else {
            self.paths.len()
        }
    }

    /// What the group holds, each with the lines it has now that the group may have been moved or
    /// resized. None if the group's lines no longer add up to what was put in.
    pub(in crate::ui) fn members_now(&self) -> Option<Vec<Vector>> {
        if !self.is_group() || self.members.iter().map(Vector::line_count).sum::<usize>() != self.paths.len() {
            return None;
        }
        let mut at = 0;
        let mut out = Vec::with_capacity(self.members.len());
        // How far the group was turned since it was made.
        let since = self.turn - crate::ui::drawing::turnedbox::shared_turn(self.members.iter());
        for member in &self.members {
            let lines = &self.paths[at..at + member.line_count()];
            at += lines.len();
            let mut member = member.clone();
            if member.paths != lines {
                member.prim = member.prim.following(&member.paths, lines);
                member.paths = lines.to_vec();
                member.turn = crate::ui::drawing::turnedbox::squared(member.turn + since);
            }
            out.push(member);
        }
        Some(out)
    }

    pub(super) fn holds(&self, id: u64) -> bool {
        self.id == id || self.members.iter().any(|m| m.holds(id))
    }

    /// A group's own lines made again from its members' (nested groups first), after they changed.
    pub(in crate::ui) fn refresh_group_paths(&mut self) {
        if self.is_group() {
            for m in &mut self.members {
                m.refresh_group_paths();
            }
            self.paths = self.members.iter().flat_map(|m| m.paths.iter().cloned()).collect();
        }
    }

    /// This and everything in it, to look at.
    pub(in crate::ui) fn each(&self, f: &mut impl FnMut(&Vector)) {
        f(self);
        for member in &self.members {
            member.each(f);
        }
    }

    /// This and everything in it.
    pub(in crate::ui) fn each_mut(&mut self, f: &mut impl FnMut(&mut Vector)) {
        f(self);
        for member in &mut self.members {
            member.each_mut(f);
        }
    }

    /// The lines of this and of everything in it that can be cut, by what each goes by.
    pub(super) fn gather(&self, lines: &[Path], out: &mut std::collections::HashMap<u64, Vec<Path>>) {
        if !self.construction {
            out.insert(self.id, lines.to_vec());
        }
        if self.is_group() && self.members.iter().map(Vector::line_count).sum::<usize>() == lines.len() {
            let mut at = 0;
            for member in &self.members {
                let n = member.line_count();
                member.gather(&lines[at..at + n], out);
                at += n;
            }
        }
    }
}
