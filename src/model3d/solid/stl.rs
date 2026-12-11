//! A solid's faces cut into triangles, as a binary STL.

use super::{Flat, Solid};
use crate::geometry::geom::P;
use spade::{ConstrainedDelaunayTriangulation, Point2, Triangulation};

/// The solid's faces cut into triangles, as a binary STL.
pub fn stl_bytes(solid: &Solid) -> Vec<u8> {
    let mut triangles: Vec<[[f64; 3]; 3]> = Vec::new();
    for flat in &solid.flats {
        for [a, b, c] in flat_triangles(flat) {
            let lift = |p: P| [p[0], p[1], flat.z];
            let anticlockwise = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]) > 0.0;
            triangles.push(if anticlockwise == flat.up { [lift(a), lift(b), lift(c)] } else { [lift(a), lift(c), lift(b)] });
        }
    }
    // The walls are flat four-sided pieces, their corners turning as seen from outside.
    for wall in &solid.walls {
        for k in 1..wall.len() - 1 {
            triangles.push([wall[0], wall[k], wall[k + 1]]);
        }
    }
    let mut out = Vec::with_capacity(84 + triangles.len() * 50);
    let mut header = [0u8; 80];
    let words = b"Burin carved piece, millimetres";
    header[..words.len()].copy_from_slice(words);
    out.extend_from_slice(&header);
    out.extend_from_slice(&(triangles.len() as u32).to_le_bytes());
    for [a, b, c] in triangles {
        let (u, v) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-30);
        for v in n.map(|x| x / len).iter().chain(&a).chain(&b).chain(&c) {
            out.extend_from_slice(&(*v as f32).to_le_bytes());
        }
        out.extend_from_slice(&[0u8; 2]);
    }
    out
}

/// One flat face cut into triangles that keep every edge of its loops: a constrained Delaunay
/// triangulation of its points, of which the triangles inside are kept (reached from the left of
/// a loop's edges without crossing one).
fn flat_triangles(flat: &Flat) -> Vec<[P; 3]> {
    let mut cdt = ConstrainedDelaunayTriangulation::<Point2<f64>>::new();
    let mut loops = Vec::new();
    for l in &flat.loops {
        let handles: Vec<_> = l.iter().filter_map(|p| cdt.insert(Point2::new(p[0], p[1])).ok()).collect();
        loops.push(handles);
    }
    for h in &loops {
        for k in 0..h.len() {
            let (a, b) = (h[k], h[(k + 1) % h.len()]);
            if a != b {
                cdt.try_add_constraint(a, b);
            }
        }
    }
    // A triangle belongs to the face when its middle does: crossings of the face's loops along a
    // line to its left, odd inside. The loops' edges are filed by rows for speed.
    let edges: Vec<(P, P)> = flat.loops.iter().flat_map(|l| (0..l.len()).map(move |k| (l[k], l[(k + 1) % l.len()]))).collect();
    let (lo, hi) = edges.iter().fold((f64::MAX, f64::MIN), |(lo, hi), (a, b)| (lo.min(a[1]).min(b[1]), hi.max(a[1]).max(b[1])));
    let rows = ((edges.len() as f64).sqrt().ceil() as usize).max(1);
    let height = ((hi - lo) / rows as f64).max(crate::geometry::geom::SAME);
    let row = |y: f64| (((y - lo) / height).floor().max(0.0) as usize).min(rows - 1);
    let mut filed: Vec<Vec<usize>> = vec![Vec::new(); rows];
    for (i, (a, b)) in edges.iter().enumerate() {
        for slot in &mut filed[row(a[1].min(b[1]))..=row(a[1].max(b[1]))] {
            slot.push(i);
        }
    }
    let inside = |p: P| {
        let mut odd = false;
        for &i in &filed[row(p[1])] {
            let (a, b) = edges[i];
            if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
                odd = !odd;
            }
        }
        odd
    };
    cdt.inner_faces()
        .map(|f| {
            let v = f.vertices().map(|v| [v.position().x, v.position().y]);
            [v[0], v[1], v[2]]
        })
        .filter(|t| inside([(t[0][0] + t[1][0] + t[2][0]) / 3.0, (t[0][1] + t[1][1] + t[2][1]) / 3.0]))
        .collect()
}
