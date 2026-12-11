//! A solid, or several in an assembly, written as a STEP file.

use super::arcs::Arcs;
use super::keys::{k2, kz, PointKey};
use super::writer::Writer;
use super::{Flat, Ring, Solid};
use crate::geometry::geom::regions::SNAP_GRID;
use crate::geometry::geom::P;
use std::collections::HashMap;

/// The entities every STEP file here shares: millimetres, the geometric context, and the
/// application, product and definition contexts.
struct StepContexts {
    geometry: usize,
    product: usize,
    definition: usize,
}

/// The solid as a STEP file (AP214) named `name`: flat faces and walls, the drawing's arcs as
/// arcs and the walls along them as cylinders, as a CAD program models them.
pub fn step_text(solid: &Solid, name: &str) -> String {
    let name = step_name(name);
    let mut w = Writer { lines: Vec::new(), vertices: HashMap::new(), edges: HashMap::new() };
    let brep = brep_into(&mut w, solid, &name);
    let c = contexts_into(&mut w);
    product_into(&mut w, &c, &name, "ADVANCED_BREP_SHAPE_REPRESENTATION", &[brep]);
    step_file(&name, w)
}

/// Every part in one STEP assembly named `name`: each part a product of its own placed in the
/// assembly where it lies on the sheet (`NEXT_ASSEMBLY_USAGE_OCCURRENCE`, with an identity
/// placement), so a CAD program opens them all at once as separate components to put together.
pub fn step_assembly(parts: &[(String, Solid)], name: &str) -> String {
    let name = step_name(name);
    let mut w = Writer { lines: Vec::new(), vertices: HashMap::new(), edges: HashMap::new() };
    let c = contexts_into(&mut w);
    let (whole, whole_rep, whole_axis) = product_into(&mut w, &c, &name, "SHAPE_REPRESENTATION", &[]);
    for (k, (part, solid)) in parts.iter().enumerate() {
        let part = step_name(part);
        let brep = brep_into(&mut w, solid, &part);
        let (definition, rep, axis) = product_into(&mut w, &c, &part, "ADVANCED_BREP_SHAPE_REPRESENTATION", &[brep]);
        let usage = w.add(format!("NEXT_ASSEMBLY_USAGE_OCCURRENCE('{}','{part}','',#{whole},#{definition},$)", k + 1));
        let usage_shape = w.add(format!("PRODUCT_DEFINITION_SHAPE('','',#{usage})"));
        let moved = w.add(format!("ITEM_DEFINED_TRANSFORMATION('','',#{axis},#{whole_axis})"));
        let relation = w.add(format!("(REPRESENTATION_RELATIONSHIP('','',#{rep},#{whole_rep})REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION(#{moved})SHAPE_REPRESENTATION_RELATIONSHIP())"));
        w.add(format!("CONTEXT_DEPENDENT_SHAPE_REPRESENTATION(#{relation},#{usage_shape})"));
    }
    step_file(&name, w)
}

/// The walls with those standing one on the other merged into one, where no face meets them in
/// between: a hole through a part with a pocket is one wall from top to bottom, as drawn.
fn stacked(solid: &Solid) -> Vec<Ring> {
    let at_faces: std::collections::HashSet<(i64, PointKey)> =
        solid.flats.iter().flat_map(|f| f.loops.iter().flatten().map(move |p| (kz(f.z), k2(*p)))).collect();
    let mut rings: Vec<Option<Ring>> = solid.rings.iter().cloned().map(Some).collect();
    let sign = |r: &Ring| {
        let mut keys: Vec<PointKey> = r.pts.iter().map(|p| k2(*p)).collect();
        keys.sort();
        keys
    };
    let mut by_foot: HashMap<(i64, Vec<PointKey>), usize> = HashMap::new();
    for (i, r) in rings.iter().enumerate() {
        // Every ring is still there (Some) until the merging below takes them.
        by_foot.insert((kz(r.as_ref().unwrap().low), sign(r.as_ref().unwrap())), i);
    }
    let mut order: Vec<usize> = (0..rings.len()).collect();
    // Still all there before the merging.
    order.sort_by(|a, b| rings[*a].as_ref().unwrap().low.total_cmp(&rings[*b].as_ref().unwrap().low));
    for i in order {
        let Some(mut r) = rings[i].take() else { continue };
        let key = sign(&r);
        while !r.pts.iter().any(|p| at_faces.contains(&(kz(r.top), k2(*p)))) {
            let Some(&j) = by_foot.get(&(kz(r.top), key.clone())) else { break };
            let Some(above) = rings[j].take() else { break };
            r.top = above.top;
        }
        rings[i] = Some(r);
    }
    rings.into_iter().flatten().collect()
}

