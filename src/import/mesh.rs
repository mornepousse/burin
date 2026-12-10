//! Triangles of a 3D model from a file: which side of it is up, and the separate pieces it's made of.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub type Triangle = [[f32; 3]; 3];

/// The side of a model that faces up when it's read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Up {
    #[default]
    Top,
    Bottom,
    Front,
    Back,
    Left,
    Right,
}

impl Up {
    /// Every side a model can be laid on.
    pub const ALL: [Up; 6] = [Up::Top, Up::Bottom, Up::Front, Up::Back, Up::Left, Up::Right];

    /// Where a point goes when the model is laid with this side up.
    fn lay(self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        match self {
            Up::Top => [x, y, z],
            Up::Bottom => [x, -y, -z],
            Up::Front => [x, z, -y],
            Up::Back => [-x, z, y],
            Up::Left => [-y, z, -x],
            Up::Right => [y, z, x],
        }
    }
}

/// How a model was read from its file, to read it again the same way.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ModelFile {
    pub file: String,
    pub up: Up,
    /// Turned anticlockwise seen from above, in degrees.
    pub turn: f64,
    /// The only one of its pieces kept, largest first; none, all of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub piece: Option<usize>,
    #[serde(default)]
    pub smooth: usize,
    /// Its size as laid, in the file's own units.
    pub size: [f64; 3],
}

/// The model laid with a side up, then turned by `turn` degrees seen from above.
pub fn laid(tris: &[Triangle], up: Up, turn: f64) -> Vec<Triangle> {
    // A quarter turn lands exactly, with no crumbs of rounding.
    let (s, c) = match turn.rem_euclid(360.0) {
        0.0 => (0.0, 1.0),
        90.0 => (1.0, 0.0),
        180.0 => (0.0, -1.0),
        270.0 => (-1.0, 0.0),
        t => (t.to_radians().sin() as f32, t.to_radians().cos() as f32),
    };
    let put = |p: [f32; 3]| {
        let [x, y, z] = up.lay(p);
        [x * c - y * s, x * s + y * c, z]
    };
    tris.iter().map(|t| t.map(put)).collect()
}

/// The box round the triangles whose numbers make sense: its lowest corner and its highest.
pub fn bounds(tris: &[Triangle]) -> Option<([f32; 3], [f32; 3])> {
    let mut out: Option<([f32; 3], [f32; 3])> = None;
    for p in tris.iter().filter(|t| t.iter().flatten().all(|v| v.is_finite())).flatten() {
        let (lo, hi) = out.get_or_insert((*p, *p));
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    out
}

/// The separate pieces of a model: the triangles joined to one another by a corner, each piece as
/// places in `tris`, the one with the biggest box first.
pub fn pieces(tris: &[Triangle]) -> Vec<Vec<usize>> {
    // Corners at the same place are the same corner; 0 and -0 too.
    let key = |p: &[f32; 3]| p.map(|v| if v == 0.0 { 0 } else { v.to_bits() });
    let mut parent: Vec<usize> = (0..tris.len()).collect();
    let mut seen: HashMap<[u32; 3], usize> = HashMap::new();
    for (i, t) in tris.iter().enumerate() {
        for p in t {
            let other = *seen.entry(key(p)).or_insert(i);
            let (a, b) = (root(&mut parent, i), root(&mut parent, other));
            parent[a.max(b)] = a.min(b);
        }
    }
    let mut groups: HashMap<usize, Vec<usize>> = HashMap::new();
    for i in 0..tris.len() {
        groups.entry(root(&mut parent, i)).or_default().push(i);
    }
    let mut out: Vec<(f64, Vec<usize>)> = groups
        .into_values()
        .map(|g| {
            let own: Vec<Triangle> = g.iter().map(|i| tris[*i]).collect();
            let size = bounds(&own).map_or(0.0, |(lo, hi)| (0..3).map(|k| ((hi[k] - lo[k]) as f64).powi(2)).sum());
            (size, g)
        })
        .collect();
    // In the file's order when they're as big.
    out.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1[0].cmp(&b.1[0])));
    out.into_iter().map(|(_, g)| g).collect()
}

fn root(parent: &mut [usize], mut k: usize) -> usize {
    while parent[k] != k {
        parent[k] = parent[parent[k]];
        k = parent[k];
    }
    k
}

/// The triangles of an OBJ file; a face with more corners is cut into triangles from its first.
pub fn parse_obj(text: &str) -> Vec<Triangle> {
    let mut points: Vec<[f32; 3]> = Vec::new();
    let mut out = Vec::new();
    // A long line goes on after a backslash.
    for line in text.replace("\\\r\n", " ").replace("\\\n", " ").lines() {
        let mut words = line.split_whitespace();
        match words.next() {
            Some("v") => {
                let v: Vec<f32> = words.filter_map(|w| w.parse().ok()).collect();
                if let [x, y, z, ..] = v[..] {
                    points.push([x, y, z]);
                }
            }
            Some("f") => {
                // Counted from 1, or backwards from the last point read.
                let corners: Vec<[f32; 3]> = words
                    .filter_map(|w| {
                        let k: i64 = w.split('/').next()?.parse().ok()?;
                        let at = if k < 0 { points.len() as i64 + k } else { k - 1 };
                        points.get(usize::try_from(at).ok()?).copied()
                    })
                    .collect();
                for k in 2..corners.len() {
                    out.push([corners[0], corners[k - 1], corners[k]]);
                }
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_is_laid_with_any_side_up() {
        let p = [1.0, 2.0, 3.0];
        let one = |up| laid(&[[p; 3]], up, 0.0)[0][0];
        assert_eq!(one(Up::Bottom), [1.0, -2.0, -3.0]);
        // The side that was up, toward the front, now faces back up.
        assert_eq!(one(Up::Front)[2], -2.0);
        assert_eq!(one(Up::Back)[2], 2.0);
        assert_eq!(one(Up::Left)[2], -1.0);
        assert_eq!(one(Up::Right)[2], 1.0);
        assert_eq!(laid(&[[p; 3]], Up::Top, 90.0)[0][0], [-2.0, 1.0, 3.0]);
        // None of them turns the model inside out.
        let t = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        for up in Up::ALL {
            let [a, b, c] = laid(&[t], up, 0.0)[0];
            let (u, v): (Vec<f32>, Vec<f32>) = ((0..3).map(|k| b[k] - a[k]).collect(), (0..3).map(|k| c[k] - a[k]).collect());
            let normal = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            assert_eq!(normal, up.lay([0.0, 0.0, 1.0]), "{up:?}");
        }
    }

    #[test]
    fn separate_pieces_are_told_apart() {
        let tri = |x: f32, s: f32| [[x, 0.0, 0.0], [x + s, 0.0, 0.0], [x, s, 0.0]];
        let joined = [[1.0, 0.0, 0.0], [2.0, 0.0, 0.0], [1.0, -1.0, 0.0]];
        let found = pieces(&[tri(0.0, 1.0), tri(10.0, 5.0), joined]);
        assert_eq!(found, [vec![1], vec![0, 2]]);
        assert!(pieces(&[]).is_empty());
    }

    #[test]
    fn an_obj_file_is_read() {
        let text = "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nvn 0 0 1\nf 1//1 2//1 \\\n3//1 4//1\nf -1 -2 99\n";
        let tris = parse_obj(text);
        assert_eq!(tris.len(), 2);
        assert_eq!(tris[1], [[0.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]]);
    }
}
