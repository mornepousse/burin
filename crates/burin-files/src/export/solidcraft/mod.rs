//! The machined parts as a SolidCraft design, built the way a person models them there: a
//! `thickness` parameter, then for each part a component holding a sketch of its outline (lines,
//! arcs and circles, its through holes in the same sketch) extruded to the thickness, and each
//! pocket, drilling or groove sketched and cut down from the top to its own depth parameter.
//! Change a parameter in SolidCraft and the parts rebuild. Written as a script of SolidCraft's
//! own commands, which its command line replays into a design (`.sc`). Burin's own.

use burin_geometry::geom::regions::{loops_of, overlay, union_all, Shapes};
use burin_geometry::geom::{Path, NIL, P};
use burin_model3d::solid::Removal;
use i_overlay::core::overlay_rule::OverlayRule;
use pieces::Pieces;
use serde_json::{json, Value};

pub use installed::{command_line, program, write_design};

mod curve;
mod edge_net;
mod installed;
mod pieces;
#[cfg(test)]
mod tests;
mod welding;

/// The narrowest loop kept, on average (twice its area over its perimeter), in the drawing's
/// units: narrower, it is a sliver left where two tool bands meet, which no one would draw and
/// which leaves a CAD program unsure what region a point is in.
const NARROWEST: f64 = 0.01;

/// One part: the name it gets in SolidCraft, its outline and what is cut into it.
pub struct Part {
    pub name: String,
    pub outline: Shapes,
    pub removals: Vec<Removal>,
}

/// The script building every part, lengths times `scale` (to millimetres).
pub fn script(parts: &[Part], thickness: f64, scale: f64) -> Value {
    let depths = cut_depths(parts, thickness);
    let mut commands = parameter_commands(thickness, &depths, scale);
    for part in parts {
        part_commands(&mut commands, part, &depths, thickness, scale);
    }
    Value::Array(commands)
}

/// Whether a cut `d` deep goes right through the material.
fn through(d: f64, thickness: f64) -> bool {
    d >= thickness - burin_geometry::geom::NEAR
}

/// Each depth something is cut to, shallowest first: one parameter each.
fn cut_depths(parts: &[Part], thickness: f64) -> Vec<f64> {
    let mut depths: Vec<f64> = parts
        .iter()
        .flat_map(|p| p.removals.iter().map(|r| r.depth))
        .filter(|d| *d > burin_geometry::geom::NEAR && !through(*d, thickness))
        .collect();
    depths.sort_by(f64::total_cmp);
    depths.dedup_by(|a, b| (*a - *b).abs() < burin_geometry::geom::NEAR);
    depths
}

/// The design's parameters: the thickness, then one for each depth.
fn parameter_commands(thickness: f64, depths: &[f64], scale: f64) -> Vec<Value> {
    let mm = |v: f64| v * scale;
    let mut commands =
        vec![json!({"command": "parameters.add", "params": {"name": "thickness", "expression": format!("{} mm", number(mm(thickness)))}})];
    for (k, d) in depths.iter().enumerate() {
        commands.push(json!({"command": "parameters.add", "params": {"name": format!("depth_{}", k + 1), "expression": format!("{} mm", number(mm(*d)))}}));
    }
    commands
}

