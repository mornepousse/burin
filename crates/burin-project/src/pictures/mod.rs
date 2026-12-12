//! Pictures in a project: those placed behind the drawing, and the look of the board.

mod bitmap_ref;
mod board_picture;
mod heights;
mod image;
/// A project's own picture, written in it as base64.
mod own_bytes;
mod sorted;
mod trace;

pub use bitmap_ref::BitmapRef;
pub use board_picture::{board_colour, BoardKey, BoardPicture, OWN_LOOK};
pub use heights::{inverted_heights, picture_heights, smoothed_heights};
pub use image::Image;
pub use sorted::{sort_black_white, sort_colors, Sorted};
pub use trace::{trace_color, TraceFit};
