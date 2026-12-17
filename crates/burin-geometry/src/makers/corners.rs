//! Clearing the inside corners of a line of points for the cutter.

use crate::geom::{corner_points, FilletKind, P};

/// The line of points with every inside corner between its first and last points cleared by a dog-bone of radius
/// `relief`, the line going anticlockwise round a piece, so an inside corner turns right. The ends are left as they are:
/// they are where the line joins the rest of an outline. Without a relief the line is as it was.
pub(super) fn relieved(line: &[P], relief: f64) -> Vec<P> {
    if relief <= 0.0 || line.len() < 3 {
        return line.to_vec();
    }
    let mut cleared = vec![line[0]];
    for k in 1..line.len() - 1 {
        let (before, corner, after) = (line[k - 1], line[k], line[k + 1]);
        let turn = (corner[0] - before[0]) * (after[1] - corner[1]) - (corner[1] - before[1]) * (after[0] - corner[0]);
        let bone = corner_points(before, corner, after, relief, FilletKind::DogBone, true).filter(|_| turn < 0.0);
        match bone {
            Some(points) => cleared.extend(points),
            None => cleared.push(corner),
        }
    }
    cleared.push(line[line.len() - 1]);
    cleared
}
