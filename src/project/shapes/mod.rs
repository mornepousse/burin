//! Changing the shapes of a drawing: copies, groups, trimming, rounding corners, combining.

mod blocks;
mod changing;
mod copies;
mod fillets;
mod groups;
mod joined;
mod letters;
mod trimming;
mod validating;
pub mod wave_texture;

pub use blocks::Block;
pub use changing::combined;
pub use copies::along;
pub use joined::joined_shapes;
pub use letters::letters_of;
pub use validating::{issues, Issue, IssueKind};
