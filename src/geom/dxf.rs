//! DXF read and written the plain way: lines, arcs, circles, polylines and splines.

use super::{arc, circle, smooth_curve, unbow, Path, ARC_SAG_MM, NEAR, NIL, P};

/// What the pairs of a line, arc, circle or polyline give: its numbers by their code, or for a
/// polyline its points, how much each side bows out and its flags.
struct PlainEntity {
    fields: Vec<(i32, f64)>,
    poly: Vec<P>,
    bulges: Vec<f64>,
    flags: i64,
}

/// Reads a DXF spline: its control points when it has them, otherwise the points it passes through.
pub(crate) fn dxf_spline(fields: &[(i32, &str)]) -> Option<Path> {
    let num = |s: &str| s.parse::<f64>().unwrap_or(0.0);
    let (mut flags, mut degree) = (0i64, 3usize);
    let (mut knots, mut weights, mut control, mut fit) = (Vec::new(), Vec::new(), Vec::<P>::new(), Vec::<P>::new());
    let mut pending = None;
    for (code, value) in fields {
        match code {
            70 => flags = value.parse().unwrap_or(0),
            71 => degree = value.parse().unwrap_or(3),
            40 => knots.push(num(value)),
            41 => weights.push(num(value)),
            10 | 11 => pending = Some(num(value)),
            20 => control.extend(pending.take().map(|x| [x, num(value)])),
            21 => fit.extend(pending.take().map(|x| [x, num(value)])),
            _ => {}
        }
    }
    let mut pts = if control.len() > degree && knots.len() == control.len() + degree + 1 {
        spline_points(&control, &weights, &knots, degree)
    } else if fit.len() >= 2 {
        smooth_curve(&fit)
    } else {
        return None;
    };
    let first = pts[0];
    let meets = pts.last().is_some_and(|l| (l[0] - first[0]).hypot(l[1] - first[1]) < NEAR);
    if meets && pts.len() > 2 {
        pts.pop();
    }
    let closed = (flags & 1 == 1 || meets) && pts.len() >= 3;
    Some(Path { pts, closed })
}

/// Follows a spline along its knots, in steps fine enough for its number of control points.
fn spline_points(control: &[P], weights: &[f64], knots: &[f64], degree: usize) -> Vec<P> {
    let weight = |i: usize| weights.get(i).copied().filter(|w| *w > 0.0).unwrap_or(1.0);
    let (from, to) = (knots[degree], knots[control.len()]);
    let count = (control.len() * 8).clamp(16, 1024);
    let mut out = Vec::with_capacity(count + 1);
    for s in 0..=count {
        let t = from + (to - from) * s as f64 / count as f64;
        let mut span = degree;
        while span + 1 < control.len() && knots[span + 1] <= t {
            span += 1;
        }
        // De Boor's method, carrying each point's weight along.
        let mut d: Vec<[f64; 3]> = (0..=degree)
            .map(|j| {
                let i = span + j - degree;
                let w = weight(i);
                [control[i][0] * w, control[i][1] * w, w]
            })
            .collect();
        for r in 1..=degree {
            for j in (r..=degree).rev() {
                let i = span + j - degree;
                let under = knots[i + degree - r + 1] - knots[i];
                let a = if under.abs() < NIL { 0.0 } else { (t - knots[i]) / under };
                d[j] = std::array::from_fn(|k| (1.0 - a) * d[j - 1][k] + a * d[j][k]);
            }
        }
        let [x, y, w] = d[degree];
        out.push([x / w, y / w]);
    }
    out
}

