//! A Gerber aperture: the shape the pen puts down, from its standard kind or from an aperture macro.

use super::loops::{anticlockwise, combine, hull, moved, round, stadium};
use super::macro_sum::macro_value;
use crate::geometry::geom::{signed_area, P};
use i_overlay::core::overlay_rule::OverlayRule;
use std::collections::HashMap;

/// An aperture's outline at the origin, in the job's unit: loops turned for non-zero filling.
#[derive(Clone)]
pub(super) struct Aperture {
    pub(super) loops: Vec<Vec<P>>,
    /// The width a line drawn with it has, when it is round; any other sweeps its own shape.
    pub(super) width: Option<f64>,
}

impl Aperture {
    /// The area it covers drawn from `a` to `b`.
    pub(super) fn stroke(&self, a: P, b: P, tol: f64) -> Vec<Vec<P>> {
        match self.width {
            Some(w) if w > 0.0 => vec![stadium(a, b, w, tol)],
            Some(_) => Vec::new(),
            None => {
                let at = |p: P| self.loops.iter().filter(|l| signed_area(l) > 0.0).map(move |l| moved(l, p));
                at(a)
                    .zip(at(b))
                    .map(|(mut from, to)| {
                        from.extend(to);
                        hull(from)
                    })
                    .filter(|l| l.len() >= 3)
                    .collect()
            }
        }
    }

    /// It mirrored, turned and enlarged by a matrix of two columns.
    pub(super) fn changed(&self, m: [f64; 4]) -> Aperture {
        let (grow, flips) = ((m[0] * m[3] - m[1] * m[2]).abs().sqrt(), m[0] * m[3] - m[1] * m[2] < 0.0);
        let put = |l: &Vec<P>| {
            let mut l: Vec<P> = l.iter().map(|p| [m[0] * p[0] + m[2] * p[1], m[1] * p[0] + m[3] * p[1]]).collect();
            if flips {
                l.reverse();
            }
            l
        };
        Aperture { loops: self.loops.iter().map(put).collect(), width: self.width.map(|w| w * grow) }
    }
}

/// The aperture numbered `n`, made once in the job's unit.
pub(super) fn aperture_of(
    n: u32,
    defined: &HashMap<u32, (String, Vec<f64>)>,
    macros: &HashMap<String, Vec<String>>,
    made: &mut HashMap<u32, Aperture>,
    unit: f64,
    tol: f64,
) -> Option<Aperture> {
    if let Some(a) = made.get(&n) {
        return Some(a.clone());
    }
    let (kind, v) = defined.get(&n)?;
    let get = |k: usize| v.get(k).copied().unwrap_or(0.0) * unit;
    let o = [0.0, 0.0];
    let made_one = match kind.as_str() {
        "C" => Aperture { loops: vec![round(o, get(0) / 2.0, tol)], width: Some(get(0)) },
        "R" => Aperture { loops: vec![rectangle(o, get(0), get(1))], width: None },
        "O" => {
            let (w, h) = (get(0), get(1));
            let loop_ = if w >= h {
                stadium([-(w - h) / 2.0, 0.0], [(w - h) / 2.0, 0.0], h, tol)
            } else {
                stadium([0.0, -(h - w) / 2.0], [0.0, (h - w) / 2.0], w, tol)
            };
            Aperture { loops: vec![loop_], width: None }
        }
        "P" => Aperture {
            loops: vec![regular(o, get(0), v.get(1).copied().unwrap_or(3.0) as usize, v.get(2).copied().unwrap_or(0.0))],
            width: None,
        },
        name => {
            let body = macros.get(name)?;
            let loops = macro_shape(body, v, unit, tol);
            Aperture { loops, width: None }
        }
    };
    let mut loops: Vec<Vec<P>> = made_one.loops.into_iter().filter(|l| l.len() >= 3).collect();
    // The standard ones may have a hole in their middle.
    if let Some(after) = ["C", "R", "O", "P"].iter().position(|k| k == kind).map(|k| [1, 2, 2, 3][k]) {
        loops = loops.into_iter().map(anticlockwise).collect();
        if get(after) > 0.0 {
            loops = combine(&loops, &[round(o, get(after) / 2.0, tol)], OverlayRule::Difference);
        }
    }
    let made_one = Aperture { loops, width: made_one.width };
    made.insert(n, made_one.clone());
    Some(made_one)
}

/// An aperture macro's shape for the given values (in the file's unit, scaled by `scale`).
fn macro_shape(body: &[String], params: &[f64], scale: f64, tol: f64) -> Vec<Vec<P>> {
    let mut vars: HashMap<usize, f64> = params.iter().enumerate().map(|(k, v)| (k + 1, *v)).collect();
    let mut acc: Vec<Vec<P>> = Vec::new();
    for line in body {
        let line = line.trim();
        // Code 0 is a comment.
        if line.is_empty() || line.split([',', ' ']).next() == Some("0") {
            continue;
        }
        if let Some((var, expr)) = line.strip_prefix('$').and_then(|l| l.split_once('=')) {
            if let Ok(n) = var.trim().parse::<usize>() {
                let v = macro_value(expr, &vars);
                vars.insert(n, v);
            }
            continue;
        }
        let v: Vec<f64> = line.split(',').map(|t| macro_value(t, &vars)).collect();
        let code = v.first().copied().unwrap_or(0.0) as i64;
        let Some((loops, dark, rot)) = macro_primitive(&v, scale, tol) else { continue };
        let loops: Vec<Vec<P>> =
            loops.into_iter().filter(|l| l.len() >= 3).map(|l| l.into_iter().map(|p| turn(p, rot)).collect()).collect();
        let loops: Vec<Vec<P>> = if matches!(code, 6 | 7) { loops } else { loops.into_iter().map(anticlockwise).collect() };
        acc = combine(&acc, &loops, if dark { OverlayRule::Union } else { OverlayRule::Difference });
    }
    acc
}

