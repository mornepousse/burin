//! The small types of the 3D view: what a picture is made from, in which stage, and what a line of sight meets.

use super::baked::Baked;
use super::image_key::ImageKey;
use super::wood_table::WoodTable;
use crate::model3d::relief::Grid;
use egui::{Color32, Rect};
use std::sync::Arc;

/// The last picture of the surface, and what was prepared to make it.
/// What a surface was made from, whether it is only the small copy, and whether the true surface
/// was left out for the lightest pictures.
pub(super) type BakedFor = (u64, [f64; 3], bool, u32, bool, bool, Option<[u32; 3]>);

pub(super) type WoodFor = (Option<usize>, [f64; 3], crate::ui::model::boardpicture::BoardKey);

pub(crate) struct SurfaceCache {
    pub(super) key: ImageKey,
    pub(super) baked_for: BakedFor,
    pub(super) baked: Arc<Baked>,
    pub(super) wood_for: WoodFor,
    pub(super) wood: Option<Arc<WoodTable>>,
    pub(super) texture: egui::TextureHandle,
}

pub(super) struct Finished {
    pub(super) key: ImageKey,
    pub(super) baked_for: BakedFor,
    pub(super) baked: Arc<Baked>,
    pub(super) wood_for: WoodFor,
    pub(super) wood: Option<Arc<WoodTable>>,
    pub(super) picture: egui::ColorImage,
    pub(super) seconds: f32,
}

/// Where the surface comes from.
pub(super) enum Source {
    /// Already made.
    Ready(Arc<Baked>),
    /// The small copy of a carve, while the tool moves.
    Small(Grid),
    /// All of it.
    Whole(Box<WholeSource>),
}

pub(super) enum WholeSource {
    Carved(crate::model3d::relief::Sim),
    Grid(Grid),
}

/// How far along a picture is.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Stage {
    /// Small, while the view moves.
    Moving,
    /// Every pixel, from the grid alone: much quicker, and already free of the small copy's blur.
    First,
    /// As good as the chosen quality asks.
    Last,
}

/// One stage of a picture, part made.
pub(super) struct Pass {
    pub(super) stage: Stage,
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) samples: usize,
    pub(super) refine: usize,
    pub(super) out: Vec<Color32>,
    /// The picture before its edges were looked at again, once that has begun.
    pub(super) first: Option<Vec<Color32>>,
    pub(super) row: usize,
}

/// A picture being made: the rectangle on the screen it covers, how big a pixel of it is there,
/// and its size in pixels.
#[derive(Clone, Copy)]
pub(super) struct Raster {
    pub(super) rect: Rect,
    pub(super) pw: f32,
    pub(super) ph: f32,
    pub(super) width: usize,
    pub(super) height: usize,
}

impl Raster {
    pub(super) fn new(rect: Rect, width: usize, height: usize) -> Raster {
        Raster { rect, pw: rect.width() / width as f32, ph: rect.height() / height as f32, width, height }
    }
}

/// Where a line of sight lands on the material.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Hit {
    pub(super) p: [f32; 3],
    /// Set on the outer sides of the material, which the height grid doesn't describe.
    pub(super) side: Option<[f32; 3]>,
}
