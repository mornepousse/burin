//! Ears: the short cuts from a ring into the sharp corners it leaves uncut.

use super::*;

/// A ring with an ear at each of its sharp corners: out along the middle line's branch into the
/// corner, away from the ring's inside, until the distance from the walls has dropped by `drop`,
/// and back. The branch is followed through the sharp corners of `between`, the exact offsets at
/// levels going down to the end of the ear, each the nearest to the point before; with none near,
/// the ear goes straight along the corner's bisector. The ring has the region on its left (outer
/// loops anticlockwise, holes clockwise), so a corner the region turns round is a left turn.
/// Corners turning less than `EAR_CORNER_DEGREES` are an offset arc's pieces and get none.
pub(in crate::toolpath) fn with_corner_ears(
    ring: Vec<P>,
    drop: f64,
    between: &[Vec<Vec<P>>],
    pieces: &mut Vec<(Vec<P>, Vec<P>)>,
    reach_piece: f64,
    cell: f64,
) -> Vec<P> {
    let n = ring.len();
    if drop <= 0.0 || n < 3 {
        return ring;
    }
    let mut out = Vec::with_capacity(n + 16);
    for k in 0..n {
        let (a, p, b) = (ring[(k + n - 1) % n], ring[k], ring[(k + 1) % n]);
        out.push(p);
        let Some((u, v, turn)) = sharp_corner(a, p, b) else { continue };

        let half = (std::f64::consts::PI - turn) / 2.0;
        let (bx, by) = (u[0] - v[0], u[1] - v[1]);
        let bl = bx.hypot(by);
        if bl < burin_geometry::geom::SAME || half.sin() < burin_geometry::geom::NEAR {
            continue;
        }
        let reach = drop / half.sin();
        let straight = [p[0] + bx / bl * reach, p[1] + by / bl * reach];
        if wider_turn(&ring, k, 2.0 * (reach_piece - cell)) < EAR_CORNER_DEGREES.to_radians() {
            continue;
        }
        let mut way = branch_way(between, p, reach / between.len().max(1) as f64);
        if way.len() != between.len() || between.is_empty() {
            if let Some(ear) = ear_along_piece(pieces, &ring, p, reach_piece) {
                out.extend(ear);
                out.push(p);
                continue;
            }
            way = vec![straight];
        }
        out.extend(way.iter().copied());
        out.extend(way.iter().rev().skip(1).copied());
        out.push(p);
    }
    out
}

/// The corner at `p` coming from `a` and going on to `b`, when it turns left by `EAR_CORNER_DEGREES`
/// or more: the directions in and out, and the turn.
fn sharp_corner(a: P, p: P, b: P) -> Option<([f64; 2], [f64; 2], f64)> {
    let (la, lb) = ((p[0] - a[0]).hypot(p[1] - a[1]), (b[0] - p[0]).hypot(b[1] - p[1]));
    if la < burin_geometry::geom::SAME || lb < burin_geometry::geom::SAME {
        return None;
    }
    let (u, v) = ([(p[0] - a[0]) / la, (p[1] - a[1]) / la], [(b[0] - p[0]) / lb, (b[1] - p[1]) / lb]);
    let turn = (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1]);
    (turn >= EAR_CORNER_DEGREES.to_radians()).then_some((u, v, turn))
}

/// How much the ring turns at its point `k`, taken from `span` along it before to `span` after.
/// Only at a real corner: a ring's way still turning by that much a tool's diameter before
/// and after. A step in a ragged side (a thin ring along a font's outline in the person's
/// logo in a saved job) goes on straight either side of it.
fn wider_turn(ring: &[P], k: usize, span: f64) -> f64 {
    let p = ring[k];
    let (before, after) = (point_along_ring(ring, k, true, span), point_along_ring(ring, k, false, span));
    let (wu, wv) = ([p[0] - before[0], p[1] - before[1]], [after[0] - p[0], after[1] - p[1]]);
    (wu[0] * wv[1] - wu[1] * wv[0]).atan2(wu[0] * wv[0] + wu[1] * wv[1])
}

/// The ring's point `length` along it from its point `from`, backwards with `back`: the first one that far.
fn point_along_ring(ring: &[P], from: usize, back: bool, length: f64) -> P {
    let n = ring.len();
    let (mut gone, mut k) = (0.0, from);
    loop {
        let next = if back { (k + n - 1) % n } else { (k + 1) % n };
        gone += (ring[next][0] - ring[k][0]).hypot(ring[next][1] - ring[k][1]);
        k = next;
        if gone >= length || k == from {
            return ring[k];
        }
    }
}

/// Along the branch: each level's sharp corner nearest the point before, no further than
/// the straight way's step would take it, twice over. Nothing when a level has none.
fn branch_way(between: &[Vec<Vec<P>>], p: P, each: f64) -> Vec<P> {
    let mut way: Vec<P> = Vec::new();
    let mut at = p;
    for level in between {
        let found = level
            .iter()
            .flat_map(|l| {
                let m = l.len();
                (0..m).filter(move |&j| sharp_corner(l[(j + m - 1) % m], l[j], l[(j + 1) % m]).is_some()).map(move |j| l[j])
            })
            .map(|q| ((q[0] - at[0]).hypot(q[1] - at[1]), q))
            .filter(|(d, _)| *d <= 2.0 * each)
            .min_by(|x, y| x.0.total_cmp(&y.0));
        match found {
            Some((_, q)) => {
                way.push(q);
                at = q;
            }
            None => {
                way.clear();
                break;
            }
        }
    }
    way
}

/// The branch bends too much to follow level by level: the leftover piece at this
/// corner, if there is one, is the ear, all along its middle (a corner meeting an arc
/// in the person's saved jobs: the saved ear runs 5 mm round the curve). The piece is taken out
/// of `pieces`.
fn ear_along_piece(pieces: &mut Vec<(Vec<P>, Vec<P>)>, ring: &[P], p: P, reach_piece: f64) -> Option<Vec<P>> {
    let n = ring.len();
    let found = pieces
        .iter()
        .enumerate()
        .filter_map(|(k, (_, m))| {
            m.iter().enumerate().map(|(j, q)| ((q[0] - p[0]).hypot(q[1] - p[1]), k, j)).min_by(|a, b| a.0.total_cmp(&b.0))
        })
        .filter(|(d, _, _)| *d <= reach_piece)
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let (_, k, _) = found?;
    let (_, middle) = pieces.swap_remove(k);
    // Not the piece's corners on the edge of what this ring clears: those are spurs
    // off its middle, within the ring's reach already.
    let reached = |q: &P| (0..n).any(|t| burin_geometry::geom::dist2_seg(*q, ring[t], ring[(t + 1) % n]) <= reach_piece * reach_piece);
    let middle: Vec<P> = middle.into_iter().filter(|q| !reached(q)).collect();
    let m = middle.len();
    let j = (0..m)
        .min_by(|a, b| (middle[*a][0] - p[0]).hypot(middle[*a][1] - p[1]).total_cmp(&(middle[*b][0] - p[0]).hypot(middle[*b][1] - p[1])))?;
    Some((0..=m).map(|t| middle[(j + t) % m]).collect())
}
