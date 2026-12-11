//! Telling what a line is: a circle, an ellipse, a rectangle, the same line as another.

use super::{area_of, bbox, Path, NIL, P};

/// Whether two lines lie on each other: their starts and boxes within `tol`, and their middles within twice that.
pub fn same_line(a: &Path, b: &Path, tol: f64) -> bool {
    let near = |p: P, q: P, within: f64| (p[0] - q[0]).hypot(p[1] - q[1]) < within;
    let (Some(first_a), Some(first_b)) = (a.pts.first(), b.pts.first()) else { return false };
    if !near(*first_a, *first_b, tol) {
        return false;
    }
    let (Some((lo_a, hi_a)), Some((lo_b, hi_b))) = (bbox(std::slice::from_ref(a)), bbox(std::slice::from_ref(b))) else {
        return false;
    };
    if !near(lo_a, lo_b, tol) || !near(hi_a, hi_b, tol) {
        return false;
    }
    let (Some(middle_a), Some(middle_b)) = (centroid(a), centroid(b)) else { return false };
    if !near(middle_a, middle_b, 2.0 * tol) {
        return false;
    }
    // One straight span against something with more of them is only the same if neither encloses anything.
    let spans = |p: &Path| p.pts.len() - usize::from(!p.closed);
    if (spans(a) == 1) != (spans(b) == 1) {
        return area_of(a) < 1e-4 && area_of(b) < 1e-4;
    }
    true
}

/// Whether two drawings have the same lines, each point within `tolerance` of the other's.
pub fn same_points(a: &[Path], b: &[Path], tolerance: f64) -> bool {
    let near = |(p, q): (&P, &P)| (p[0] - q[0]).abs() <= tolerance && (p[1] - q[1]).abs() <= tolerance;
    a.len() == b.len()
        && a.iter().zip(b).all(|(a, b)| a.closed == b.closed && a.pts.len() == b.pts.len() && a.pts.iter().zip(&b.pts).all(near))
}

/// The middle of a line's area, or of its box if it has none.
fn centroid(path: &Path) -> Option<P> {
    let (lo, hi) = bbox(std::slice::from_ref(path))?;
    let n = path.pts.len();
    let (mut area, mut x, mut y) = (0.0, 0.0, 0.0);
    for i in 0..n {
        let (a, b) = (path.pts[i], path.pts[(i + 1) % n]);
        let cross = a[0] * b[1] - b[0] * a[1];
        area += cross;
        x += (a[0] + b[0]) * cross;
        y += (a[1] + b[1]) * cross;
    }
    if area.abs() < NIL {
        return Some([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]);
    }
    Some([x / (3.0 * area), y / (3.0 * area)])
}

/// The centre and radius when a closed path is a circle.
pub fn as_circle(path: &Path) -> Option<(P, f64)> {
    if !path.closed || path.pts.len() < 16 {
        return None;
    }
    let n = path.pts.len() as f64;
    let c = [path.pts.iter().map(|p| p[0]).sum::<f64>() / n, path.pts.iter().map(|p| p[1]).sum::<f64>() / n];
    let r = path.pts.iter().map(|p| (p[0] - c[0]).hypot(p[1] - c[1])).sum::<f64>() / n;
    (r > 0.0 && path.pts.iter().all(|p| ((p[0] - c[0]).hypot(p[1] - c[1]) - r).abs() <= r * 0.004)).then_some((c, r))
}

/// The centre and radii when a closed path is an upright ellipse.
pub fn as_ellipse(path: &Path) -> Option<(P, f64, f64)> {
    if !path.closed || path.pts.len() < 16 {
        return None;
    }
    let (lo, hi) = bbox(std::iter::once(path))?;
    let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    let (rx, ry) = ((hi[0] - lo[0]) / 2.0, (hi[1] - lo[1]) / 2.0);
    (rx > 0.0
        && ry > 0.0
        && path.pts.iter().all(|p| {
            let (x, y) = ((p[0] - c[0]) / rx, (p[1] - c[1]) / ry);
            (x * x + y * y - 1.0).abs() < 0.01
        }))
    .then_some((c, rx, ry))
}

/// Whether a closed path is an upright rectangle (four sides, each across or up).
pub fn is_rectangle(path: &Path) -> bool {
    path.closed
        && path.pts.len() == 4
        && path.segments().all(|(a, b)| {
            let (dx, dy) = ((b[0] - a[0]).abs(), (b[1] - a[1]).abs());
            // Loose enough for a rectangle that has been through the rules.
            dx < 1e-4 * (dx + dy) || dy < 1e-4 * (dx + dy)
        })
}
