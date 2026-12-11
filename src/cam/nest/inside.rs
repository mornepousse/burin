//! Fitting boxes inside a closed outline: parts in the holes of bigger ones, and parts in the outline nested in.

use super::{sort_tallest_first, BoxPart, Guest, Hosting, Settings, MOST_FILL};
use crate::geometry::geom::{self, Path, P};

/// The holes among a part's closed outlines: those inside its biggest.
pub fn holes_among(closed: Vec<Path>) -> Vec<Path> {
    let size = |p: &Path| geom::bbox(std::slice::from_ref(p)).map_or(0.0, |(l, h)| (h[0] - l[0]) * (h[1] - l[1]));
    let Some(outer) = closed.iter().map(size).fold(None, |m: Option<f64>, s| Some(m.map_or(s, |m| m.max(s)))) else {
        return Vec::new();
    };
    closed.into_iter().filter(|p| size(p) < outer).collect()
}

/// Part in part: smaller parts go into the holes of bigger ones first, where they stay as their
/// host moves. `holes` gives each part's holes. What fills the room left has nothing to do in a
/// hole. Places in a hole are tried the settings' resolution apart, coarser only for a very big
/// hole.
pub fn in_holes(parts: &[BoxPart], holes: &[Vec<Path>], set: &Settings) -> Hosting {
    let mut by_area: Vec<usize> = (0..parts.len()).collect();
    by_area.sort_by(|a, b| {
        let area = |x: &BoxPart| (x.hi[0] - x.lo[0]) * (x.hi[1] - x.lo[1]);
        area(&parts[*b]).total_cmp(&area(&parts[*a]))
    });
    let mut guests: Vec<Guest> = Vec::new();
    let mut taken: Vec<Vec<(P, P)>> = vec![Vec::new(); by_area.len()];
    let mut is_guest = vec![false; by_area.len()];
    for g in 1..by_area.len() {
        let part = &parts[by_area[g]];
        if part.fills {
            continue;
        }
        let (glo, ghi) = (part.lo, part.hi);
        let size = (ghi[0] - glo[0], ghi[1] - glo[1]);
        let spot = (0..g).filter(|h| !is_guest[*h]).find_map(|h| {
            holes[by_area[h]].iter().find_map(|hole| hole_spot(hole, &taken[h], size, set.clear, set.resolution)).map(|at| (h, at))
        });
        if let Some((h, [x, y])) = spot {
            taken[h].push(([x, y], [x + size.0, y + size.1]));
            is_guest[g] = true;
            guests.push(Guest { part: by_area[g], host: h, at: [x, y] });
        }
    }
    // The hosts keep their place in the order; guests leave it.
    let mut order: Vec<usize> = by_area.iter().enumerate().filter(|(k, _)| !is_guest[*k]).map(|(_, i)| *i).collect();
    sort_tallest_first(&mut order, set.along_x, |i| (parts[*i].lo, parts[*i].hi));
    // Guests named by their host's place among the parts left, to follow it.
    for guest in guests.iter_mut() {
        let host = by_area[guest.host];
        guest.host = order.iter().position(|i| *i == host).unwrap_or(usize::MAX);
    }
    Hosting { order, guests }
}

/// The first place in a hole for a box `gw` wide and `gh` high, `clear` from the hole's side and
/// from the boxes already `taken` in it, as the box's bottom left corner.
fn hole_spot(hole: &Path, taken: &[(P, P)], (gw, gh): (f64, f64), clear: f64, resolution: f64) -> Option<P> {
    let (hl, hh) = geom::bbox(std::slice::from_ref(hole))?;
    let step = search_step(hl, hh, resolution);
    let mut y = hl[1] + clear;
    while y + gh + clear <= hh[1] + geom::SAME {
        let mut x = hl[0] + clear;
        while x + gw + clear <= hh[0] + geom::SAME {
            let (lo, hi) = ([x, y], [x + gw, y + gh]);
            let free =
                taken.iter().all(|(a, b)| hi[0] + clear <= a[0] || lo[0] >= b[0] + clear || hi[1] + clear <= a[1] || lo[1] >= b[1] + clear);
            if free && box_fits_in(hole, lo, hi, clear) {
                return Some([x, y]);
            }
            x += step;
        }
        y += step;
    }
    None
}

