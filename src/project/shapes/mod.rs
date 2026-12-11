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
mod trimming;
mod validating;
pub mod wave_texture;

pub use alike::{classify, SimilarGroup};
pub use blocks::Block;
pub use changing::combined;
pub use class::Class;
pub use copies::along;
pub use envelope::{at_fraction, Envelope};
pub use joined::joined_shapes;
pub use letters::letters_of;
pub use validating::{issues, Issue, IssueKind};