/// One primitive of an aperture macro, from its numbers (its code first): its loops, whether it
/// is drawn dark, and how far it is turned. None for a code Burin doesn't draw.
fn macro_primitive(v: &[f64], scale: f64, tol: f64) -> Option<(Vec<Vec<P>>, bool, f64)> {
    let get = |k: usize| v.get(k).copied().unwrap_or(0.0);
    let code = get(0) as i64;
    let dark = get(1) != 0.0;
    let s = |x: f64| x * scale;
    Some(match code {
        1 => (vec![round([s(get(3)), s(get(4))], s(get(2)) / 2.0, tol)], dark, get(5)),
        20 | 2 => (vec![thick_line([s(get(3)), s(get(4))], [s(get(5)), s(get(6))], s(get(2)))], dark, get(7)),
        21 => (vec![rectangle([s(get(4)), s(get(5))], s(get(2)), s(get(3)))], dark, get(6)),
        4 => {
            // No more corners than the line gives: the number said may be a damaged file's.
            let n = (get(2).max(0.0) as usize).min(v.len());
            let pts: Vec<P> = (0..=n).map(|k| [s(get(3 + 2 * k)), s(get(4 + 2 * k))]).collect();
            (vec![pts], dark, get(5 + 2 * n))
        }
        5 => (vec![regular([s(get(3)), s(get(4))], s(get(5)), get(2) as usize, 0.0)], dark, get(6)),
        6 => (target(v, scale, tol), true, get(9)),
        7 => {
            // A thermal: a ring with four gaps.
            let c = [s(get(1)), s(get(2))];
            let (outer, gap) = (s(get(3)), s(get(5)));
            let gaps = [rectangle(c, outer * 2.0, gap), rectangle(c, gap, outer * 2.0)];
            (combine(&ring(c, outer, s(get(4)), tol), &gaps, OverlayRule::Difference), true, get(6))
        }
        _ => return None,
    })
}

/// A ring between two diameters.
fn ring(c: P, outer: f64, inner: f64, tol: f64) -> Vec<Vec<P>> {
    combine(&[anticlockwise(round(c, outer / 2.0, tol))], &[anticlockwise(round(c, inner / 2.0, tol))], OverlayRule::Difference)
}

/// A target (a macro's code 6): rings within rings, and a cross.
fn target(v: &[f64], scale: f64, tol: f64) -> Vec<Vec<P>> {
    let get = |k: usize| v.get(k).copied().unwrap_or(0.0) * scale;
    let (c, thick, gap) = ([get(1), get(2)], get(4), get(5));
    let rings = v.get(6).copied().unwrap_or(0.0).clamp(0.0, 100.0) as usize;
    let cross = [rectangle(c, get(8), get(7)), rectangle(c, get(7), get(8))];
    let mut loops = combine(&[], &cross, OverlayRule::Union);
    for k in 0..rings {
        let outer = get(3) - 2.0 * k as f64 * (thick + gap);
        if outer > 0.0 {
            loops = combine(&loops, &ring(c, outer, (outer - 2.0 * thick).max(0.0), tol), OverlayRule::Union);
        }
    }
    loops
}

/// A straight line from `a` to `b` drawn `w` wide, as its four corners.
fn thick_line(a: P, b: P, w: f64) -> Vec<P> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = dx.hypot(dy).max(crate::geometry::geom::NIL);
    let n = [-dy / len * w / 2.0, dx / len * w / 2.0];
    vec![[a[0] - n[0], a[1] - n[1]], [b[0] - n[0], b[1] - n[1]], [b[0] + n[0], b[1] + n[1]], [a[0] + n[0], a[1] + n[1]]]
}

fn turn(p: P, degrees: f64) -> P {
    let (s, c) = degrees.to_radians().sin_cos();
    [p[0] * c - p[1] * s, p[0] * s + p[1] * c]
}

fn rectangle(c: P, w: f64, h: f64) -> Vec<P> {
    vec![
        [c[0] - w / 2.0, c[1] - h / 2.0],
        [c[0] + w / 2.0, c[1] - h / 2.0],
        [c[0] + w / 2.0, c[1] + h / 2.0],
        [c[0] - w / 2.0, c[1] + h / 2.0],
    ]
}

fn regular(c: P, diameter: f64, sides: usize, start_degrees: f64) -> Vec<P> {
    let sides = sides.clamp(3, 64);
    (0..sides)
        .map(|k| {
            let a = (start_degrees + 360.0 * k as f64 / sides as f64).to_radians();
            [c[0] + diameter / 2.0 * a.cos(), c[1] + diameter / 2.0 * a.sin()]
        })
        .collect()
}