/// Fills an outline instead of the sheet: biggest parts first, each at the first place from the
/// chosen corner where its box, kept the border gap from the outline and the gap between parts
/// from those already in, fits wholly inside. Places are tried the settings' resolution apart,
/// coarser only for a very big outline. Gives each part, in the order they were tried, with the
/// bottom left corners it takes: one for itself, then those of its copies when it fills the room
/// left (`MOST_FILL` at most), none when it doesn't fit. None for an outline with no points.
pub fn in_outline(parts: &[BoxPart], outline: &Path, set: &Settings) -> Option<Vec<(usize, Vec<P>)>> {
    let (border, clear) = (set.border, set.clear);
    let (ol, oh) = geom::bbox(std::slice::from_ref(outline))?;
    let step = search_step(ol, oh, set.resolution);
    let mut by_area: Vec<usize> = (0..parts.len()).collect();
    by_area.sort_by(|a, b| {
        let area = |x: &BoxPart| (x.hi[0] - x.lo[0]) * (x.hi[1] - x.lo[1]);
        parts[*a].fills.cmp(&parts[*b].fills).then(area(&parts[*b]).total_cmp(&area(&parts[*a])))
    });
    let (from_right, from_top) = (set.from_right, set.from_top);
    let mut taken: Vec<(P, P)> = Vec::new();
    let mut out = Vec::new();
    for i in by_area {
        let BoxPart { lo, hi, fills: filling } = parts[i];
        let (bw, bh) = (hi[0] - lo[0], hi[1] - lo[1]);
        let (nx, ny) = (((oh[0] - ol[0] - bw) / step).floor().max(-1.0) as i64, ((oh[1] - ol[1] - bh) / step).floor().max(-1.0) as i64);
        let at = |ix: i64, iy: i64| {
            let x = if from_right { oh[0] - bw - ix as f64 * step } else { ol[0] + ix as f64 * step };
            let y = if from_top { oh[1] - bh - iy as f64 * step } else { ol[1] + iy as f64 * step };
            [x, y]
        };
        let fits = |p: P, taken: &[(P, P)]| {
            let (a, b) = (p, [p[0] + bw, p[1] + bh]);
            taken.iter().all(|(c, d)| b[0] + clear <= c[0] || a[0] >= d[0] + clear || b[1] + clear <= c[1] || a[1] >= d[1] + clear)
                && box_fits_in(outline, a, b, border)
        };
        // Rows along the nesting direction, from the chosen corner; copies that fill the room
        // left go on from where the one before went.
        let (outer_n, inner_n) = if set.along_x { (ny, nx) } else { (nx, ny) };
        let (mut outer, mut inner) = (0, 0);
        let mut places: Vec<P> = Vec::new();
        'search: while outer <= outer_n {
            while inner <= inner_n {
                let p = if set.along_x { at(inner, outer) } else { at(outer, inner) };
                if fits(p, &taken) {
                    taken.push((p, [p[0] + bw, p[1] + bh]));
                    places.push(p);
                    if !filling || places.len() >= MOST_FILL {
                        break 'search;
                    }
                }
                inner += 1;
            }
            inner = 0;
            outer += 1;
        }
        out.push((i, places));
    }
    Some(out)
}

/// The step, between places tried in a box from `lo` to `hi`, at the nester's `resolution`:
/// coarser only for a very big box.
pub(super) fn search_step(lo: P, hi: P, resolution: f64) -> f64 {
    let cells = ((hi[0] - lo[0]) / resolution) * ((hi[1] - lo[1]) / resolution);
    resolution * (cells / 40_000.0).sqrt().max(1.0)
}

/// Whether a box, grown by `clear` all round, lies wholly inside a hole: its corners are in, none
/// of the hole's corners is in it, and no side of the hole crosses it.
pub(super) fn box_fits_in(hole: &Path, lo: P, hi: P, clear: f64) -> bool {
    // A hair inside, so a box exactly touching the hole's side still counts as in.
    let e = 1e-7;
    let (a, b) = ([lo[0] - clear + e, lo[1] - clear + e], [hi[0] + clear - e, hi[1] + clear - e]);
    let corners = [a, [b[0], a[1]], b, [a[0], b[1]]];
    if !corners.iter().all(|c| geom::inside_even_odd(std::iter::once(hole), *c)) {
        return false;
    }
    if hole.pts.iter().any(|p| p[0] > a[0] && p[0] < b[0] && p[1] > a[1] && p[1] < b[1]) {
        return false;
    }
    let cross = |p: P, q: P, r: P, s: P| {
        let d = |a: P, b: P, c: P| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        let (d1, d2, d3, d4) = (d(r, s, p), d(r, s, q), d(p, q, r), d(p, q, s));
        (d1 > 0.0) != (d2 > 0.0) && (d3 > 0.0) != (d4 > 0.0)
    };
    let sides = [(corners[0], corners[1]), (corners[1], corners[2]), (corners[2], corners[3]), (corners[3], corners[0])];
    !hole.segments().any(|(p, q)| sides.iter().any(|(r, t)| cross(p, q, *r, *t)))
}
