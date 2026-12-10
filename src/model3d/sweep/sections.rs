//! Cross sections read as heights across their own chord.

use crate::geom::Path;

/// A cross section as heights across its own chord: `(share across, height)` pairs in order,
/// and the chord's length. It hangs on the side most of it stands on.
pub(super) fn section_profile(path: &Path) -> Option<(Vec<(f64, f64)>, f64)> {
    let (&a, &b) = (path.pts.first()?, path.pts.last()?);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let chord = dx.hypot(dy);
    if chord <= crate::geom::SAME {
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
            return if span > crate::geom::NIL { lo.1 + (hi.1 - lo.1) * (u - lo.0) / span } else { lo.1.max(hi.1) };
        }
    }
    0.0
}
