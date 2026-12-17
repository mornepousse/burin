//! Series: shapes made again and again, each time with other texts and values: copies with
//! variables, and plates filled from data.

pub mod box_panels;
mod codes;
mod copy_data;
mod kind_layers;
pub mod maker_pieces;
pub mod plates;
mod types;
pub mod var_copies;

pub use codes::can_be_one_size;

#[cfg(test)]
mod maker_pieces_tests;
