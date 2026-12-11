//! Heights put together, and which cells hold something.

use super::{component_height, Combine, Component, Grid};

/// Heights put together, and which cells hold something.
pub(crate) struct Combined {
    pub(crate) grid: Grid,
    pub(crate) holds: Vec<bool>,
}

impl Combined {
    /// The visible ones of these components, in order.
    pub(crate) fn of<'a>(components: impl Iterator<Item = &'a Component>, width: f64, height: f64, points: usize) -> Option<Combined> {
        let grid = Grid::new(width, height, points, 0.0);
        let mut out = Combined { holds: vec![false; grid.data.len()], grid };
        let mut any = false;
        for c in components.filter(|c| c.visible) {
            let g = component_height(c, width, height, points);
            any = true;
            out.put(c.combine, g.data.iter().map(|v| (*v != 0.0 || c.whole).then_some(*v)));
        }
        any.then_some(out)
    }

    /// Puts one more layer of heights over these; none where it has nothing.
    pub(crate) fn put(&mut self, how: Combine, heights: impl Iterator<Item = Option<f32>>) {
        for ((o, v), held) in self.grid.data.iter_mut().zip(heights).zip(self.holds.iter_mut()) {
            let Some(v) = v else { continue };
            *o = match (how, *held) {
                (Combine::Add, _) => *o + v,
                (Combine::Subtract, true) => *o - v,
                (Combine::Subtract, false) => (*o - v).max(0.0),
                (Combine::Merge, true) => o.max(v),
                (Combine::Low, true) => o.min(v),
                (Combine::Merge | Combine::Low, false) => v,
            };
            *held |= how != Combine::Subtract;
        }
    }
}
