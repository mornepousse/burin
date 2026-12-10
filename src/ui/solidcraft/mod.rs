//! The machined parts as a SolidCraft design, built the way a person models them there: a
//! `thickness` parameter, then for each part a component holding a sketch of its outline (lines,
//! arcs and circles, its through holes in the same sketch) extruded to the thickness, and each
//! pocket, drilling or groove sketched and cut down from the top to its own depth parameter.
//! Change a parameter in SolidCraft and the parts rebuild. Written as a script of SolidCraft's
//! own commands, which its command line replays into a design (`.sc`). Burin's own.

use crate::geom::P;
use crate::model3d::solid::{loops_of, overlay, union_all, Removal, Shapes};
use i_overlay::core::overlay_rule::OverlayRule;
use pieces::Pieces;
use serde_json::{json, Value};

pub(super) use installed::{command_line, program, write_design};

mod curve;
mod installed;
mod pieces;
#[cfg(test)]
mod tests;

/// The narrowest loop kept, on average (twice its area over its perimeter), in the drawing's
/// units: narrower, it is a sliver left where two tool bands meet, which no one would draw and
/// which leaves a CAD program unsure what region a point is in.
const NARROWEST: f64 = 0.01;

/// One part: the name it gets in SolidCraft, its outline and what is cut into it.
pub(super) struct Part {
    pub name: String,
    pub outline: Shapes,
    pub removals: Vec<Removal>,
}

/// The script building every part, lengths times `scale` (to millimetres).
pub(super) fn script(parts: &[Part], thickness: f64, scale: f64) -> Value {
    let mm = |v: f64| v * scale;
    let through = |d: f64| d >= thickness - crate::geom::NEAR;
    // Each depth something is cut to, shallowest first: one parameter each.
    let mut depths: Vec<f64> =
        parts.iter().flat_map(|p| p.removals.iter().map(|r| r.depth)).filter(|d| *d > crate::geom::NEAR && !through(*d)).collect();
    depths.sort_by(f64::total_cmp);
    depths.dedup_by(|a, b| (*a - *b).abs() < crate::geom::NEAR);
    let mut commands =
        vec![json!({"command": "parameters.add", "params": {"name": "thickness", "expression": format!("{} mm", number(mm(thickness)))}})];
    for (k, d) in depths.iter().enumerate() {
        commands.push(json!({"command": "parameters.add", "params": {"name": format!("depth_{}", k + 1), "expression": format!("{} mm", number(mm(*d)))}}));
    }
    let point = |p: P| json!([number(mm(p[0])), number(mm(p[1]))]);
    for part in parts {
        let outline = loops_of(&part.outline);
        let holes: Vec<Vec<P>> = union_all(part.removals.iter().filter(|r| through(r.depth)).map(|r| &r.region));
        let base = clean(if holes.is_empty() {
            overlay(&outline, &[], OverlayRule::Subject)
        } else {
            overlay(&outline, &holes, OverlayRule::Difference)
        });
        if base.is_empty() {
            continue;
        }
        let base_loops = loops_of(&base);
        // The floors: each depth's face is what is cut to that depth and no deeper.
        let covered = |d: f64| -> Vec<Vec<P>> {
            let at: Vec<Vec<P>> =
                union_all(part.removals.iter().filter(|r| r.depth > d - crate::geom::NEAR && !through(r.depth)).map(|r| &r.region));
            if at.is_empty() {
                at
            } else {
                loops_of(&overlay(&at, &base_loops, OverlayRule::Intersect))
            }
        };
        let floors: Vec<(usize, Shapes)> = depths
            .iter()
            .enumerate()
            .filter_map(|(k, d)| {
                let here = covered(*d);
                if here.is_empty() {
                    return None;
                }
                let deeper = depths.get(k + 1).map(|n| covered(*n)).unwrap_or_default();
                let face = clean(if deeper.is_empty() {
                    overlay(&here, &[], OverlayRule::Subject)
                } else {
                    overlay(&here, &deeper, OverlayRule::Difference)
                });
                (!face.is_empty()).then_some((k, face))
            })
            .collect();
        // Every edge once, in pieces between the points where outlines meet, each piece drawn
        // with the same curves in every sketch it bounds: a pocket's wall along the part's edge
        // is then the very same surface as the edge, as when a person reuses one sketch.
        let mut faces: Vec<&Shapes> = vec![&base];
        faces.extend(floors.iter().map(|(_, f)| f));
        let pieces = Pieces::of(&faces);
        commands.push(json!({"command": "component.create", "params": {"name": part.name}}));
        pieces.sketch(&mut commands, 0, scale);
        commands.push(json!({"command": "solid.extrude", "params": {
            "distance": "thickness",
            "profiles": base.iter().map(|shape| json!({"point": point(inner_point(shape))})).collect::<Vec<_>>(),
            "operation": "new",
            "name": "Outline",
            "body_name": part.name,
        }}));
        for (f, (k, face)) in floors.iter().enumerate() {
            pieces.sketch(&mut commands, f + 1, scale);
            commands.push(json!({"command": "solid.extrude", "params": {
                "distance": format!("depth_{}", k + 1),
                "profiles": face.iter().map(|shape| json!({"point": point(inner_point(shape))})).collect::<Vec<_>>(),
                "operation": "cut",
                "start_offset": "thickness",
                "direction": "negative",
                "name": format!("Cut {}", k + 1),
                "targets": [part.name],
            }}));
        }
    }
    Value::Array(commands)
}

