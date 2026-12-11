//! What moves as one when shapes are lined up, spaced or nested.

use crate::geometry::geom::{self, P};
use crate::project::{Doc, Vector};

/// Shapes that move as one, with the box around them.
pub struct Block {
    pub ids: Vec<u64>,
    pub lo: P,
    pub hi: P,
}

impl Doc {
    /// Copies of these shapes, in this order.
    pub fn shapes_in_order(&self, ids: &[u64]) -> Vec<Vector> {
        ids.iter().filter_map(|id| self.vectors.iter().find(|v| v.id == *id).cloned()).collect()
    }

    /// What these shapes move as: each on its own, but a whole piece only once, by the box around
    /// all of it. Shapes in the piece `within`, or any when `alone`, are arranged inside their
    /// piece and move alone.
    pub fn blocks(&self, items: &[Vector], within: Option<u64>, alone: bool) -> Vec<Block> {
        let mut done = Vec::new();
        let mut blocks = Vec::new();
        for v in items {
            let ids = match v.piece.filter(|p| !alone && Some(*p) != within) {
                Some(piece) if done.contains(&piece) => continue,
                Some(piece) => {
                    done.push(piece);
                    self.vectors.iter().filter(|o| o.piece == Some(piece)).map(|o| o.id).collect()
                }
                None => vec![v.id],
            };
            let lines = self.vectors.iter().filter(|o| ids.contains(&o.id)).flat_map(|o| o.paths.iter());
            if let Some((lo, hi)) = geom::bbox(lines) {
                blocks.push(Block { ids, lo, hi });
            }
        }
        blocks
    }

    /// What moves when lining up with the last selected: each shape by its own box, or all of them
    /// by the box around them, so they stay as they are to each other. A shape in the same piece as
    /// the last one is arranged inside that piece, so it moves alone.
    pub fn blocks_to_align(&self, items: &[Vector], together: bool, alone: bool) -> Vec<Block> {
        let within = items.last().and_then(|v| v.piece);
        let mut blocks = self.blocks(&items[..items.len() - 1], within, alone);
        if together {
            let lo = blocks.iter().fold([f64::MAX; 2], |m, b| [m[0].min(b.lo[0]), m[1].min(b.lo[1])]);
            let hi = blocks.iter().fold([f64::MIN; 2], |m, b| [m[0].max(b.hi[0]), m[1].max(b.hi[1])]);
            for block in &mut blocks {
                (block.lo, block.hi) = (lo, hi);
            }
        }
        blocks
    }
}
