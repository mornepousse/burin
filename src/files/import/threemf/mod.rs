//! Reading a 3MF model, what today's CAD programs and slicers save: the objects put on its
//! build plate, as triangles in millimetres.

use crate::base::i18n::tr;
use crate::model3d::mesh::Triangle;
use archive::Archive;
use roxmltree::{Document, Node};
use std::collections::HashMap;

mod archive;

/// Where the file is listed which model to start from.
const RELATIONS: &str = "_rels/.rels";
/// How deep objects made of objects are followed.
const DEEPEST: usize = 10;
/// The most triangles read.
const MOST_TRIANGLES: usize = 20_000_000;

/// Where a part goes: three rows of turning and scaling, then how far it is moved.
type Place = [f64; 12];

/// The place that moves nothing.
const UNMOVED: Place = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0];

/// An object of a model: triangles of its own, or other objects put together.
#[derive(Default)]
struct Object {
    triangles: Vec<[[f64; 3]; 3]>,
    parts: Vec<Part>,
}

/// An object put somewhere: the file of the archive it is in, its number, and its place.
struct Part {
    file: String,
    id: String,
    place: Place,
}

/// One model file of the archive.
#[derive(Default)]
struct Model {
    objects: HashMap<String, Object>,
    /// What is on the build plate.
    build: Vec<Part>,
    millimetres: f64,
}

/// Whether a file is an archive, as a 3MF is.
pub fn is_archive(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04")
}

/// The triangles of a 3MF file.
pub fn read(bytes: &[u8]) -> Result<Vec<Triangle>, String> {
    let nothing = || tr("This file has no 3D surface this program can read.").to_string();
    let archive = Archive::open(bytes).ok_or_else(nothing)?;
    let start = start_of(&archive).ok_or_else(nothing)?;
    let mut models: HashMap<String, Model> = HashMap::new();
    load(&archive, &start, &mut models)?;
    let mut out = Vec::new();
    if let Some(model) = models.get(&start) {
        for part in &model.build {
            put(&models, part, &UNMOVED, 0, &mut out);
        }
    }
    if out.is_empty() {
        return Err(nothing());
    }
    Ok(out)
}

/// The model file to start from: the one the archive names, or the only one it has.
fn start_of(archive: &Archive) -> Option<String> {
    let named = archive.text(RELATIONS).and_then(|text| {
        let doc = Document::parse(&text).ok()?;
        let model = doc.descendants().find(|n| n.attribute("Type").is_some_and(|t| t.ends_with("/3dmodel")))?;
        Some(model.attribute("Target")?.trim_start_matches('/').to_string())
    });
    named.or_else(|| archive.names().find(|n| n.ends_with(".model")).map(str::to_string))
}

/// Reads a model file and those it takes objects from.
fn load(archive: &Archive, start: &str, models: &mut HashMap<String, Model>) -> Result<(), String> {
    let mut waiting = vec![start.to_string()];
    while let Some(file) = waiting.pop() {
        if models.contains_key(&file) {
            continue;
        }
        let Some(text) = archive.text(&file) else { continue };
        let doc = Document::parse(&text).map_err(|e| tf!("This 3D model can't be read: {e}"))?;
        let model = Model::of(doc.root_element(), &file);
        waiting.extend(model.objects.values().flat_map(|o| &o.parts).chain(&model.build).map(|p| p.file.clone()));
        models.insert(file, model);
    }
    Ok(())
}

impl Model {
    fn of(root: Node, file: &str) -> Model {
        let mut model = Model { millimetres: millimetres(root.attribute("unit").unwrap_or("")), ..Default::default() };
        for node in root.descendants() {
            match node.tag_name().name() {
                // What only holds the model up while it prints is no part of it.
                "object" if node.attribute("type") != Some("support") => {
                    model.objects.insert(node.attribute("id").unwrap_or("").to_string(), Object::of(node, file));
                }
                "item" => model.build.push(Part::of(node, file)),
                _ => {}
            }
        }
        model
    }
}

impl Object {
    fn of(node: Node, file: &str) -> Object {
        let named = |name: &'static str| node.descendants().filter(move |n| n.tag_name().name() == name);
        let number = |n: Node, name: &str| n.attribute(name).and_then(|v| v.parse::<f64>().ok());
        let corners: Vec<[f64; 3]> = named("vertex").map(|v| ["x", "y", "z"].map(|axis| number(v, axis).unwrap_or(f64::NAN))).collect();
        let corner = |t: Node, name: &str| corners.get(t.attribute(name)?.parse::<usize>().ok()?).copied();
        let triangles = named("triangle").filter_map(|t| Some([corner(t, "v1")?, corner(t, "v2")?, corner(t, "v3")?])).collect();
        Object { triangles, parts: named("component").map(|c| Part::of(c, file)).collect() }
    }
}

impl Part {
    fn of(node: Node, file: &str) -> Part {
        // Newer files keep each object in a file of its own, named by a `path`.
        let elsewhere = node.attributes().find(|a| a.name() == "path").map(|a| a.value().trim_start_matches('/').to_string());
        let numbers: Vec<f64> = node.attribute("transform").unwrap_or("").split_whitespace().filter_map(|v| v.parse().ok()).collect();
        Part {
            file: elsewhere.unwrap_or_else(|| file.to_string()),
            id: node.attribute("objectid").unwrap_or("").to_string(),
            place: numbers.try_into().unwrap_or(UNMOVED),
        }
    }
}

/// A part's triangles, and those of the parts it is made of, put in their place.
fn put(models: &HashMap<String, Model>, part: &Part, outer: &Place, depth: usize, out: &mut Vec<Triangle>) {
    let Some(model) = models.get(&part.file) else { return };
    let Some(object) = model.objects.get(&part.id).filter(|_| depth < DEEPEST) else { return };
    let place = then(&part.place, outer);
    for t in &object.triangles {
        if out.len() >= MOST_TRIANGLES {
            return;
        }
        out.push(t.map(|p| apply(&place, p).map(|v| (v * model.millimetres) as f32)));
    }
    for inner in &object.parts {
        put(models, inner, &place, depth + 1, out);
    }
}

fn apply(m: &Place, p: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|k| p[0] * m[k] + p[1] * m[3 + k] + p[2] * m[6 + k] + m[9 + k])
}

/// `inner` then `outer`.
fn then(inner: &Place, outer: &Place) -> Place {
    let row = |r: usize| [inner[r], inner[r + 1], inner[r + 2]];
    let moved = apply(outer, row(9));
    let nought = apply(outer, [0.0; 3]);
    let turned = |r: usize| {
        let p = apply(outer, row(r));
        [p[0] - nought[0], p[1] - nought[1], p[2] - nought[2]]
    };
    let (a, b, c) = (turned(0), turned(3), turned(6));
    [a[0], a[1], a[2], b[0], b[1], b[2], c[0], c[1], c[2], moved[0], moved[1], moved[2]]
}

/// How many millimetres the model's unit is.
fn millimetres(unit: &str) -> f64 {
    match unit {
        "micron" => 0.001,
        "centimeter" => 10.0,
        "inch" => 25.4,
        "foot" => 304.8,
        "meter" => 1000.0,
        _ => 1.0,
    }
}

#[cfg(test)]
mod tests;
