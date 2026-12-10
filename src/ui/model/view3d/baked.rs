//! The surface made ready for drawing: its heights, its slopes and the light on each cell.

use super::KEY_LIGHT;
use crate::model3d::relief::Grid;
use crate::model3d::render3d::{box_blur, lit, par_rows, shrunk};

/// How wide, in cells, the nearer of the two rings is that tell how hollow a spot is.
const NEAR_RING: usize = 6;
/// How wide, in cells, the farther of the two rings is.
const FAR_RING: usize = 30;

/// How much the true surface may cost: the share of the surface it is needed on times the moves
/// each look-up goes through. Past this a picture would take many seconds, as for a whole 3D finish,
/// and the grid draws those parts. Upright walls show the most, so they get more.
const MOST_SHAPE_WORK: f32 = 8.0;
/// The same limit for upright walls, in the same measure as `MOST_SHAPE_WORK`.
const MOST_WALL_WORK: f32 = 30.0;
/// Even a little of it is too slow when each look-up goes through this many moves.
pub(super) const MOST_CROWDING: f32 = 150.0;

/// How far along the light's beam a cast shadow is looked for, in cells of the shading grid.
const SHADOW_REACH: [f32; 16] = [1.0, 2.0, 3.0, 4.0, 6.0, 8.0, 11.0, 15.0, 20.0, 27.0, 36.0, 48.0, 64.0, 85.0, 113.0, 150.0];

/// How many cells the soft part of the light is worked out on, however fine the surface is.
pub(super) const SHADE_CELLS: usize = 1_000_000;

/// The surface ready for drawing: its heights, and what its lighting is worked out from.
pub(super) struct Baked {
    pub(super) nx: usize,
    pub(super) ny: usize,
    pub(super) cell: f32,
    pub(super) w: f32,
    pub(super) h: f32,
    z: Vec<f32>,
    /// Average height nearby and further out, and shadow, on a grid of its own that is never very
    /// large. Empty for a flat surface. All of these vary smoothly, so walls are shaded without stripes.
    pub(super) shade: Vec<[f32; 3]>,
    shade_nx: usize,
    shade_ny: usize,
    shade_cell: f32,
    /// The cells where the true surface is worked out from the tool's moves, not read from the grid.
    pub(super) walls: Vec<bool>,
    pub(super) cuts: Option<crate::model3d::relief::CutIndex>,
    pub(super) z_max: f32,
    pub(super) floor: f32,
}

impl Baked {
    /// `top` is the height of the material's top in the grid; heights end up 0 there. `walls` marks
    /// the cells whose slope only stands for an upright wall.
    #[cfg(test)]
    pub(super) fn new(g: &Grid, carved: Option<&crate::model3d::relief::Sim>, top: f32, thick: f32, w: f32, h: f32) -> Baked {
        Baked::lit_by(g, carved, top, thick, w, h, Some(KEY_LIGHT))
    }

    /// `shadow_light` is the light that casts shadows; none when shadows are off.
    pub(super) fn lit_by(
        g: &Grid,
        carved: Option<&crate::model3d::relief::Sim>,
        top: f32,
        thick: f32,
        w: f32,
        h: f32,
        shadow_light: Option<[f32; 3]>,
    ) -> Baked {
        let (nx, ny, cell) = (g.nx, g.ny, g.cell as f32);
        let floor = -thick;
        let z: Vec<f32> = g.data.iter().map(|v| (v - top).max(floor)).collect();
        let cuts = carved.and_then(crate::model3d::relief::CutIndex::build);
        let walls = cells_of_true_shape(cuts.as_ref(), carved);
        let z_max = z.iter().copied().fold(f32::MIN, f32::max);
        let z_min = z.iter().copied().fold(f32::MAX, f32::min);
        // Soft light doesn't need every cell: on a fine surface it comes from a smaller copy.
        let shrink = (((nx * ny) as f32 / SHADE_CELLS as f32).sqrt().ceil() as usize).max(1);
        let (sx, sy) = ((nx - 1) / shrink + 1, (ny - 1) / shrink + 1);
        let shade_cell = cell * shrink as f32;
        let mut shade = Vec::new();
        if z_max - z_min > 1e-6 {
            let small = shrunk(&z, nx, ny, shrink, sx, sy);
            let near = box_blur(&small, sx, sy, NEAR_RING);
            let far = box_blur(&small, sx, sy, FAR_RING);
            let light = shadow_light.unwrap_or(KEY_LIGHT);
            let shadows = cast_shadows(&small, (sx, sy), z_max, shade_cell, light, shadow_light.is_some());
            let shadows = box_blur(&shadows, sx, sy, 2);
            shade = (0..small.len()).map(|i| [near[i], far[i], shadows[i]]).collect();
        }
        Baked { nx, ny, cell, w, h, z, shade, shade_nx: sx, shade_ny: sy, shade_cell, walls, cuts, z_max, floor }
    }

