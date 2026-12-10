//! Bowed sides: the arcs of a polyline drawn as small straight steps, and how fine those steps are.

use super::{NIL, P, SAME, TAU};

/// How far a step drawn for an arc may stray from it, in millimetres: half the default toolpath
/// tolerance (0.01 mm).
pub const ARC_SAG_MM: f64 = 0.005;

/// The same in a job's unit, so that an arc is drawn as finely on the part in an inch job as in
/// a millimetre one. Taken as it stands, 0.005 would be 0.127 mm in an inch job.
pub fn arc_sag(metric: bool) -> f64 {
    if metric {
        ARC_SAG_MM
    } else {
        ARC_SAG_MM / 25.4
    }
}

/// The points between two ends of a bowed side, its steps straying no more than `sag` from the
/// arc (`arc_sag` of the job's unit). A bulge is the tangent of a quarter of the angle the side
/// turns through, positive turning anticlockwise.
pub(crate) fn bow_points(a: P, b: P, bulge: f64, sag: f64) -> Vec<P> {
    let chord = (b[0] - a[0]).hypot(b[1] - a[1]);
    if bulge.abs() < SAME || chord < NIL {
        return Vec::new();
    }
    let turn = 4.0 * bulge.atan();
    let radius = chord / (2.0 * (turn / 2.0).sin()).abs();
    let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    // From the middle of the chord to the centre, to the left going from a to b when it bows right.
    let back = radius * (turn / 2.0).cos() * if bulge > 0.0 { 1.0 } else { -1.0 };
    let (nx, ny) = (-(b[1] - a[1]) / chord, (b[0] - a[0]) / chord);
    let c = [mid[0] + nx * back, mid[1] + ny * back];
    let start = (a[1] - c[1]).atan2(a[0] - c[0]);
    // Steps of at most 1/128 of a turn, and short enough that a step strays no more than
    // `sag` from the arc: on a wide, gentle arc (a plate's side of radius 700) steps of a turn's
    // 1/128 are centimetres long and miss the arc by 0.13 mm in their middle.
    let by_sag = if radius > sag { 2.0 * (1.0 - sag / radius).acos() } else { TAU / 128.0 };
    let step = (TAU / 128.0).min(by_sag).max(1e-4);
    let steps = ((turn.abs() / step).ceil() as usize).clamp(2, 4096);
    (1..steps)
        .map(|s| {
            let t = start + turn * s as f64 / steps as f64;
            [c[0] + radius * t.cos(), c[1] + radius * t.sin()]
        })
        .collect()
}

/// Turns the bowed sides of a polyline into curves of small straight steps, within `sag` of them.
pub(crate) fn unbow(pts: &[P], bulges: &[f64], closed: bool, sag: f64) -> Vec<P> {
    let n = pts.len();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        out.push(pts[i]);
        if i + 1 == n && !closed {
            break;
        }
        let bulge = bulges.get(i).copied().unwrap_or(0.0);
        out.extend(bow_points(pts[i], pts[(i + 1) % n], bulge, sag));
    }
    out
}
