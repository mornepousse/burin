//! One outline read from the stream: its lines, arcs and curves, and the tabs put on it.

use super::bytes::{f64_at, u16_at, u32_at};
use crate::geom::{bow_points, Path, P};

/// An outline, where it ends in the file, and where each of its pieces starts and ends.
type OutlineSpans = (Path, usize, Vec<(usize, usize)>);

/// The head of one piece of an outline: its kind (0 a line, 1 an arc, 2 a curve), the flag older
/// files tell lines from arcs by, and its two ends.
struct PieceHead {
    kind: u8,
    flag: u32,
    a: P,
    b: P,
}

/// How many steps a cubic curve is drawn in: more the more it bends, and enough that each strays
/// no more than `sag` from the curve (`geom::arc_sag` of the job's unit; steps of 1/n stray at most 3/4 × the larger second
/// difference of its points / n²; on the foot supports a 110 mm gentle side in the old 64 steps
/// missed the curve by 0.06 mm).
pub(crate) fn bezier_steps(a: P, c1: P, c2: P, b: P, sag: f64) -> usize {
    let span = (a[0] - c1[0]).hypot(a[1] - c1[1]) + (c1[0] - c2[0]).hypot(c1[1] - c2[1]) + (c2[0] - b[0]).hypot(c2[1] - b[1]);
    let chord = (a[0] - b[0]).hypot(a[1] - b[1]);
    let second =
        (a[0] - 2.0 * c1[0] + c2[0]).hypot(a[1] - 2.0 * c1[1] + c2[1]).max((c1[0] - 2.0 * c2[0] + b[0]).hypot(c1[1] - 2.0 * c2[1] + b[1]));
    let by_sag = (0.75 * second / sag).sqrt().ceil() as usize;
    (((span - chord).max(0.0) * 8.0).sqrt().ceil() as usize).min(58).saturating_add(6).max(by_sag).min(4096)
}

/// Where an outline's own data starts after its archive class tag at `at`: a class already met is
/// `0x8000` and its number; a new one is `0xFFFF`, its version, the name's length and the name, which must be
/// `vdContour`. A contour is written this way after the object's own header (contour version 2; header version 8: two marks of 16 bytes,
/// then numbers).
pub(super) fn contour_body(d: &[u8], at: usize) -> Option<usize> {
    let tag = u16_at(d, at)?;
    if tag == 0xFFFF {
        let len = u16_at(d, at + 4)? as usize;
        (d.get(at + 6..at + 6 + len)? == b"vdContour".as_slice()).then_some(at + 6 + len)
    } else if tag & 0x8000 != 0 {
        Some(at + 2)
    } else {
        None
    }
}

/// Reads one outline at `at`, returning it and where it ends.
/// Everything is checked, so that bytes that only look like an outline are turned down.
pub(super) fn outline_at(d: &[u8], at: usize) -> Option<(Path, usize)> {
    outline_spans_at(d, at).map(|(path, end, _)| (path, end))
}

/// An outline as `outline_at` reads it, with where each of its pieces starts and ends among its
/// points (counted before a closed outline's last point, its first again, is dropped).
pub(super) fn outline_spans_at(d: &[u8], at: usize) -> Option<OutlineSpans> {
    let version = u32_at(d, at)?;
    if !(4..=12).contains(&version) {
        return None;
    }
    if !(f64_at(d, at + 8)? > 0.0 && f64_at(d, at + 8)? < 10.0) {
        return None;
    }
    let count = u32_at(d, at + 26)? as usize;
    if count == 0 || count > 5_000_000 {
        return None;
    }
    let mut q = at + 30;
    let mut pts: Vec<P> = Vec::new();
    let mut spans: Vec<(usize, usize)> = Vec::new();
    for _ in 0..count {
        let (piece, after) = piece_head(d, q, version)?;
        match pts.last() {
            None => pts.push(piece.a),
            Some(l) if (l[0] - piece.a[0]).hypot(l[1] - piece.a[1]) > 0.05 => return None,
            _ => {}
        }
        let first = pts.len() - 1;
        q = piece_points(d, after, version, &piece, &mut pts)?;
        pts.push(piece.b);
        spans.push((first, pts.len() - 1));
    }
    let meets = (pts[0][0] - pts[pts.len() - 1][0]).hypot(pts[0][1] - pts[pts.len() - 1][1]) < 1e-3;
    if meets && pts.len() > 3 {
        pts.pop();
        return Some((Path::closed(pts), q, spans));
    }
    Some((Path::open(pts), q, spans))
}

/// A point written at `q` as two numbers, when they can be a place on a job.
fn point_at(d: &[u8], q: usize) -> Option<P> {
    let (x, y) = (f64_at(d, q)?, f64_at(d, q + 8)?);
    (x.is_finite() && y.is_finite() && x.abs() < 1e8 && y.abs() < 1e8).then_some([x, y])
}