    /// A much smaller copy, quick enough to make afresh at every frame while the tool is moving.
    #[cfg(test)]
    pub(super) fn quick(g: &Grid, top: f32, thick: f32, w: f32, h: f32) -> Baked {
        Baked::quick_lit(g, top, thick, w, h, Some(KEY_LIGHT))
    }

    pub(super) fn quick_lit(g: &Grid, top: f32, thick: f32, w: f32, h: f32, shadow_light: Option<[f32; 3]>) -> Baked {
        let shrink = (((g.nx * g.ny) as f32 / SHADE_CELLS as f32).sqrt().ceil() as usize).max(1);
        if shrink == 1 {
            return Baked::lit_by(g, None, top, thick, w, h, shadow_light);
        }
        let (sx, sy) = ((g.nx - 1) / shrink + 1, (g.ny - 1) / shrink + 1);
        let small = Grid { nx: sx, ny: sy, cell: g.cell * shrink as f64, data: shrunk(&g.data, g.nx, g.ny, shrink, sx, sy) };
        Baked::lit_by(&small, None, top, thick, w, h, shadow_light)
    }

    /// Whether a wall runs through this square of the grid.
    fn near_wall(&self, i: usize) -> bool {
        !self.walls.is_empty() && (self.walls[i] || self.walls[i + 1] || self.walls[i + self.nx] || self.walls[i + self.nx + 1])
    }

    /// Which cell a position falls in, and how far across it.
    fn locate(&self, x: f32, y: f32) -> (usize, f32, f32) {
        let fx = (x / self.cell).clamp(0.0, (self.nx - 1) as f32);
        let fy = (y / self.cell).clamp(0.0, (self.ny - 1) as f32);
        let (ix, iy) = ((fx as usize).min(self.nx - 2), (fy as usize).min(self.ny - 2));
        (iy * self.nx + ix, fx - ix as f32, fy - iy as f32)
    }

    pub(super) fn height(&self, x: f32, y: f32) -> f32 {
        let (i, ..) = self.locate(x, y);
        if let (Some(cuts), true) = (&self.cuts, self.near_wall(i)) {
            return cuts.surface(x, y).0.max(self.floor);
        }
        self.raw_height(x, y)
    }

    /// The height from the grid alone, as the slopes standing for walls really are.
    pub(super) fn raw_height(&self, x: f32, y: f32) -> f32 {
        let (i, tx, ty) = self.locate(x, y);
        let v = &self.z;
        let low = v[i] * (1.0 - tx) + v[i + 1] * tx;
        let high = v[i + self.nx] * (1.0 - tx) + v[i + self.nx + 1] * tx;
        low * (1.0 - ty) + high * ty
    }

    /// The light at a point on the surface, from its true height rather than its cell's.
    #[cfg(test)]
    pub(super) fn brightness(&self, x: f32, y: f32, z: f32) -> f32 {
        self.brightness_of(x, y, z, true, KEY_LIGHT)
    }

    /// `exact` is the true surface; without it, what the grid says, much quicker while things move.
    pub(super) fn brightness_of(&self, x: f32, y: f32, z: f32, exact: bool, key: [f32; 3]) -> f32 {
        if self.shade.is_empty() {
            return 1.0;
        }
        let fx = (x / self.shade_cell).clamp(0.0, (self.shade_nx - 1) as f32);
        let fy = (y / self.shade_cell).clamp(0.0, (self.shade_ny - 1) as f32);
        let (ix, iy) = ((fx as usize).min(self.shade_nx.saturating_sub(2)), (fy as usize).min(self.shade_ny.saturating_sub(2)));
        let (tx, ty) = (fx - ix as f32, fy - iy as f32);
        let s = iy * self.shade_nx + ix;
        let (a, b, c, e) = (self.shade[s], self.shade[s + 1], self.shade[s + self.shade_nx], self.shade[s + self.shade_nx + 1]);
        let mix: [f32; 3] = std::array::from_fn(|k| (a[k] * (1.0 - tx) + b[k] * tx) * (1.0 - ty) + (c[k] * (1.0 - tx) + e[k] * tx) * ty);
        let [near, far, mut shadow] = mix;
        // Nothing can shade the very top: this only comes from the softening of what is beside it.
        if z >= self.z_max - 1e-4 {
            shadow = 0.0;
        }
        // The slope here, over a little more than a cell so that walls are shaded without stripes.
        let d = self.cell * 1.5;
        let (i, ..) = self.locate(x, y);
        let wall_cuts = self.cuts.as_ref().filter(|_| exact && self.near_wall(i));
        let (gx, gy) = match wall_cuts {
            Some(cuts) => {
                let (here, level) = cuts.surface(x, y);
                let close = (self.cell * 0.05).max((self.z_max - self.floor) / 400.0);
                if (z - here.max(self.floor)).abs() > close {
                    // On the wall itself, facing the tool that made it.
                    let facing = cuts.wall_facing(x, y, z).unwrap_or([0.0, 0.0]);
                    (-facing[0] * 30.0, -facing[1] * 30.0)
                } else if level {
                    (0.0, 0.0)
                } else {
                    // The shape of a pointed or round tool.
                    let e = self.cell * 0.25;
                    let slope = |after: f32, before: f32| ((after - before) / (2.0 * e)).clamp(-6.0, 6.0);
                    (slope(cuts.surface(x + e, y).0, cuts.surface(x - e, y).0), slope(cuts.surface(x, y + e).0, cuts.surface(x, y - e).0))
                }
            }
            None => {
                // Away from a wall, but perhaps within reach of one: its slope is no part of this surface.
                let beside = |px: f32, py: f32| {
                    let (q, ..) = self.locate(px, py);
                    (!exact || !self.near_wall(q)).then(|| self.raw_height(px, py))
                };
                let slope = |after: Option<f32>, before: Option<f32>| match (after, before) {
                    (Some(a), Some(b)) => (a - b) / (2.0 * d),
                    (Some(a), None) => (a - z) / d,
                    (None, Some(b)) => (z - b) / d,
                    (None, None) => 0.0,
                };
                (slope(beside(x + d, y), beside(x - d, y)), slope(beside(x, y + d), beside(x, y - d)))
            }
        };
        let len = (gx * gx + gy * gy + 1.0).sqrt();
        let hollow_near = (near - z).max(0.0) / (NEAR_RING as f32 * self.shade_cell);
        let hollow_far = (far - z).max(0.0) / (FAR_RING as f32 * self.shade_cell);
        let open = (1.0 / (1.0 + 0.9 * hollow_near + 1.4 * hollow_far)).max(0.35);
        lit([-gx / len, -gy / len, 1.0 / len], open, shadow, key).min(1.3)
    }

