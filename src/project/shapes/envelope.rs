//! The four-cornered frame that distorts what is inside it.

use super::Shapes;
use crate::geometry::geom::{self, Path, P};
use crate::project::Prim;

/// How many divisions each way the lattice a component is bent through has.
const LATTICE: usize = 100;

/// A distortion in progress: the shapes as they were and the box they came from.
#[derive(Clone, Debug)]
pub struct Envelope {
    pub orig: Vec<(u64, Vec<Path>)>,
    pub lo: P,
    pub hi: P,
    /// Bottom left, bottom right, top right, top left.
    pub corners: [P; 4],
    pub curves: Option<(Vec<P>, Vec<P>)>,
    /// How far the box is turned, in degrees.
    pub angle: f64,
    /// A component being distorted, and its heights before.
    pub component: Option<(usize, crate::model3d::relief::Grid)>,
}

impl Envelope {
    /// The bottom and top lines of an envelope on curves: one curve chosen is the bottom, with the
    /// top as far above it as the box from `lo` to `hi` is tall; of two, the lower is the bottom.
    pub fn between(shapes: &Shapes, curves: &[u64], lo: P, hi: P) -> Option<(Vec<P>, Vec<P>)> {
        // Both curves were checked to be one open line each when the selection was sorted out.
        let route = |id: u64| shapes.iter().find(|v| v.id == id).and_then(|v| v.paths.first()).map_or_else(Vec::new, route_of);
        match curves {
            [c] => {
                let bottom = route(*c);
                let up = hi[1] - lo[1];
                let top: Vec<P> = bottom.iter().map(|p| [p[0], p[1] + up]).collect();
                Some((bottom, top))
            }
            [a, b] => {
                let (mut first, mut second) = (route(*a), route(*b));
                let mean = |r: &[P]| r.iter().map(|p| p[1]).sum::<f64>() / r.len() as f64;
                if mean(&first) > mean(&second) {
                    std::mem::swap(&mut first, &mut second);
                }
                // Both run the same way, left to right, whichever way they were drawn.
                for r in [&mut first, &mut second] {
                    if r[0][0] > r[r.len() - 1][0] {
                        r.reverse();
                    }
                }
                Some((first, second))
            }
            _ => None,
        }
    }

    /// Shapes as they are in the box from `lo` to `hi`, with points added so they can bend.
    pub fn ready_to_bend(shapes: &Shapes, ids: &[u64], lo: P, hi: P) -> Vec<(u64, Vec<Path>)> {
        let step = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(geom::NEAR) / 48.0;
        shapes.iter().filter(|v| ids.contains(&v.id)).map(|v| (v.id, v.paths.iter().map(|p| densify(p, step)).collect())).collect()
    }

    /// Reshapes the shapes from their originals and the envelope as it is now.
    pub fn bend(&self, shapes: &mut Shapes) {
        for (id, paths) in &self.orig {
            if let Some(v) = shapes.iter_mut().find(|v| v.id == *id) {
                v.paths = paths.iter().map(|p| Path { pts: p.pts.iter().map(|q| self.map(*q)).collect(), closed: p.closed }).collect();
                v.prim = Prim::Free;
            }
        }
    }

    pub fn map(&self, p: P) -> P {
        let p = crate::project::spun(p, -self.angle);
        let (w, h) = ((self.hi[0] - self.lo[0]).max(geom::SAME), (self.hi[1] - self.lo[1]).max(geom::SAME));
        let (u, v) = ((p[0] - self.lo[0]) / w, (p[1] - self.lo[1]) / h);
        let (bottom, top) = match &self.curves {
            Some((b, t)) => (at_fraction(b, u), at_fraction(t, u)),
            None => {
                let [a, b, c, d] = self.corners;
                ([a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u], [d[0] + (c[0] - d[0]) * u, d[1] + (c[1] - d[1]) * u])
            }
        };
        [bottom[0] + (top[0] - bottom[0]) * v, bottom[1] + (top[1] - bottom[1]) * v]
    }

    pub fn has_handles(&self) -> bool {
        self.curves.is_none()
    }

    /// Where the bottom and top edges are at a fraction across.
    fn edges(&self, u: f64) -> (P, P) {
        match &self.curves {
            Some((b, t)) => (at_fraction(b, u), at_fraction(t, u)),
            None => {
                let [a, b, c, d] = self.corners;
                ([a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u], [d[0] + (c[0] - d[0]) * u, d[1] + (c[1] - d[1]) * u])
            }
        }
    }

