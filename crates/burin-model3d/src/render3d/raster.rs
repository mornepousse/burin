//! A picture being made, and what a line of sight meets.

use emath::Rect;

/// A picture being made: the rectangle on the screen it covers, how big a pixel of it is there,
/// and its size in pixels.
#[derive(Clone, Copy)]
pub struct Raster {
    pub rect: Rect,
    pub pw: f32,
    pub ph: f32,
    pub width: usize,
    pub height: usize,
}

impl Raster {
    pub fn new(rect: Rect, width: usize, height: usize) -> Raster {
        Raster { rect, pw: rect.width() / width as f32, ph: rect.height() / height as f32, width, height }
    }
}

/// Where a line of sight lands on the material.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub p: [f32; 3],
    /// Set on the outer sides of the material, which the height grid doesn't describe.
    pub side: Option<[f32; 3]>,
}