/// A point well inside one shape (its outline first, then its holes), to pick its region of a
/// sketch by: beside the middle of an edge of the outline, as far in as the shape allows.
fn inner_point(shape: &[Vec<P>]) -> P {
    let edges: Vec<(P, P)> = shape.iter().flat_map(|l| (0..l.len()).map(move |k| (l[k], l[(k + 1) % l.len()]))).collect();
    let clearance = |q: P| edges.iter().map(|(a, b)| crate::geom::dist2_seg(q, *a, *b).sqrt()).fold(f64::INFINITY, f64::min);
    let paths: Vec<crate::geom::Path> = shape.iter().map(|l| crate::geom::Path::closed(l.clone())).collect();
    let outline = &shape[0];
    let mut order: Vec<usize> = (0..outline.len()).collect();
    let length = |k: usize| {
        let (a, b) = (outline[k], outline[(k + 1) % outline.len()]);
        (b[0] - a[0]).hypot(b[1] - a[1])
    };
    order.sort_by(|a, b| length(*b).total_cmp(&length(*a)));
    for off in [2.0, 0.5, 0.1, 0.02] {
        for &k in &order {
            let (a, b) = (outline[k], outline[(k + 1) % outline.len()]);
            let len = length(k);
            if len < off {
                continue;
            }
            // The outline runs anticlockwise: inside is on its left.
            let q = [(a[0] + b[0]) / 2.0 - (b[1] - a[1]) / len * off, (a[1] + b[1]) / 2.0 + (b[0] - a[0]) / len * off];
            if crate::geom::inside_even_odd(paths.iter(), q) && clearance(q) >= off * 0.9 {
                return q;
            }
        }
    }
    let (a, b) = (outline[0], outline[1]);
    let len = (b[0] - a[0]).hypot(b[1] - a[1]).max(crate::geom::NIL);
    [(a[0] + b[0]) / 2.0 - (b[1] - a[1]) / len * 1e-3, (a[1] + b[1]) / 2.0 + (b[0] - a[0]) / len * 1e-3]
}

/// `shapes` without their slivers and with points closer than a thousandth taken as one.
fn clean(shapes: Shapes) -> Shapes {
    let wide = |l: &Vec<P>| {
        let perimeter: f64 = (0..l.len()).map(|k| (l[(k + 1) % l.len()][0] - l[k][0]).hypot(l[(k + 1) % l.len()][1] - l[k][1])).sum();
        l.len() >= 3 && 2.0 * crate::geom::signed_area(l).abs() / perimeter.max(crate::geom::NIL) > NARROWEST
    };
    let loops: Vec<Vec<P>> = loops_of(&shapes)
        .into_iter()
        .map(|l| {
            let mut out: Vec<P> = Vec::with_capacity(l.len());
            for p in l {
                if out.last().is_none_or(|q: &P| (q[0] - p[0]).hypot(q[1] - p[1]) > 1e-3) {
                    out.push(p);
                }
            }
            while out.len() > 1 && (out[0][0] - out[out.len() - 1][0]).hypot(out[0][1] - out[out.len() - 1][1]) <= 1e-3 {
                out.pop();
            }
            out
        })
        .filter(wide)
        .collect();
    overlay(&loops, &[], OverlayRule::Subject)
        .into_iter()
        .map(|shape| shape.into_iter().filter(wide).collect::<Vec<_>>())
        .filter(|s| !s.is_empty() && wide(&s[0]))
        .collect()
}

/// A number as SolidCraft reads it, without the noise of the last digits.
fn number(v: f64) -> f64 {
    let r = (v * 1e6).round() / 1e6;
    if r == 0.0 {
        0.0
    } else {
        r
    }
}
