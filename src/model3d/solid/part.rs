//! One part built as a solid: slabs by depth, their faces and walls.

use super::corners::Corners;
use super::types::Face;
use super::{Flat, Removal, Ring, Solid};
use crate::geometry::geom::regions::{drop_spikes, loops_of, overlay, union_all, Shapes, SNAP_GRID};
use crate::geometry::geom::{signed_area, P};
use i_overlay::core::overlay_rule::OverlayRule;
use std::collections::HashMap;

/// One part as a solid, the way a CAD program models it: its outline extruded to the board's
/// `thickness`, less each removal cut straight down to its depth (through when as deep as the
/// board). Flat floors and straight walls, every line from the drawing. Lengths times `scale`.
pub fn part_solid(outline: &Shapes, removals: &[Removal], thickness: f64, scale: f64) -> Option<Solid> {
    let part = loops_of(outline);
    let bottom = -thickness;
    let through: Vec<Vec<P>> = union_all(removals.iter().filter(|r| r.depth >= thickness - crate::geometry::geom::NEAR).map(|r| &r.region));
    let base =
        if through.is_empty() { overlay(&part, &[], OverlayRule::Subject) } else { overlay(&part, &through, OverlayRule::Difference) };
    if base.is_empty() {
        return None;
    }
    let levels = cut_levels(removals, thickness);
    let slabs = slabs_at(&base, removals, &levels, thickness);
    let faces = welded_faces(slab_faces(&slabs, &levels, bottom), &slabs);
    let corners = Corners::of(&faces, &slabs);
    let s = |p: [f64; 3]| [p[0] * scale, p[1] * scale, p[2] * scale];
    let mut walls: Vec<Vec<[f64; 3]>> = Vec::new();
    let mut rings: Vec<Ring> = Vec::new();
    for (j, slab) in slabs.iter().enumerate() {
        let (top, low) = (levels[j], levels.get(j + 1).copied().unwrap_or(bottom));
        for ring in slab.iter().flatten().map(|r| corners.refine(r)).filter(|r| r.len() >= 3) {
            rings.push(Ring { pts: ring.iter().map(|p| [p[0] * scale, p[1] * scale]).collect(), low: low * scale, top: top * scale });
            for k in 0..ring.len() {
                let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
                walls.push(vec![s([a[0], a[1], low]), s([b[0], b[1], low]), s([b[0], b[1], top]), s([a[0], a[1], top])]);
            }
        }
    }
    let mut flats: Vec<Flat> = Vec::new();
    for (z, shapes, up) in &faces {
        for shape in shapes {
            let loops: Vec<Vec<P>> = shape
                .iter()
                .map(|r| corners.refine(r))
                .filter(|r| r.len() >= 3)
                .map(|full| {
                    let full: Vec<P> = full.into_iter().map(|p| [p[0] * scale, p[1] * scale]).collect();
                    if *up {
                        full
                    } else {
                        full.into_iter().rev().collect()
                    }
                })
                .collect();
            if !loops.is_empty() {
                flats.push(Flat { z: z * scale, loops, up: *up });
            }
        }
    }
    Some(Solid { flats, rings, walls })
}

/// The levels of a part: the top, then each depth something is cut to, deepest last.
fn cut_levels(removals: &[Removal], thickness: f64) -> Vec<f64> {
    let mut levels: Vec<f64> = vec![0.0];
    for r in removals.iter().filter(|r| r.depth > crate::geometry::geom::NEAR && r.depth < thickness - crate::geometry::geom::NEAR) {
        levels.push(-r.depth);
    }
    levels.sort_by(|a, b| b.total_cmp(a));
    levels.dedup_by(|a, b| (*b - *a).abs() < crate::geometry::geom::NEAR);
    levels
}

