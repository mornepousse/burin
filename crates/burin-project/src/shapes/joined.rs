//! The separate lines of a drawing joined end to end before they are smoothed.

use crate::{Prim, Vector};
use burin_geometry::geom::{joined_from, Path};

/// The shapes, those that are open lines touching at their ends joined into one (the first one's
/// number, layer and the rest), each with the shapes it is made of.
pub fn joined_shapes(shapes: &[&Vector], tolerance: f64) -> Vec<(Vec<u64>, Vector)> {
    let mut out = Vec::new();
    let mut sets: Vec<Vec<&Vector>> = Vec::new();
    for v in shapes {
        if !is_open_line(v) {
            out.push((vec![v.id()], (*v).clone()));
            continue;
        }
        // Only lines on the same layer, side and sheet, of the same piece, guides or not.
        match sets.iter_mut().find(|s| alike(s[0], v)) {
            Some(set) => set.push(v),
            None => sets.push(vec![v]),
        }
    }
    for set in sets {
        let lines: Vec<Path> = set.iter().map(|v| v.paths[0].clone()).collect();
        for (path, mut from) in joined_from(lines, tolerance) {
            if let [only] = from[..] {
                if !path.closed || set[only].paths[0].closed {
                    out.push((vec![set[only].id()], set[only].clone()));
                    continue;
                }
            }
            from.sort_unstable();
            let first = set[from[0]];
            let joined = {
                let mut v = first.clone();
                v.paths = vec![path];
                v.set_prim(Prim::Free);
                v.turn = 0.0;
                v
            };
            out.push((from.into_iter().map(|k| set[k].id()).collect(), joined));
        }
    }
    out
}

fn is_open_line(v: &Vector) -> bool {
    v.members.is_empty() && v.paths.len() == 1 && !v.paths[0].closed && v.paths[0].pts.len() >= 2
}

fn alike(a: &Vector, b: &Vector) -> bool {
    (a.layer, a.face, a.sheet, a.piece, a.construction) == (b.layer, b.face, b.sheet, b.piece, b.construction)
}
