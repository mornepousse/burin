//! What an SVG file gives: its outlines and its pictures.

use crate::files::import::{LeftOuts, SizeDoubt};
use crate::geometry::geom::{Path, P};

/// What was found in a file: one list of outlines per drawn object.
#[derive(Debug, Default)]
pub struct SvgDrawing {
    pub objects: Vec<Vec<Path>>,
    /// Text, hidden shapes and other things that don't come in.
    pub left_out: LeftOuts,
    pub pictures: Vec<SvgPicture>,
    /// Objects the file shows only part of, through a mask.
    pub masked: usize,
    /// When the file doesn't say its real size.
    pub size_doubt: Option<SizeDoubt>,
}

/// Where a picture's pixels are.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    Inside(Vec<u8>),
    /// A file, as the drawing names it.
    File(String),
}

/// A picture in the drawing, in job units.
#[derive(Clone, Debug)]
pub struct SvgPicture {
    pub source: Source,
    pub middle: P,
    /// The place it's fitted in.
    pub size: [f64; 2],
    /// Turned anticlockwise, in degrees.
    pub angle: f64,
}