/// One slab per level: the part less everything cut deeper than its top; each inside the one below.
fn slabs_at(base: &Shapes, removals: &[Removal], levels: &[f64], thickness: f64) -> Vec<Shapes> {
    levels
        .iter()
        .map(|level| {
            let deeper: Vec<Vec<P>> = union_all(
                removals
                    .iter()
                    .filter(|r| r.depth > -level + crate::geometry::geom::NEAR && r.depth < thickness - crate::geometry::geom::NEAR)
                    .map(|r| &r.region),
            );
            if deeper.is_empty() {
                base.clone()
            } else {
                overlay(&loops_of(base), &deeper, OverlayRule::Difference)
            }
        })
        .collect()
}

/// The faces: each slab's top less the slab above it, and the underside.
fn slab_faces(slabs: &[Shapes], levels: &[f64], bottom: f64) -> Vec<Face> {
    let mut faces: Vec<Face> = Vec::new();
    for j in 0..slabs.len() {
        let top = if j == 0 { slabs[0].clone() } else { overlay(&loops_of(&slabs[j]), &loops_of(&slabs[j - 1]), OverlayRule::Difference) };
        if !top.is_empty() {
            faces.push((levels[j], top, true));
        }
    }
    faces.push((bottom, slabs.last().cloned().unwrap_or_default(), false));
    faces
}

/// Each face's points welded onto the slabs' outline points they stand for: a boolean operation
/// can round a point one step of the grid the other way, which would leave an edge matching no
/// wall.
fn welded_faces(faces: Vec<Face>, slabs: &[Shapes]) -> Vec<Face> {
    let weld_key = |p: P| ((p[0] / (SNAP_GRID * 4.0)).floor() as i64, (p[1] / (SNAP_GRID * 4.0)).floor() as i64);
    let mut slab_points: HashMap<(i64, i64), Vec<P>> = HashMap::new();
    for p in slabs.iter().flatten().flatten().flatten() {
        slab_points.entry(weld_key(*p)).or_default().push(*p);
    }
    let weld = |p: P| -> P {
        let (kx, ky) = weld_key(p);
        let mut best: Option<(f64, P)> = None;
        for dx in -1..=1 {
            for dy in -1..=1 {
                for q in slab_points.get(&(kx + dx, ky + dy)).into_iter().flatten() {
                    let d = (q[0] - p[0]).hypot(q[1] - p[1]);
                    if d <= SNAP_GRID * 3.0 && best.is_none_or(|(b, _)| d < b) {
                        best = Some((d, *q));
                    }
                }
            }
        }
        best.map_or(p, |(_, q)| q)
    };
    let welded_loop = |l: Vec<P>| -> Vec<P> {
        let mut out: Vec<P> = Vec::with_capacity(l.len());
        for p in l.into_iter().map(weld) {
            if out.last() != Some(&p) {
                out.push(p);
            }
        }
        while out.len() > 1 && out.first() == out.last() {
            out.pop();
        }
        drop_spikes(out)
    };
    faces
        .into_iter()
        .map(|(z, shapes, up)| {
            let shapes: Shapes = shapes
                .into_iter()
                .filter_map(|shape| {
                    let loops: Vec<Vec<P>> = shape
                        .into_iter()
                        .map(welded_loop)
                        // A loop narrower on average than a few grid steps is a sliver left
                        // between two edges that are one, not a face.
                        .filter(|l| {
                            l.len() >= 3 && 2.0 * signed_area(l).abs() / perimeter(l).max(crate::geometry::geom::NIL) > SNAP_GRID * 10.0
                        })
                        .collect();
                    (!loops.is_empty() && signed_area(&loops[0]) > 0.0).then_some(loops)
                })
                .collect();
            (z, shapes, up)
        })
        .collect()
}

/// A loop's perimeter.
fn perimeter(l: &[P]) -> f64 {
    (0..l.len()).map(|k| (l[(k + 1) % l.len()][0] - l[k][0]).hypot(l[(k + 1) % l.len()][1] - l[k][1])).sum()
}
