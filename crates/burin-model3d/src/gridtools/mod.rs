//! What the Model menu's tools work out on a grid of heights: embossing, a tile repeated as a
//! texture, a vector turned or spun, draft added to walls, slices, a ball's offset, smoothing, the
//! outline of where a grid stands, a grid split in two by a vector.

mod draft;
mod emboss;
mod offset;
mod outline;
mod slices;
mod smoothing;
mod split;
#[cfg(test)]
mod tests;
mod texture;
mod turning;

pub use draft::{draft_grid, DRAFT_MOST, DRAFT_REACH};
pub use emboss::{emboss_grids, emboss_heights, EmbossForm, EMBOSS_SCALE_LEAST, EMBOSS_SCALE_MOST};
pub use offset::offset_grid;
pub use outline::{outline_of, section_path, surface_from};
pub use slices::{board_bands, slice_bands, slice_of, MOST_SLICES};
pub use smoothing::smoothed;
pub use split::split_parts;
pub use texture::{texture_grid, TextureForm, TEXTURE_MOST, TEXTURE_SPACING_LEAST};
pub use turning::turned_grid;
