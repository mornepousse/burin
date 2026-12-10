//! What an SVG file gives: its outlines and its pictures.

use crate::geom::{Path, P};

/// What was found in a file: one list of outlines per drawn object.
#[derive(Debug)]
pub struct SvgDrawing {
    pub objects: Vec<Vec<Path>>,
    /// Text, pictures and other things that have no outline to read.
    pub skipped: usize,
    pub pictures: Vec<SvgPicture>,
    /// Objects the file shows only part of, through a mask.
    pub masked: usize,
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
