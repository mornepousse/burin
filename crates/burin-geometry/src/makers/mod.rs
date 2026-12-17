//! Things to make on the router: a catalogue of models, each declaring its settings and building
//! flat pieces from them, in millimetres, ready to be laid on the sheet.
//!
//! A model is a [`Maker`]: a key, a family, a name and a sentence to show, its [`Setting`]s, and a
//! function that turns the chosen [`Values`] and the [`Common`] board, cutter and play into
//! [`Piece`]s, or says in a [`MakerProblem`] why it can't. The texts are English and go through the
//! interface's translation where they are shown. Adding a model is one file in its family's folder
//! and one line in [`MAKERS`].

mod assembly;
mod boxes;
mod catalogue;
mod checks;
mod common;
mod corners;
mod dovetail;
mod family;
mod flat;
mod games;
mod handles;
mod home;
mod joints;
mod maker;
mod mechanical;
mod piece;
mod problem;
mod screws;
mod setting;
mod split;
mod stackable;
mod storage;
mod values;
mod wall;

pub use assembly::{Assembly, Handle, FIRST_BOLT_LENGTH_MM, FIRST_HAND_HOLE_MM, FIRST_NOTCH_MM, FIRST_SCREW_MM};
pub use catalogue::{catalogue, find, MAKERS};
pub use checks::machinable;
pub use common::{within, Common, BOARD_MM, CUTTER_MM, PLAY_MM};
pub use family::Family;
pub use maker::{Joints, Maker};
pub use piece::Piece;
pub use problem::MakerProblem;
pub use setting::{Setting, SettingKind};
pub use split::part_of;
pub use values::Values;

#[cfg(test)]
mod tests;