    /// Nothing is left here: the tool went right through.
    pub(super) fn is_air(&self, height: f32) -> bool {
        height <= self.floor + (-self.floor * 1e-3).max(1e-5)
    }
}

/// Which cells have their true shape worked out from the moves that cut them: upright walls, and
/// the shapes tools leave. Worked out only where a picture stays quick; the grid does for the rest.
fn cells_of_true_shape(cuts: Option<&crate::model3d::relief::CutIndex>, carved: Option<&crate::model3d::relief::Sim>) -> Vec<bool> {
    match (cuts, carved) {
        (Some(c), Some(s)) => {
            let share = |kind: u8| s.walls.iter().filter(|w| **w == kind).count() as f32 / s.walls.len().max(1) as f32;
            let (walls_work, shapes_work) =
                (share(crate::model3d::relief::WALL) * c.crowding, share(crate::model3d::relief::SHAPED) * c.crowding);
            let walls = walls_work <= MOST_WALL_WORK && c.crowding <= MOST_CROWDING;
            let shapes = walls && walls_work + shapes_work <= MOST_SHAPE_WORK;
            s.walls
                .iter()
                .map(|w| (walls && *w == crate::model3d::relief::WALL) || (shapes && *w == crate::model3d::relief::SHAPED))
                .collect()
        }
        _ => Vec::new(),
    }
}

/// How much each cell of the small copy of the surface (`size` cells across and down) lies in a
/// cast shadow, from 0 to 1: follows the light from each spot, and anything higher than its beam
/// casts a shadow. All 0 when shadows are off (`casts` false).
fn cast_shadows(small: &[f32], size: (usize, usize), z_max: f32, shade_cell: f32, light: [f32; 3], casts: bool) -> Vec<f32> {
    let (sx, sy) = size;
    let flat_xy = light[0].hypot(light[1]);
    let (sun_x, sun_y, rise) = (light[0] / flat_xy, light[1] / flat_xy, light[2] / flat_xy);
    let z_ref = small;
    let mut shadows = vec![0f32; small.len()];
    par_rows(&mut shadows, sx, |y, row| {
        if !casts {
            return;
        }
        let at = |ix: i64, iy: i64| z_ref[iy.clamp(0, sy as i64 - 1) as usize * sx + ix.clamp(0, sx as i64 - 1) as usize];
        for (x, out) in row.iter_mut().enumerate() {
            let here = z_ref[y * sx + x];
            if here >= z_max - 1e-6 {
                continue;
            }
            let mut shadow = 0f32;
            for s in SHADOW_REACH {
                let climb = rise * s * shade_cell;
                if here + climb > z_max {
                    break;
                }
                let block = at(x as i64 + (sun_x * s).round() as i64, y as i64 + (sun_y * s).round() as i64);
                let over = block - (here + climb);
                if over > 0.0 {
                    shadow = shadow.max(over / (0.2 * s * shade_cell + shade_cell));
                }
            }
            *out = shadow.min(1.0);
        }
    });
    shadows
}
