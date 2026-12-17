//! The outside of a walled tray: its sizes, how low the front is, and the line of the top of its sides.

use crate::geom::P;

/// The sizes of a tray: width, depth and height outside, the height of the front wall, and whether the
/// front has a wall at all. The top of the sides runs from the front's height up to the back's: straight
/// along a slope, or in stairs.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::makers) struct Frame {
    size: [f64; 3],
    front_height: f64,
    front_wall: bool,
    stairs: usize,
    level_sides: bool,
}

impl Frame {
    /// A tray with the same height all round and a wall at its front.
    pub(in crate::makers) fn flat(size: [f64; 3]) -> Frame {
        Frame { size, front_height: size[2], front_wall: true, stairs: 0, level_sides: false }
    }

    /// The same tray with its front this high, brought within the tray's height.
    pub(in crate::makers) fn lowered(self, front_height: f64) -> Frame {
        Frame { front_height: front_height.min(self.size[2]), ..self }
    }

    /// The same tray with the top of its sides level at the back's height, though its front is lower: the front wall
    /// sits below what slides over it.
    pub(in crate::makers) fn with_level_sides(self) -> Frame {
        Frame { level_sides: true, ..self }
    }

    /// The same tray with no wall at its front: its sides still start at the front's height.
    pub(in crate::makers) fn open_front(self) -> Frame {
        Frame { front_wall: false, ..self }
    }

    /// The same tray with its top in `stairs` stairs, not a slope.
    pub(in crate::makers) fn in_stairs(self, stairs: usize) -> Frame {
        Frame { stairs, ..self }
    }

    pub(in crate::makers) fn size(&self) -> [f64; 3] {
        self.size
    }

    pub(in crate::makers) fn front_height(&self) -> f64 {
        self.front_height
    }

    pub(in crate::makers) fn has_front_wall(&self) -> bool {
        self.front_wall
    }

    /// Whether the top of the sides is level.
    pub(in crate::makers) fn is_level(&self) -> bool {
        self.level_sides || self.front_height >= self.size[2]
    }

    /// The height of the lower of the two walls the dividers end in, or of the back when there is no
    /// front wall.
    pub(in crate::makers) fn lower_wall(&self) -> f64 {
        if self.front_wall {
            self.front_height
        } else {
            self.size[2]
        }
    }

    /// The top of the sides, as (distance from the front, height from the bottom), from the front to the
    /// back, for boards `t` thick: level over the front wall and the back one, between them a slope or
    /// stairs.
    pub(in crate::makers) fn top(&self, t: f64) -> Vec<P> {
        let [_, d, h] = self.size;
        let low = self.front_height.min(h);
        if self.is_level() {
            return vec![[0.0, h], [d, h]];
        }
        let (from, to) = (t, d - t);
        if self.stairs == 0 {
            return vec![[0.0, low], [from, low], [to, h], [d, h]];
        }
        let levels = self.stairs + 1;
        let mut top = vec![[0.0, low]];
        for k in 1..levels {
            let x = from + (to - from) * k as f64 / levels as f64;
            let (before, after) = (low + (h - low) * (k - 1) as f64 / self.stairs as f64, low + (h - low) * k as f64 / self.stairs as f64);
            top.extend([[x, before], [x, after]]);
        }
        top.push([d, h]);
        top
    }
}
