//! The small types of the component list: what is dragged, and what a click asks for.

use crate::model3d::relief::Combine;

/// A component of the list being dragged: which one.
pub(super) struct CompDrag(pub(super) usize);

/// What to do once the list is drawn.
pub(super) enum Wanted {
    /// Component, the one it goes before (or the end), its level; a copy of it rather than itself.
    Move(usize, Option<usize>, u64, bool),
    Edit(usize),
    Copy(usize),
    Below(usize),
    /// Its file read again.
    Reread(usize),
    /// Copied to the other face of a two-sided job.
    OtherFace(usize),
    /// On the face worked on only, or on both.
    Face(usize, bool),
    Bake(usize),
    Outline(usize),
    Delete(usize),
    Level(usize, LevelWish),
}

pub(super) enum LevelWish {
    Combine(Combine),
    Clip,
    ClipAgain,
    Unclip,
    Up,
    Down,
    /// Its components go to the level beside it.
    Remove,
    Delete,
    Rename(String),
    Show(bool),
}
