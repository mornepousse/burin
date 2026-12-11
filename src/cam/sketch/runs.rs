//! What is done to one stroke: its length, its fine ends, and leaving out the points it does not need.

use crate::cam::photo::Run;

pub(super) fn length(run: &Run) -> f64 {
    crate::geometry::geom::length_through(run.iter().map(|p| p.0))
}

/// A stroke that comes up to nearly nothing over `over` at each end, as a pencil's does.
pub(super) fn tapered(mut run: Run, over: f64) -> Run {
    let total = length(&run);
    let over = over.min(total * 0.4).max(crate::geometry::geom::SAME);
    let mut gone = 0.0;
    for i in 0..run.len() {
        if i > 0 {
            gone += (run[i].0[0] - run[i - 1].0[0]).hypot(run[i].0[1] - run[i - 1].0[1]);
        }
        let from_end = gone.min(total - gone).max(0.0);
        run[i].1 *= (0.15 + 0.85 * from_end / over).min(1.0);
    }
    run
}

/// Leaves out points the straight line between their neighbours passes within `near` of, its depth
/// within `deep` of theirs.
pub(super) fn thinned(run: Run, near: f64, deep: f64) -> Run {
    if run.len() < 3 {
        return run;
    }
    let mut kept = vec![run[0]];
    let mut from = 0;
    for i in 1..run.len() - 1 {
        let (p, q) = (run[from], run[i + 1]);
        let d = [q.0[0] - p.0[0], q.0[1] - p.0[1]];
        let square = (d[0] * d[0] + d[1] * d[1]).max(1e-24);
        // No more points are tried at once than a long curve needs.
        let fits = i - from < 200
            && run[from + 1..=i].iter().all(|r| {
                let v = [r.0[0] - p.0[0], r.0[1] - p.0[1]];
                let t = ((v[0] * d[0] + v[1] * d[1]) / square).clamp(0.0, 1.0);
                (v[0] - d[0] * t).hypot(v[1] - d[1] * t) <= near && (p.1 + (q.1 - p.1) * t - r.1).abs() <= deep
            });
        if !fits {
            kept.push(run[i]);
            from = i;
        }
    }
    kept.push(run[run.len() - 1]);
    kept
}