/// A STEP name: no quote, backslash or letter outside ASCII.
fn step_name(name: &str) -> String {
    name.chars().map(|c| if c == '\'' || c == '\\' || !c.is_ascii() { '_' } else { c }).collect()
}

/// The solid's faces, edges and points written out, and its boundary (`MANIFOLD_SOLID_BREP`):
/// flat faces and walls, the drawing's arcs as arcs and the walls along them as cylinders.
fn brep_into(w: &mut Writer, solid: &Solid, name: &str) -> usize {
    // Within the drawing's points: kept on a grid of 1e-4 of the job's unit, an inch at most.
    let rings = stacked(solid);
    let arcs = Arcs::find(&solid.flats, &rings, SNAP_GRID * 4.0 * 25.4);
    w.vertices.clear();
    w.edges.clear();
    let mut faces: Vec<usize> = Vec::new();
    for flat in &solid.flats {
        faces.push(flat_face_into(w, &arcs, flat));
    }
    // Each wall from one end to the next: its foot along, up, its top back, down.
    for ring in &rings {
        let pieces = arcs.pieces(&ring.pts, ring.top);
        for (pts, c) in pieces {
            faces.push(wall_face_into(w, &arcs, ring, &pts, c));
        }
    }
    let list: Vec<String> = faces.iter().map(|f| format!("#{f}")).collect();
    let shell = w.add(format!("CLOSED_SHELL('',({}))", list.join(",")));
    w.add(format!("MANIFOLD_SOLID_BREP('{name}',#{shell})"))
}

/// A point of the drawing at the height `z`, put on its circle when it ends an arc.
fn lifted(arcs: &Arcs, p: P, z: f64) -> [f64; 3] {
    let p = arcs.at(p);
    [p[0], p[1], z]
}

/// One flat face written out: its loops as bounds, on its plane.
fn flat_face_into(w: &mut Writer, arcs: &Arcs, flat: &Flat) -> usize {
    let mut bounds = Vec::new();
    for (k, l) in flat.loops.iter().enumerate() {
        let edges: Vec<(usize, bool)> = arcs
            .pieces(l, flat.z)
            .into_iter()
            .map(|(pts, c)| {
                let pts: Vec<[f64; 3]> = pts.iter().map(|p| lifted(arcs, *p, flat.z)).collect();
                w.edge(&pts, c.map(|c| (c, arcs.circles[c])))
            })
            .collect();
        bounds.push(format!("#{}", w.bound(&edges, k == 0)));
    }
    let axis = w.placement([0.0, 0.0, flat.z], [0.0, 0.0, if flat.up { 1.0 } else { -1.0 }], [1.0, 0.0, 0.0]);
    let plane = w.add(format!("PLANE('',#{axis})"));
    w.add(format!("ADVANCED_FACE('',({}),#{plane},.T.)", bounds.join(",")))
}

