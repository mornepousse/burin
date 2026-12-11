//! Changing the shapes of a drawing: copies, groups, trimming, rounding corners, combining.

mod alike;
mod blocks;
mod changing;
mod class;
mod copies;
mod envelope;
mod fillets;
mod groups;
mod joined;
mod letters;
mod pieces;
pub mod points;
mod smoothing;
mod trimming;
mod validating;
pub mod wave_texture;

pub use alike::{classify, SimilarGroup};
pub use blocks::Block;
pub use changing::combined;
pub use class::Class;
pub use copies::along;
pub use envelope::{at_fraction, Envelope};
pub use fillets::{fillet_preview, FilletPlan};
pub use groups::ShapeGroupsMut;
pub use joined::joined_shapes;
pub use letters::letters_of;
pub use pieces::{PieceRow, Pieces, PiecesMut};
pub use smoothing::Smoothing;
pub use trimming::TrimTarget;
pub use validating::{issues, Issue, IssueKind};

use super::list::works_as_a_list;
use super::Vector;
use crate::geometry::geom::Path;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The shapes of a drawing, in the order they were drawn. Their groups and pieces, and what rounds
/// or trims them, are types of their own.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Shapes(Vec<Vector>);

works_as_a_list!(Shapes of Vector);

impl Shapes {
    /// A shape's short name, as the rules list gives it: its kind and its number among those of
    /// that kind ("Rectangle 1", "Circle 2", "Line 3").
    pub fn label(&self, id: u64) -> String {
        let Some(v) = self.iter().find(|v| v.id == id) else { return "?".into() };
        let kind = v.kind_name();
        let number = self.iter().take_while(|w| w.id != id).filter(|w| w.kind_name() == kind).count() + 1;
        format!("{kind} {number}")
    }

    /// The lines of every shape that can be cut, grouped or not, by what it goes by.
    pub fn current_paths(&self) -> HashMap<u64, Vec<Path>> {
        let mut out = HashMap::new();
        for v in self {
            v.gather(&v.paths, &mut out);
        }
        out
    }

    /// The shapes whose lines aren't what they were.
    pub fn reshaped_since(&self, before: &[Vector]) -> Vec<u64> {
        self.iter().filter(|v| before.iter().find(|b| b.id == v.id).is_none_or(|b| b.paths != v.paths)).map(|v| v.id).collect()
    }
}