/// One part's commands: its component, its outline extruded to the thickness, and each floor
/// cut down to its depth. A part with nothing left of it adds nothing.
fn part_commands(commands: &mut Vec<Value>, part: &Part, depths: &[f64], thickness: f64, scale: f64) {
    let mm = |v: f64| v * scale;
    let point = |p: P| json!([number(mm(p[0])), number(mm(p[1]))]);
    let base = part_base(part, thickness);
    if base.is_empty() {
        return;
    }
    let floors = part_floors(part, &base, depths, thickness);
    // Every edge once, in pieces between the points where outlines meet, each piece drawn
    // with the same curves in every sketch it bounds: a pocket's wall along the part's edge
    // is then the very same surface as the edge, as when a person reuses one sketch.
    let mut faces: Vec<&Shapes> = vec![&base];
    faces.extend(floors.iter().map(|(_, f)| f));
    let pieces = Pieces::of(&faces);
    commands.push(json!({"command": "component.create", "params": {"name": part.name}}));
    pieces.sketch(commands, 0, scale);
    commands.push(json!({"command": "solid.extrude", "params": {
        "distance": "thickness",
        "profiles": base.iter().map(|shape| json!({"point": point(inner_point(shape))})).collect::<Vec<_>>(),
        "operation": "new",
        "name": "Outline",
        "body_name": part.name,
    }}));
    for (f, (k, face)) in floors.iter().enumerate() {
        pieces.sketch(commands, f + 1, scale);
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

/// The part's outline less what is cut right through it.
fn part_base(part: &Part, thickness: f64) -> Shapes {
    let outline = loops_of(&part.outline);
    let holes: Vec<Vec<P>> = union_all(part.removals.iter().filter(|r| through(r.depth, thickness)).map(|r| &r.region));
    clean(&if holes.is_empty() { overlay(&outline, &[], OverlayRule::Subject) } else { overlay(&outline, &holes, OverlayRule::Difference) })
}

/// The floors: each depth's face is what is cut to that depth and no deeper, with the number of its depth.
fn part_floors(part: &Part, base: &Shapes, depths: &[f64], thickness: f64) -> Vec<(usize, Shapes)> {
    let base_loops = loops_of(base);
    let covered = |d: f64| -> Vec<Vec<P>> {
        let at: Vec<Vec<P>> = union_all(
            part.removals.iter().filter(|r| r.depth > d - burin_geometry::geom::NEAR && !through(r.depth, thickness)).map(|r| &r.region),
        );
        if at.is_empty() {
            at
        } else {
            loops_of(&overlay(&at, &base_loops, OverlayRule::Intersect))
        }
    };
    depths
        .iter()
        .enumerate()
        .filter_map(|(k, d)| {
            let here = covered(*d);
            if here.is_empty() {
                return None;
            }
            let deeper = depths.get(k + 1).map(|n| covered(*n)).unwrap_or_default();
            let face = clean(&if deeper.is_empty() {
                overlay(&here, &[], OverlayRule::Subject)
            } else {
                overlay(&here, &deeper, OverlayRule::Difference)
            });
            (!face.is_empty()).then_some((k, face))
        })
        .collect()
}

/// A point well inside one shape (its outline first, then its holes), to pick its region of a
/// sketch by: beside the middle of an edge of the outline, as far in as the shape allows.
fn inner_point(shape: &[Vec<P>]) -> P {
    let edges: Vec<(P, P)> = shape.iter().flat_map(|l| (0..l.len()).map(move |k| (l[k], l[(k + 1) % l.len()]))).collect();
    let clearance = |q: P| edges.iter().map(|(a, b)| burin_geometry::geom::dist2_seg(q, *a, *b).sqrt()).fold(f64::INFINITY, f64::min);
    let paths: Vec<Path> = shape.iter().map(|l| Path::closed(l.clone())).collect();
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
            if burin_geometry::geom::inside_even_odd(paths.iter(), q) && clearance(q) >= off * 0.9 {
                return q;
            }
        }
    }
    let (a, b) = (outline[0], outline[1]);
    let len = (b[0] - a[0]).hypot(b[1] - a[1]).max(NIL);
    [(a[0] + b[0]) / 2.0 - (b[1] - a[1]) / len * 1e-3, (a[1] + b[1]) / 2.0 + (b[0] - a[0]) / len * 1e-3]
}

/// `shapes` without their slivers and with points closer than a thousandth taken as one.
fn clean(shapes: &Shapes) -> Shapes {
    let wide = |l: &Vec<P>| {
        let perimeter: f64 = (0..l.len()).map(|k| (l[(k + 1) % l.len()][0] - l[k][0]).hypot(l[(k + 1) % l.len()][1] - l[k][1])).sum();
        l.len() >= 3 && 2.0 * burin_geometry::geom::signed_area(l).abs() / perimeter.max(NIL) > NARROWEST
    };
    let loops: Vec<Vec<P>> = loops_of(shapes)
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