/// One piece of a wall written out, from one end of an edge to the next: flat along a line, a
/// cylinder along an arc of the circle `c`.
fn wall_face_into(w: &mut Writer, arcs: &Arcs, ring: &Ring, pts: &[P], c: Option<usize>) -> usize {
    let low: Vec<[f64; 3]> = pts.iter().map(|p| lifted(arcs, *p, ring.low)).collect();
    let top: Vec<[f64; 3]> = pts.iter().rev().map(|p| lifted(arcs, *p, ring.top)).collect();
    let circle = c.map(|c| (c, arcs.circles[c]));
    let (a, b) = (low[0], low[low.len() - 1]);
    let edges = [w.edge(&low, circle), w.edge(&[b, top[0]], None), w.edge(&top, circle), w.edge(&[top[top.len() - 1], a], None)];
    let bound = w.bound(&edges, true);
    let (dx, dy) = (low[1][0] - a[0], low[1][1] - a[1]);
    match circle {
        None => {
            let len = dx.hypot(dy).max(crate::geometry::geom::NIL);
            let axis = w.placement(a, [dy / len, -dx / len, 0.0], [0.0, 0.0, 1.0]);
            let plane = w.add(format!("PLANE('',#{axis})"));
            w.add(format!("ADVANCED_FACE('',(#{bound}),#{plane},.T.)"))
        }
        Some((_, c)) => {
            let axis = w.placement([c.c[0], c.c[1], 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
            let surface = w.add(format!("CYLINDRICAL_SURFACE('',#{axis},{:.6})", c.r));
            // Facing away from the axis where the part is on the axis's side.
            let mid = [(a[0] + low[1][0]) / 2.0, (a[1] + low[1][1]) / 2.0];
            let outwards = dy * (mid[0] - c.c[0]) - dx * (mid[1] - c.c[1]) > 0.0;
            w.add(format!("ADVANCED_FACE('',(#{bound}),#{surface},{})", if outwards { ".T." } else { ".F." }))
        }
    }
}

fn contexts_into(w: &mut Writer) -> StepContexts {
    let mm = w.add("(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.))".into());
    let rad = w.add("(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.))".into());
    let sr = w.add("(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT())".into());
    let fuzz = w.add(format!("UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-06),#{mm},'distance_accuracy_value','')"));
    let geometry = w.add(format!("(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#{fuzz}))GLOBAL_UNIT_ASSIGNED_CONTEXT((#{mm},#{rad},#{sr}))REPRESENTATION_CONTEXT('',''))"));
    let app = w.add("APPLICATION_CONTEXT('automotive design')".into());
    w.add(format!("APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,#{app})"));
    let product = w.add(format!("PRODUCT_CONTEXT('',#{app},'mechanical')"));
    let definition = w.add(format!("PRODUCT_DEFINITION_CONTEXT('part definition',#{app},'design')"));
    StepContexts { geometry, product, definition }
}

/// A product named `name` with its shape `items` (a representation of `kind`): its definition,
/// its representation and its placement at the origin.
fn product_into(w: &mut Writer, c: &StepContexts, name: &str, kind: &str, items: &[usize]) -> (usize, usize, usize) {
    let axis = w.placement([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
    let list: Vec<String> = items.iter().chain(std::iter::once(&axis)).map(|i| format!("#{i}")).collect();
    let rep = w.add(format!("{kind}('{name}',({}),#{})", list.join(","), c.geometry));
    let product = w.add(format!("PRODUCT('{name}','{name}','',(#{}))", c.product));
    w.add(format!("PRODUCT_RELATED_PRODUCT_CATEGORY('part',$,(#{product}))"));
    let formation = w.add(format!("PRODUCT_DEFINITION_FORMATION('','',#{product})"));
    let definition = w.add(format!("PRODUCT_DEFINITION('design','',#{formation},#{})", c.definition));
    let shape = w.add(format!("PRODUCT_DEFINITION_SHAPE('','',#{definition})"));
    w.add(format!("SHAPE_DEFINITION_REPRESENTATION(#{shape},#{rep})"));
    (definition, rep, axis)
}

fn step_file(name: &str, w: Writer) -> String {
    format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('Burin carved piece'),'2;1');\nFILE_NAME('{name}.step','',(''),(''),'Burin','Burin','');\nFILE_SCHEMA(('AUTOMOTIVE_DESIGN {{ 1 0 10303 214 1 1 1 1 }}'));\nENDSEC;\nDATA;\n{}\nENDSEC;\nEND-ISO-10303-21;\n",
        w.lines.join("\n")
    )
}
