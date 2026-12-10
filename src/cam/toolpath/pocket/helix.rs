//! The helix an adaptive pocket's first cut comes down in: where it fits, and going down it.

use super::grid::deepest_on;
use super::stock::Stock;
use super::*;

/// The radius of the helix an adaptive pocket comes down in: half the cutter's radius, less where
/// the pocket is too tight round its deepest point. Burin's choice.
const ADAPTIVE_HELIX_SHARE: f64 = 0.5;

/// The middle and the radius of the helix an adaptive pocket comes down in. The middle is where
/// the adaptive paths start, the deepest point of their grid, when the whole helix fits round it.
/// When it doesn't, the middle moves to where there is more room, as far as it needs to (in a
/// slot, onto the slot's middle line), and the helix is as small as the room left there. The room
/// is measured on the shapes themselves, so that the cutter's middle stays `centre_at` from every
/// wall and island all the way round. A radius of nothing when no helix fits.
pub(in crate::cam::toolpath) fn adaptive_helix(field: &Field, shapes: &[Path], tool: f64, centre_at: f64) -> (P, f64) {
    let walls: Vec<&Path> = shapes.iter().filter(|p| p.closed && p.pts.len() >= 3).collect();
    // How far the nearest wall is; less than nothing outside the pocket.
    let room = |q: P| -> f64 {
        if !inside_even_odd(walls.iter().copied(), q) {
            return -1.0;
        }
        walls.iter().map(|p| distance_to_path(q, p)).fold(f64::MAX, f64::min)
    };
    let wanted = tool * ADAPTIVE_HELIX_SHARE;
    let (cell, nx, ny) = Stock::grid(field, tool);
    let mut p = deepest_on(field, cell, nx, ny);
    let mut d = room(p);
    // Each stride is shorter than the cutter's radius, the least there is to a wall from where
    // the cutter may be: the middle can't step over a wall into another part of the pocket.
    let mut stride = field.cell.min(centre_at / 2.0);
    let finest = stride * 1e-4;
    let mut tries = 0;
    while d < centre_at + wanted && stride > finest && tries < 10_000 {
        tries += 1;
        let moved = (0..8)
            .map(|k| {
                let a = std::f64::consts::TAU * k as f64 / 8.0;
                let q = [p[0] + stride * a.cos(), p[1] + stride * a.sin()];
                (q, room(q))
            })
            .filter(|(_, dq)| *dq > d)
            .max_by(|a, b| a.1.total_cmp(&b.1));
        match moved {
            Some((q, dq)) => (p, d) = (q, dq),
            None => stride *= 0.5,
        }
    }
    (p, wanted.min(d - centre_at).max(0.0))
}

/// Comes down round a circle from `from` to `z`, over the ramp's length (once round when it has
/// none, as a spiral ramp goes the whole way round), then goes once round at depth and back to
/// the middle.
pub(super) fn helix_down(e: &mut Emit, op: &Op, centre: P, r: f64, from: f64, z: f64) {
    let round = std::f64::consts::TAU * r;
    let length = ramp_distance(op, from, z).min(round * 50.0).max(round);
    let turns = length / round;
    let n = ((turns * 48.0).ceil() as usize).max(12);
    e.go_to(centre[0] + r, centre[1], from);
    for k in 1..=n {
        let t = k as f64 / n as f64;
        let a = std::f64::consts::TAU * turns * t;
        e.feed(centre[0] + r * a.cos(), centre[1] + r * a.sin(), from + (z - from) * t);
    }
    let a0 = std::f64::consts::TAU * turns;
    for k in 1..=48 {
        let a = a0 + std::f64::consts::TAU * k as f64 / 48.0;
        e.feed(centre[0] + r * a.cos(), centre[1] + r * a.sin(), z);
    }
    e.feed(centre[0], centre[1], z);
}