/// The head of the piece of an outline written at `q`, and where the piece's own data starts.
fn piece_head(d: &[u8], mut q: usize, version: u32) -> Option<(PieceHead, usize)> {
    // Older files name each piece by its class, newer ones by one byte.
    let kind = if version >= 5 {
        q += 1;
        *d.get(q - 1)?
    } else {
        let tag = u16_at(d, q)?;
        q += if tag == 0xFFFF { 6 + u16_at(d, q + 4)? as usize } else { 2 };
        2
    };
    if u32_at(d, q)? != 2 {
        return None;
    }
    let flag = u32_at(d, q + 4)?;
    let (a, b) = (point_at(d, q + 8)?, point_at(d, q + 32)?);
    q += 56;
    if u32_at(d, q)? != 1 {
        return None;
    }
    q += 4;
    Some((PieceHead { kind, flag, a, b }, q))
}

/// The points of a piece between its two ends, read from its own data at `q` and put after
/// `pts`: none for a line, those of an arc or of a curve. Gives where the piece ends.
fn piece_points(d: &[u8], mut q: usize, version: u32, piece: &PieceHead, pts: &mut Vec<P>) -> Option<usize> {
    let (a, b) = (piece.a, piece.b);
    // Old files say straight or curved by the flag instead.
    let arc = if version >= 5 { piece.kind == 1 } else { piece.flag == 0 };
    match (piece.kind, arc) {
        (_, true) => {
            let bulge = f64_at(d, q)?;
            q += 8;
            if !bulge.is_finite() {
                return None;
            }
            // A project of this kind opens as a job in millimetres.
            pts.extend(bow_points(a, b, bulge, crate::geom::ARC_SAG_MM));
        }
        (2, false) if version >= 5 => {
            let (c1, c2) = (point_at(d, q)?, point_at(d, q + 16)?);
            q += 32;
            let steps = bezier_steps(a, c1, c2, b, crate::geom::ARC_SAG_MM);
            for i in 1..steps {
                let t = i as f64 / steps as f64;
                let u = 1.0 - t;
                let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                pts.push([
                    w[0] * a[0] + w[1] * c1[0] + w[2] * c2[0] + w[3] * b[0],
                    w[0] * a[1] + w[1] * c1[1] + w[2] * c2[1] + w[3] * b[1],
                ]);
            }
        }
        (0, false) | (2, false) => {}
        _ => return None,
    }
    Some(q)
}

/// The tabs put on a shape, read after its outline: the outline ends at `end`, then come a mark
/// of 16 bytes, `FF FF FF FF 00 00`, the number of tabs and each tab (`vcToolpathTab`: its place
/// on the outline, a contour carriage of version 1 with the piece it is on and how far along
/// that piece from 0 to 1, then the tab's own version, 1). Each
/// comes back as a point on the outline, found on its points `spans` mark out. Nothing when the
/// bytes there are anything else.
pub(super) fn tabs_after(d: &[u8], end: usize, pts: &[P], spans: &[(usize, usize)], closed: bool) -> Vec<P> {
    let mut out = Vec::new();
    if d.get(end + 16..end + 22) != Some(&[0xFF, 0xFF, 0xFF, 0xFF, 0, 0][..]) {
        return out;
    }
    let Some(count) = u32_at(d, end + 22) else { return out };
    if count > 10_000 {
        return out;
    }
    let mut q = end + 26;
    let n = pts.len();
    let at = |i: usize| if closed && i == n { pts[0] } else { pts[i.min(n - 1)] };
    for _ in 0..count {
        let Some(tag) = u16_at(d, q) else { return Vec::new() };
        if tag == 0xFFFF {
            let Some(len) = u16_at(d, q + 4) else { return Vec::new() };
            if d.get(q + 6..q + 6 + len as usize) != Some(b"vcToolpathTab".as_slice()) {
                return Vec::new();
            }
            q += 6 + len as usize;
        } else if tag & 0x8000 != 0 {
            q += 2;
        } else {
            return Vec::new();
        }
        // The place on the outline (version, piece,
        // parameter), then the tab's own version; both
        // refuse a version over 1.
        let (Some(place_version), Some(span), Some(t), Some(tab_version)) =
            (u32_at(d, q), u32_at(d, q + 4), f64_at(d, q + 8), u32_at(d, q + 16))
        else {
            return Vec::new();
        };
        if place_version > 1 || tab_version > 1 {
            return Vec::new();
        }
        q += 20;
        let Some(&(a, b)) = spans.get(span as usize) else { continue };
        if !(0.0..=1.0).contains(&t) || b <= a {
            continue;
        }
        // The piece's points are spaced evenly along its arc or curve, so t counts them.
        let place = a as f64 + t * (b - a) as f64;
        let k = (place.floor() as usize).min(b - 1);
        let f = place - k as f64;
        let (p0, p1) = (at(k), at(k + 1));
        out.push([p0[0] + (p1[0] - p0[0]) * f, p0[1] + (p1[1] - p0[1]) * f]);
    }
    out
}
