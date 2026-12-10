//! Reading a DXF drawing: lines, arcs, circles, ellipses, polylines (with their bulges) and splines,
//! each with the layer it is on, and blocks placed by INSERT (moved, scaled, mirrored, turned, in
//! rows and columns, blocks within blocks). Text and hatching are left out. Burin's own reader.

use crate::geom::Path;
use entity::{entity_at, Block, Entity};
use placing::{place, IDENTITY};
use std::collections::HashMap;

mod entity;
mod placing;

/// A line of the drawing and the DXF layer it is on.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub layer: String,
    pub path: Path,
}

/// Every line of a DXF drawing, with its layer, blocks placed where they are inserted. Bowed
/// sides and ellipses are drawn in steps within `sag` of them: `geom::arc_sag` of the job's unit,
/// as the drawing's numbers are taken in that unit.
pub fn read(text: &str, sag: f64) -> Vec<Shape> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let pairs: Vec<(i32, &str)> =
        lines.as_chunks::<2>().0.iter().filter_map(|c| c[0].parse::<i32>().ok().map(|code| (code, c[1]))).collect();
    let mut blocks: HashMap<String, Block> = HashMap::new();
    let mut top: Vec<Entity> = Vec::new();
    let mut section = "";
    let mut i = 0;
    while i < pairs.len() {
        let (code, value) = pairs[i];
        if code == 0 && value == "SECTION" {
            section = pairs.get(i + 1).filter(|p| p.0 == 2).map_or("", |p| p.1);
            i += 2;
            continue;
        }
        if code == 0 && value == "ENDSEC" {
            section = "";
            i += 1;
            continue;
        }
        match section {
            "BLOCKS" if code == 0 && value == "BLOCK" => {
                let (header, next) = entity_at(&pairs, i);
                let name = header.text(2).unwrap_or("").to_string();
                let base = [header.num(10, 0.0), header.num(20, 0.0)];
                let mut entities = Vec::new();
                i = next;
                while i < pairs.len() && !(pairs[i].0 == 0 && (pairs[i].1 == "ENDBLK" || pairs[i].1 == "ENDSEC")) {
                    let (e, next) = entity_at(&pairs, i);
                    entities.push(e);
                    i = next.max(i + 1);
                }
                blocks.insert(name, Block { base, entities });
            }
            "ENTITIES" if code == 0 => {
                let (e, next) = entity_at(&pairs, i);
                top.push(e);
                i = next.max(i + 1);
            }
            _ => i += 1,
        }
    }
    let mut out = Vec::new();
    for e in &top {
        place(e, &blocks, &IDENTITY, "0", 0, sag, &mut out);
    }
    out
}

#[cfg(test)]
mod arcs_in_inches;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod try_files;
