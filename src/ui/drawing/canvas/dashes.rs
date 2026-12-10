//! Dashed lines, drawn only where they cross the view.

use egui::{pos2, Pos2, Rect, Shape, Stroke};

/// A dashed line, drawn only where it crosses `clip` (with a little room). A shape scaled up hugely, or with
/// points that aren't numbers, would otherwise ask for billions of dashes and stop the program.
pub(crate) fn dashed_within(points: &[Pos2], stroke: Stroke, dash: f32, gap: f32, clip: Rect) -> Vec<Shape> {
    let room = clip.expand(dash + gap + 4.0);
    let mut out = Vec::new();
    let mut run: Vec<Pos2> = Vec::new();
    let flush = |run: &mut Vec<Pos2>, out: &mut Vec<Shape>| {
        if run.len() >= 2 {
            out.extend(Shape::dashed_line(run, stroke, dash, gap));
        }
        run.clear();
    };
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        if !(a.x.is_finite() && a.y.is_finite() && b.x.is_finite() && b.y.is_finite()) {
            flush(&mut run, &mut out);
            continue;
        }
        match clip_segment(a, b, room) {
            Some((p, q)) => {
                if run.last().is_none_or(|l| (*l - p).length() > 0.01) {
                    flush(&mut run, &mut out);
                    run.push(p);
                }
                run.push(q);
                if q != b {
                    flush(&mut run, &mut out);
                }
            }
            None => flush(&mut run, &mut out),
        }
    }
    flush(&mut run, &mut out);
    out
}

/// The part of a segment inside a rectangle (Liang-Barsky), if any. Worked out in double precision, as a
/// segment can run a long way off screen.
fn clip_segment(a: Pos2, b: Pos2, r: Rect) -> Option<(Pos2, Pos2)> {
    let (ax, ay, dx, dy) = (a.x as f64, a.y as f64, b.x as f64 - a.x as f64, b.y as f64 - a.y as f64);
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (p, q) in [(-dx, ax - r.min.x as f64), (dx, r.max.x as f64 - ax), (-dy, ay - r.min.y as f64), (dy, r.max.y as f64 - ay)] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                t0 = t0.max(t);
            } else {
                t1 = t1.min(t);
            }
            if t0 > t1 {
                return None;
            }
        }
    }
    let at = |t: f64| pos2((ax + dx * t) as f32, (ay + dy * t) as f32);
    Some((at(t0), if t1 >= 1.0 { b } else { at(t1) }))
}
