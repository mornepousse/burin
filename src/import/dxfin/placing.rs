//! Entities placed in the drawing: on their layer, and through the INSERTs of the blocks they are in.

use super::entity::{entity_paths, Block, Entity};
use super::Shape;
use crate::geom::{Path, P};
use std::collections::HashMap;

/// How deep blocks within blocks are followed.
const DEEPEST_BLOCK: usize = 8;
/// The most copies an INSERT's rows and columns make.
const MOST_COPIES: usize = 10_000;

/// The placing that moves nothing: what the drawing itself is read with.
pub(super) const IDENTITY: Affine = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// [a b c d e f]: x' = a x + c y + e, y' = b x + d y + f.
type Affine = [f64; 6];

fn apply(m: &Affine, p: P) -> P {
    [m[0] * p[0] + m[2] * p[1] + m[4], m[1] * p[0] + m[3] * p[1] + m[5]]
}

/// `inner` then `outer`.
fn then(inner: &Affine, outer: &Affine) -> Affine {
    [
        outer[0] * inner[0] + outer[2] * inner[1],
        outer[1] * inner[0] + outer[3] * inner[1],
        outer[0] * inner[2] + outer[2] * inner[3],
        outer[1] * inner[2] + outer[3] * inner[3],
        outer[0] * inner[4] + outer[2] * inner[5] + outer[4],
        outer[1] * inner[4] + outer[3] * inner[5] + outer[5],
    ]
}

/// An entity's lines placed through `m`, on its own layer (one on layer 0 within a block takes the
/// INSERT's, as the DXF format says), blocks followed.
pub(super) fn place(
    e: &Entity,
    blocks: &HashMap<String, Block>,
    m: &Affine,
    outer_layer: &str,
    depth: usize,
    sag: f64,
    out: &mut Vec<Shape>,
) {
    let own = e.text(8).unwrap_or("0");
    let layer = if own == "0" || own.is_empty() { outer_layer } else { own };
    if e.kind == "INSERT" {
        if depth >= DEEPEST_BLOCK {
            return;
        }
        let Some(block) = e.text(2).and_then(|n| blocks.get(n)) else { return };
        let at = [e.num(10, 0.0), e.num(20, 0.0)];
        let (sx, sy) = (e.num(41, 1.0), e.num(42, 1.0));
        let turn = e.num(50, 0.0).to_radians();
        let (cols, rows) = (e.num(70, 1.0).max(1.0) as usize, e.num(71, 1.0).max(1.0) as usize);
        let (col_step, row_step) = (e.num(44, 0.0), e.num(45, 0.0));
        let (cos, sin) = (turn.cos(), turn.sin());
        for r in 0..rows.min(MOST_COPIES) {
            for c in 0..cols.min(MOST_COPIES / rows.max(1)) {
                // Moved to the block's base, scaled, then the copy's place in the rows, turned, then moved.
                let (dx, dy) = (c as f64 * col_step, r as f64 * row_step);
                let local: Affine = [sx, 0.0, 0.0, sy, -block.base[0] * sx + dx, -block.base[1] * sy + dy];
                let turned: Affine = [cos, sin, -sin, cos, at[0], at[1]];
                let here = then(&then(&local, &turned), m);
                for inner in &block.entities {
                    place(inner, blocks, &here, layer, depth + 1, sag, out);
                }
            }
        }
        return;
    }
    for path in entity_paths(e, sag) {
        let pts: Vec<P> = path.pts.iter().map(|p| apply(m, *p)).collect();
        out.push(Shape { layer: layer.to_string(), path: Path { pts, closed: path.closed } });
    }
}
