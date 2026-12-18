//! A polyline of a drawing, with its bowed sides.

use super::entity::Entity;
use crate::import::Budget;
use burin_geometry::geom::{bow_points, Path, P};

/// Flags of a POLYLINE that is a 3D mesh or a 3D body of faces, not a line.
const MESH: i64 = 16 | 64;
/// Flag of a VERTEX that only pulls a smoothed polyline, which doesn't go through it.
const CONTROL_POINT: i64 = 16;

/// The points of a polyline, and how far the side after each bows out.
#[derive(Default)]
struct Corners {
    pts: Vec<P>,
    bulges: Vec<f64>,
}

impl Corners {
    fn add(&mut self, p: P, bulge: f64) {
        self.pts.push(p);
        self.bulges.push(bulge);
    }
}

/// Whether the entity is a POLYLINE that holds a 3D mesh.
pub(super) fn is_mesh(e: &Entity) -> bool {
    e.kind == "POLYLINE" && flags(header_of(e)) & MESH != 0
}

/// A polyline with its bowed sides drawn in steps within `sag` of them; none with fewer than two
/// points. Its points are taken from `budget` as they are made.
pub(super) fn polyline_path(e: &Entity, sag: f64, budget: &mut Budget) -> Option<Path> {
    let header = header_of(e);
    let corners = if e.kind == "POLYLINE" { vertices(&e.fields[header.len()..]) } else { light_corners(header) };
    if corners.pts.len() < 2 {
        return None;
    }
    let closed = flags(header) & 1 == 1;
    Some(Path { pts: unbow_within(&corners.pts, &corners.bulges, closed, sag, budget), closed })
}

/// The corners with each bowed side between them in steps (`geom::unbow`), every side taken from
/// `budget` before it is kept: it stops at the first one refused.
pub(super) fn unbow_within(pts: &[P], bulges: &[f64], closed: bool, sag: f64, budget: &mut Budget) -> Vec<P> {
    let n = pts.len();
    if !budget.take_points(n) {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        out.push(pts[i]);
        if i + 1 == n && !closed {
            break;
        }
        let side = bow_points(pts[i], pts[(i + 1) % n], bulges.get(i).copied().unwrap_or(0.0), sag);
        if !budget.take_points(side.len()) {
            break;
        }
        out.extend(side);
    }
    out
}

/// The polyline's own pairs: for the old kind, those before its first VERTEX.
fn header_of<'a, 'b>(e: &'b Entity<'a>) -> &'b [(i32, &'a str)] {
    &e.fields[..e.fields.iter().position(|f| f.0 == 0).unwrap_or(e.fields.len())]
}

fn flags(fields: &[(i32, &str)]) -> i64 {
    number(fields, 70).unwrap_or(0.0) as i64
}

fn number(fields: &[(i32, &str)], code: i32) -> Option<f64> {
    fields.iter().find(|f| f.0 == code)?.1.parse().ok()
}

/// The corners of an old POLYLINE, each a VERTEX with pairs of its own.
fn vertices(fields: &[(i32, &str)]) -> Corners {
    let mut out = Corners::default();
    for vertex in fields.split(|f| f.0 == 0) {
        let (Some(x), Some(y)) = (number(vertex, 10), number(vertex, 20)) else { continue };
        if flags(vertex) & CONTROL_POINT == 0 {
            out.add([x, y], number(vertex, 42).unwrap_or(0.0));
        }
    }
    out
}

/// The corners of an LWPOLYLINE, all among its own pairs.
fn light_corners(fields: &[(i32, &str)]) -> Corners {
    let mut out = Corners::default();
    let mut x = None;
    for &(code, value) in fields {
        let value = value.parse::<f64>().ok();
        match code {
            10 => x = value,
            20 => {
                if let (Some(x), Some(y)) = (x.take(), value) {
                    out.add([x, y], 0.0);
                }
            }
            42 => {
                if let (Some(last), Some(bulge)) = (out.bulges.last_mut(), value) {
                    *last = bulge;
                }
            }
            _ => {}
        }
    }
    out
}
