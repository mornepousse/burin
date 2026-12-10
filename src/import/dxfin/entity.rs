//! One entity of a DXF drawing: its code/value pairs, and the lines it draws.

use crate::geom::{arc, circle, dxf_spline, unbow, Path, P};

/// One entity: its kind and its code/value pairs (a POLYLINE with its VERTEX pairs after it).
pub(super) struct Entity<'a> {
    pub(super) kind: &'a str,
    pub(super) fields: Vec<(i32, &'a str)>,
}

impl Entity<'_> {
    pub(super) fn text(&self, code: i32) -> Option<&str> {
        self.fields.iter().find(|f| f.0 == code).map(|f| f.1)
    }
    pub(super) fn num(&self, code: i32, default: f64) -> f64 {
        self.text(code).and_then(|v| v.trim().parse().ok()).unwrap_or(default)
    }
}

/// A block: its base point and what it holds.
pub(super) struct Block<'a> {
    pub(super) base: P,
    pub(super) entities: Vec<Entity<'a>>,
}

/// The entity starting at pair `i` (a 0 code), and where the next one starts.
pub(super) fn entity_at<'a>(pairs: &[(i32, &'a str)], i: usize) -> (Entity<'a>, usize) {
    let kind = pairs[i].1;
    let mut j = i + 1;
    while j < pairs.len() {
        let (c, v) = pairs[j];
        // A POLYLINE goes on through its VERTEX records to SEQEND.
        if c == 0 && !(kind == "POLYLINE" && v == "VERTEX") {
            break;
        }
        j += 1;
    }
    let fields = pairs[i + 1..j].to_vec();
    if kind == "POLYLINE" && pairs.get(j).is_some_and(|p| p.0 == 0 && p.1 == "SEQEND") {
        // SEQEND has its own pairs (its layer): skipped with it.
        j += 1;
        while j < pairs.len() && pairs[j].0 != 0 {
            j += 1;
        }
    }
    (Entity { kind, fields }, j)
}

/// An entity's own lines, where it is drawn (before any block's placing).
pub(super) fn entity_paths(e: &Entity, sag: f64) -> Vec<Path> {
    // Drawn seen from below (extrusion 0, 0, -1): its x is mirrored.
    let below = e.num(230, 1.0) < 0.0;
    let num = |c: i32| e.num(c, 0.0);
    match e.kind {
        "LINE" => vec![Path::open(vec![[num(10), num(20)], [num(11), num(21)]])],
        "CIRCLE" => vec![Path::closed(flipped(circle([num(10), num(20)], num(40)), below))],
        "ARC" => {
            let sweep = (num(51) - num(50)).rem_euclid(360.0);
            vec![Path::open(flipped(arc([num(10), num(20)], num(40), num(50), if sweep == 0.0 { 360.0 } else { sweep }), below))]
        }
        "ELLIPSE" => vec![ellipse_path(e, sag)],
        "LWPOLYLINE" | "POLYLINE" => polyline_path(e, sag, below).into_iter().collect(),
        "SPLINE" => dxf_spline(&e.fields).into_iter().collect(),
        _ => Vec::new(),
    }
}

/// The points mirrored in x when the entity is drawn seen from below.
fn flipped(pts: Vec<P>, below: bool) -> Vec<P> {
    if below {
        pts.into_iter().map(|p| [-p[0], p[1]]).collect()
    } else {
        pts
    }
}

/// An ellipse, or the part of one between two angles, in steps within `sag` of it.
fn ellipse_path(e: &Entity, sag: f64) -> Path {
    let num = |c: i32| e.num(c, 0.0);
    let c = [num(10), num(20)];
    let major = [num(11), num(21)];
    let ratio = e.num(40, 1.0);
    let minor = [-major[1] * ratio, major[0] * ratio];
    let (t0, mut t1) = (e.num(41, 0.0), e.num(42, std::f64::consts::TAU));
    if t1 <= t0 {
        t1 += std::f64::consts::TAU;
    }
    let whole = (t1 - t0 - std::f64::consts::TAU).abs() < crate::geom::SAME;
    let size = major[0].hypot(major[1]).max(crate::geom::SAME);
    // Steps no longer than a 200th of a turn, nor straying more than the arcs do.
    let steps = (((t1 - t0) / std::f64::consts::TAU * 200.0).ceil() as usize)
        .max(((t1 - t0) * (size / (8.0 * sag)).sqrt()).ceil() as usize)
        .clamp(8, 4000);
    let count = if whole { steps } else { steps + 1 };
    let pts: Vec<P> = (0..count)
        .map(|k| {
            let t = t0 + (t1 - t0) * k as f64 / steps as f64;
            [c[0] + t.cos() * major[0] + t.sin() * minor[0], c[1] + t.cos() * major[1] + t.sin() * minor[1]]
        })
        .collect();
    if whole {
        Path::closed(pts)
    } else {
        Path::open(pts)
    }
}

/// A polyline with its bowed sides drawn in steps within `sag` of them; none with fewer than two points.
fn polyline_path(e: &Entity, sag: f64, below: bool) -> Option<Path> {
    let mut poly: Vec<P> = Vec::new();
    let mut bulges: Vec<f64> = Vec::new();
    let mut pending_x = None;
    let mut flags = 0i64;
    let mut seen_flags = false;
    for &(c, v) in &e.fields {
        match c {
            70 if !seen_flags => {
                flags = v.trim().parse().unwrap_or(0);
                seen_flags = true;
            }
            10 => pending_x = v.trim().parse::<f64>().ok(),
            20 => {
                if let (Some(x), Ok(y)) = (pending_x.take(), v.trim().parse::<f64>()) {
                    poly.push([x, y]);
                    bulges.resize(poly.len(), 0.0);
                }
            }
            42 if !poly.is_empty() => {
                let last = poly.len() - 1;
                bulges[last] = v.trim().parse().unwrap_or(0.0);
            }
            _ => {}
        }
    }
    if e.kind == "POLYLINE" && poly.len() > 1 {
        // The POLYLINE header's own 10/20 is a dummy origin, not a vertex.
        poly.remove(0);
        bulges.remove(0);
    }
    if poly.len() < 2 {
        return None;
    }
    let closed = flags & 1 == 1;
    Some(Path { pts: flipped(unbow(&poly, &bulges, closed, sag), below), closed })
}
