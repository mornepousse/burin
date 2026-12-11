//! Cross sections read as heights across their own chord.

use crate::geometry::geom::Path;
use crate::model3d::relief::Grid;

/// A cross section as `section_profile` reads it: its heights across its chord, and the chord's length.
pub(super) type Section = (Vec<(f64, f64)>, f64);

/// A cross section as heights across its own chord: `(share across, height)` pairs in order,
/// and the chord's length. It hangs on the side most of it stands on.
pub(super) fn section_profile(path: &Path) -> Option<(Vec<(f64, f64)>, f64)> {
    let (&a, &b) = (path.pts.first()?, path.pts.last()?);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let chord = dx.hypot(dy);
    if chord <= crate::geometry::geom::SAME {
        return None;
    }
    let (ux, uy) = (dx / chord, dy / chord);
    let mut pairs: Vec<(f64, f64)> = path
        .pts
        .iter()
        .map(|p| {
            let (px, py) = (p[0] - a[0], p[1] - a[1]);
            ((px * ux + py * uy) / chord, -px * uy + py * ux)
        })
        .collect();
    let up: f64 = pairs.iter().map(|q| q.1).sum();
    if up < 0.0 {
        for q in &mut pairs {
            q.1 = -q.1;
        }
    }
    Some((pairs, chord))
}

/// The height of a profile a share `u` across, following its points in order.
pub(super) fn profile_height(profile: &[(f64, f64)], u: f64) -> f64 {
    for w in profile.windows(2) {
        let (lo, hi) = if w[0].0 <= w[1].0 { (w[0], w[1]) } else { (w[1], w[0]) };
        if u >= lo.0 && u <= hi.0 {
            let span = hi.0 - lo.0;
            return if span > crate::geometry::geom::NIL { lo.1 + (hi.1 - lo.1) * (u - lo.0) / span } else { lo.1.max(hi.1) };
        }
    }
    0.0
}

/// Which two of `m` sections a place lies between, a share `t` of the way along the rails, and
/// how far it is from the first of the two to the second.
pub(super) fn sections_at(t: f64, m: usize) -> (usize, f64) {
    if m <= 1 {
        (0, 0.0)
    } else {
        let at = t * (m - 1) as f64;
        let k = (at.floor() as usize).min(m - 2);
        (k, at - k as f64)
    }
}

/// The height the sections give, each read by `one`: one alone as it is, else the section
/// numbered `k` blended with the next by `frac`.
pub(super) fn blended(profiles: &[Section], k: usize, frac: f64, one: impl Fn(&Section) -> f64) -> f64 {
    if profiles.len() == 1 {
        one(&profiles[0])
    } else {
        one(&profiles[k]) * (1.0 - frac) + one(&profiles[k + 1]) * frac
    }
}

/// Scale to exact height: the heights stretched so the highest is `height`.
pub(super) fn scale_to_height(g: &mut Grid, height: f64) {
    let top = g.data.iter().copied().fold(0.0f32, f32::max);
    if top > 0.0 {
        let k = height as f32 / top;
        for h in &mut g.data {
            *h *= k;
        }
    }
}
