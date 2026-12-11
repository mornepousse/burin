//! A 3D component and the height it adds at each cell.

use super::distances::{edge_distance, inside_distance, soften};
use super::{raster_mask, Combine, Grid, HeightMap, Profile, NIL32};
use crate::geometry::geom::Path;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Component {
    pub name: String,
    pub paths: Vec<Path>,
    pub profile: Profile,
    pub height: f64,
    pub base: f64,
    pub combine: Combine,
    pub visible: bool,
    /// When set, the height comes from here rather than from the outline.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<HeightMap>,
    /// Every cell of the job is part of it, even where its height is 0: the zero plane
    /// (every cell of its grid is set at 0, as holding something).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub whole: bool,
    /// The level of the model it's on (levels.rs): none yet when it has just been made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u64>,
    /// The face of a two-sided job it's on; none, it's on both.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<u8>,
    /// The file its heights were read from, and how, when nothing has changed them since.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<Box<crate::model3d::mesh::ModelFile>>,
    /// What's done to its shape beyond its profile (shaping.rs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shaping: Option<Box<crate::model3d::shaping::Shaping>>,
}

impl Default for Component {
    fn default() -> Component {
        Component {
            name: String::new(),
            paths: Vec::new(),
            profile: Profile::Flat,
            height: 0.0,
            base: 0.0,
            combine: Combine::Add,
            visible: true,
            surface: None,
            whole: false,
            level: None,
            face: None,
            file: None,
            shaping: None,
        }
    }
}

/// The height the component adds at each cell (0 outside its shape).
pub fn component_height(c: &Component, width: f64, height: f64, points: usize) -> Grid {
    let mut grid = upright_height(c, width, height, points);
    if let Some(s) = &c.shaping {
        s.lean(c, &mut grid);
    }
    grid
}

/// The same before it's faded or tilted.
fn upright_height(c: &Component, width: f64, height: f64, points: usize) -> Grid {
    let mut grid = Grid::new(width, height, points, 0.0);
    if let Some(map) = &c.surface {
        for iy in 0..grid.ny {
            for ix in 0..grid.nx {
                if let Some(v) = map.value(ix as f64 * grid.cell, iy as f64 * grid.cell) {
                    grid.data[iy * grid.nx + ix] = c.base as f32 + c.height as f32 * v;
                }
            }
        }
        return grid;
    }
    let cell = grid.cell as f32;
    let (nx, ny) = (grid.nx, grid.ny);
    let shaping = c.shaping.as_deref();
    // With outlines inside as its tops, how far up to them each place is.
    let inner =
        shaping.filter(|s| s.to_inner).map(|_| crate::model3d::shaping::outer_and_inner(&c.paths)).filter(|(_, inner)| !inner.is_empty());
    let up: Option<Vec<f32>> = inner.as_ref().map(|(outer, inner)| {
        let to_edge = inside_distance(&raster_mask(outer, nx, ny, grid.cell), nx, ny, grid.cell);
        let beyond: Vec<bool> = raster_mask(inner, nx, ny, grid.cell).iter().map(|m| !m).collect();
        let to_top = inside_distance(&beyond, nx, ny, grid.cell);
        to_edge.iter().zip(&to_top).map(|(e, t)| e / (e + t).max(NIL32)).collect()
    });
    let paths = inner.as_ref().map_or(&c.paths, |(outer, _)| outer);
    let mask = raster_mask(paths, grid.nx, grid.ny, grid.cell);
    let raw = inside_distance(&mask, grid.nx, grid.ny, grid.cell);
    let middle: Vec<f32> = raw.iter().map(|d| (d - cell * 0.5).max(0.0)).collect();
    let middle = soften(&middle, grid.nx, grid.ny);
    // Near the outline the true distance is known, so the edge falls between cells where it should.
    let edge = edge_distance(paths, grid.nx, grid.ny, grid.cell, grid.cell * 3.0);
    let widest = middle.iter().copied().fold(0.0f32, f32::max).max(NIL32);
    for (i, h) in grid.data.iter_mut().enumerate() {
        let signed = match (edge[i] < f32::MAX, mask[i]) {
            (true, true) => edge[i],
            (true, false) => -edge[i],
            (false, true) => middle[i],
            (false, false) => continue,
        };
        // A sloped rim two cells wide, centred on the outline, instead of a jump from cell to cell.
        let cover = ((signed + cell) / (2.0 * cell)).clamp(0.0, 1.0);
        if cover <= 0.0 {
            continue;
        }
        let t = up.as_ref().map_or(signed / widest, |up| up[i]).clamp(0.0, 1.0);
        let shape = match (shaping.and_then(|s| s.curve.as_ref()), c.profile) {
            (Some(curve), _) => curve.share(t),
            (None, Profile::Round) => (1.0 - (1.0 - t) * (1.0 - t)).max(0.0).sqrt(),
            (None, Profile::Angular) => t,
            (None, Profile::Flat) => 1.0,
        };
        let mut over = c.height as f32 * shape;
        if let Some(most) = shaping.and_then(|s| s.limit) {
            over = over.min(most as f32);
        }
        *h = (c.base as f32 + over) * cover;
    }
    grid
}