pub fn dxf_read(text: &str) -> Vec<Path> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let pairs: Vec<(i32, &str)> =
        lines.as_chunks::<2>().0.iter().filter_map(|c| c[0].parse::<i32>().ok().map(|code| (code, c[1]))).collect();
    let mut out = Vec::new();
    let mut in_entities = false;
    let mut i = 0;
    while i < pairs.len() {
        let (code, value) = pairs[i];
        i += 1;
        if code == 2 && value == "ENTITIES" {
            in_entities = true;
        }
        if code != 0 || !in_entities {
            continue;
        }
        if value == "ENDSEC" {
            in_entities = false;
            continue;
        }
        let kind = value;
        if !matches!(kind, "LINE" | "ARC" | "CIRCLE" | "LWPOLYLINE" | "POLYLINE" | "SPLINE") {
            continue;
        }
        if kind == "SPLINE" {
            let start = i;
            while i < pairs.len() && pairs[i].0 != 0 {
                i += 1;
            }
            if let Some(p) = dxf_spline(&pairs[start..i]) {
                out.push(p);
            }
            continue;
        }
        let entity = plain_entity(&pairs, &mut i, kind);
        out.extend(plain_path(kind, &entity));
    }
    out
}

/// A number as a DXF file writes it; nought when it can't be read.
fn number(s: &str) -> f64 {
    s.parse::<f64>().unwrap_or(0.0)
}

/// Reads the pairs of the entity of this kind from pair `i` on, leaving `i` after them.
fn plain_entity(pairs: &[(i32, &str)], i: &mut usize, kind: &str) -> PlainEntity {
    let mut fields: Vec<(i32, f64)> = Vec::new();
    let mut poly: Vec<P> = Vec::new();
    // How much each side of a polyline bows out, by the point it starts from.
    let mut bulges: Vec<f64> = Vec::new();
    let mut flags = 0i64;
    let mut pending_x = None;
    while *i < pairs.len() {
        let (c, v) = pairs[*i];
        if c == 0 && !(kind == "POLYLINE" && v == "VERTEX") {
            break;
        }
        *i += 1;
        if c == 70 {
            flags = v.parse().unwrap_or(0);
        }
        if kind == "LWPOLYLINE" || kind == "POLYLINE" {
            if c == 10 {
                pending_x = Some(number(v));
            } else if c == 20 {
                if let Some(x) = pending_x.take() {
                    poly.push([x, number(v)]);
                    bulges.resize(poly.len(), 0.0);
                }
            } else if c == 42 && !poly.is_empty() {
                let last = poly.len() - 1;
                bulges[last] = number(v);
            }
        } else {
            fields.push((c, number(v)));
        }
    }
    if kind == "POLYLINE" {
        // The POLYLINE header's own 10/20 is a dummy origin, not a vertex.
        if poly.len() > 1 {
            poly.remove(0);
            bulges.remove(0);
        }
        while *i < pairs.len() && pairs[*i].1 != "ENTITIES" && pairs[*i].0 == 0 && pairs[*i].1 == "SEQEND" {
            *i += 1;
        }
    }
    PlainEntity { fields, poly, bulges, flags }
}

/// The line an entity of this kind draws, if it draws one.
fn plain_path(kind: &str, entity: &PlainEntity) -> Option<Path> {
    let get = |c: i32| entity.fields.iter().find(|f| f.0 == c).map_or(0.0, |f| f.1);
    match kind {
        "LINE" => Some(Path::open(vec![[get(10), get(20)], [get(11), get(21)]])),
        "CIRCLE" => Some(Path::closed(circle([get(10), get(20)], get(40)))),
        "ARC" => {
            let sweep = (get(51) - get(50)).rem_euclid(360.0);
            Some(Path::open(arc([get(10), get(20)], get(40), get(50), sweep)))
        }
        _ if entity.poly.len() >= 2 => {
            let closed = entity.flags & 1 == 1;
            // This plain reader isn't told the job's unit: its numbers are followed as millimetres.
            Some(Path { pts: unbow(&entity.poly, &entity.bulges, closed, ARC_SAG_MM), closed })
        }
        _ => None,
    }
}

pub fn dxf_write(paths: &[Path]) -> String {
    let mut s = String::from("0\nSECTION\n2\nENTITIES\n");
    for p in paths {
        s += &format!("0\nLWPOLYLINE\n8\n0\n90\n{}\n70\n{}\n", p.pts.len(), p.closed as i32);
        for q in &p.pts {
            s += &format!("10\n{:.5}\n20\n{:.5}\n", q[0], q[1]);
        }
    }
    s + "0\nENDSEC\n0\nEOF\n"
}
