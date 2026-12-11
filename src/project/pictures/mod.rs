//! Pictures in a project: those placed behind the drawing, and the look of the board.

mod bitmap_ref;
mod board_picture;
mod image;
/// A project's own picture, written in it as base64.
mod own_bytes;

pub use bitmap_ref::BitmapRef;
pub use board_picture::{board_colour, BoardKey, BoardPicture, OWN_LOOK};
pub use image::Image;
