//! `Side`: the part of the job being worked on; `Sight`: what shows there.

use crate::model3d::relief::Component;
use crate::project::{Layer, Toolpath, Vector};

/// The part of the job being worked on: a sheet, and one face of it when both faces are cut.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Side {
    pub sheet: u8,
    /// 0 the top, 1 the bottom.
    pub face: u8,
    /// Both faces are cut; when not, what is on either counts as on this one.
    pub two_sided: bool,
}

impl Side {
    fn has(self, sheet: u8, face: u8) -> bool {
        sheet == self.sheet && self.has_face(face)
    }

    pub fn has_face(self, face: u8) -> bool {
        !self.two_sided || face == self.face
    }

    pub fn has_shape(self, v: &Vector) -> bool {
        self.has(v.sheet, v.face)
    }

    pub fn has_toolpath(self, t: &Toolpath) -> bool {
        self.has(t.sheet, t.face)
    }

    /// Whether a component is part of the face worked on.
    pub fn has_component(self, c: &Component) -> bool {
        c.face.is_none_or(|f| self.has_face(f))
    }
}

/// What can be seen of a drawing, and picked: what is on the side worked on, by its layer.
#[derive(Clone, Copy)]
pub struct Sight<'a> {
    pub side: Side,
    pub layers: &'a [Layer],
}

impl Sight<'_> {
    /// Whether a shape shows: on a visible layer and on the side being worked on.
    pub fn shows(&self, v: &Vector) -> bool {
        self.side.has_shape(v) && self.layers.get(v.layer).is_none_or(|l| l.visible)
    }

    /// Whether a shape can be chosen: showing, and its layer not locked.
    pub fn can_pick(&self, v: &Vector) -> bool {
        self.side.has_shape(v) && self.layers.get(v.layer).is_none_or(|l| l.visible && !l.locked)
    }
}