    /// A component's heights carried into the envelope: each cell spread to where the envelope puts it, finely
    /// enough that a stretched envelope leaves no gaps.
    pub fn warp(&self, src: &crate::model3d::relief::Grid) -> crate::model3d::relief::Grid {
        let (nx, ny, cell) = (src.nx, src.ny, src.cell);
        let (w, h) = ((self.hi[0] - self.lo[0]).max(geom::SAME), (self.hi[1] - self.lo[1]).max(geom::SAME));
        let mut out = crate::model3d::relief::Grid { data: vec![0.0; nx * ny], ..src.clone() };
        let k = self.samples_per_cell(w, h);
        let (ix0, ix1) = (((self.lo[0] / cell).floor().max(0.0)) as usize, (((self.hi[0] / cell).ceil() as usize) + 1).min(nx));
        let (iy0, iy1) = (((self.lo[1] / cell).floor().max(0.0)) as usize, (((self.hi[1] / cell).ceil() as usize) + 1).min(ny));
        let lattice = self.lattice();
        for iy in iy0..iy1 {
            for ix in ix0..ix1 {
                let height = src.data[iy * nx + ix];
                if height <= 0.0 {
                    continue;
                }
                for sy in 0..k {
                    let y = iy as f64 * cell - cell / 2.0 + (sy as f64 + 0.5) / k as f64 * cell;
                    let v = (y - self.lo[1]) / h;
                    for sx in 0..k {
                        let x = ix as f64 * cell - cell / 2.0 + (sx as f64 + 0.5) / k as f64 * cell;
                        let p = lattice_place(&lattice, (x - self.lo[0]) / w, v);
                        let (qx, qy) = ((p[0] / cell).round(), (p[1] / cell).round());
                        if qx >= 0.0 && qy >= 0.0 && (qx as usize) < nx && (qy as usize) < ny {
                            let d = &mut out.data[qy as usize * nx + qx as usize];
                            *d = d.max(height);
                        }
                    }
                }
            }
        }
        out
    }

    /// How many samples a cell takes each way, from how much the envelope stretches its box of
    /// `w` by `h`.
    fn samples_per_cell(&self, w: f64, h: f64) -> usize {
        // How much the envelope stretches the box, for how many samples a cell takes.
        let mut reach = [0.0f64; 2];
        for (i, j) in [(0, 1), (3, 2)] {
            reach[0] = reach[0].max((self.corners[j][0] - self.corners[i][0]).hypot(self.corners[j][1] - self.corners[i][1]) / w);
        }
        for (i, j) in [(0, 3), (1, 2)] {
            reach[1] = reach[1].max((self.corners[j][0] - self.corners[i][0]).hypot(self.corners[j][1] - self.corners[i][1]) / h);
        }
        let stretch = match &self.curves {
            Some((b, t)) => {
                let length = |r: &[P]| r.windows(2).map(|q| (q[1][0] - q[0][0]).hypot(q[1][1] - q[0][1])).sum::<f64>();
                let tall = b.iter().zip(t.iter()).map(|(p, q)| (q[1] - p[1]).abs()).fold(h, f64::max);
                (length(b).max(length(t)) / w).max(tall / h)
            }
            None => reach[0].max(reach[1]),
        };
        ((2.0 * stretch).ceil() as usize).clamp(2, 8)
    }

    /// The envelope worked out at the points of the lattice, row by row.
    fn lattice(&self) -> Vec<P> {
        // A component is bent through a lattice of 100 by 100 over its box:
        // the envelope is worked out at its points, and each place between them is blended.
        let n = LATTICE;
        (0..=n)
            .flat_map(|j| (0..=n).map(move |i| (i, j)))
            .map(|(i, j)| {
                let (bottom, top) = self.edges(i as f64 / n as f64);
                let v = j as f64 / n as f64;
                [bottom[0] + (top[0] - bottom[0]) * v, bottom[1] + (top[1] - bottom[1]) * v]
            })
            .collect()
    }
}

/// Where the lattice puts the place `u`, `v` of the box (each from 0 to 1), blended between its points.
fn lattice_place(lattice: &[P], u: f64, v: f64) -> P {
    let n = LATTICE;
    let (fu, fv) = (u.clamp(0.0, 1.0) * n as f64, v.clamp(0.0, 1.0) * n as f64);
    let (i, j) = ((fu as usize).min(n - 1), (fv as usize).min(n - 1));
    let (s, t) = (fu - i as f64, fv - j as f64);
    let at = |i: usize, j: usize| lattice[j * (n + 1) + i];
    let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
    let lower = [a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s];
    let upper = [d[0] + (c[0] - d[0]) * s, d[1] + (c[1] - d[1]) * s];
    [lower[0] + (upper[0] - lower[0]) * t, lower[1] + (upper[1] - lower[1]) * t]
}

/// The points of a line, back to the first when it is closed.
fn route_of(path: &Path) -> Vec<P> {
    let mut r = path.pts.clone();
    if path.closed {
        r.push(r[0]);
    }
    r
}

/// Adds points along long straight stretches, so they can bend.
fn densify(path: &Path, step: f64) -> Path {
    let mut pts = Vec::with_capacity(path.pts.len());
    for (a, b) in path.segments() {
        pts.push(a);
        let n = ((a[0] - b[0]).hypot(a[1] - b[1]) / step).ceil() as usize;
        for i in 1..n {
            let t = i as f64 / n as f64;
            pts.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    if !path.closed {
        pts.extend(path.pts.last());
    }
    Path { pts, closed: path.closed }
}

/// The point a fraction of the way along a polyline.
pub fn at_fraction(route: &[P], t: f64) -> P {
    let total: f64 = route.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum();
    let mut left = t.clamp(0.0, 1.0) * total;
    for w in route.windows(2) {
        let d = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        if left <= d && d > 0.0 {
            let k = left / d;
            return [w[0][0] + (w[1][0] - w[0][0]) * k, w[0][1] + (w[1][1] - w[0][1]) * k];
        }
        left -= d;
    }
    *route.last().unwrap_or(&[0.0, 0.0])
}
