//! Reading laser cutters' projects (.lbrn, .lbrn2): XML holding shapes (rectangles, ellipses, paths
//! of lines and curves, texts, groups of shapes), each placed by its own six numbers and cut with
//! one of the project's cut layers. Each cut layer the drawing uses becomes a layer, named as the
//! project names it; texts come in as text shapes; pictures and shapes of other kinds are left out
//! and counted. Lengths are in millimetres. Burin's own reader.

use super::{ImportedText, Layered};
use burin_geometry::geom::Path;
use shape_walk::ShapeWalk;
use std::collections::{BTreeSet, HashMap};

mod lists;
mod outlines;
mod shape_walk;
mod types;

/// How closely curves are followed, in inches.
const TOLERANCE_INCHES: f64 = 0.002;

/// Reads a laser project's drawing. `per_inch` is the job's units in an inch (25.4 for
/// millimetres).
pub fn read(bytes: &[u8], per_inch: f64) -> Result<Layered, String> {
    let text = super::text::decoded(bytes);
    let doc = roxmltree::Document::parse(&text).map_err(|e| tf!("This laser project can't be read: {e}"))?;
    let root = doc.root_element();
    if !root.descendants().any(|n| n.has_tag_name("Shape") || n.has_tag_name("CutSetting")) {
        return Err(burin_base::i18n::tr("This file is not a laser project Burin can read.").into());
    }
    let k = per_inch / 25.4;
    let mut walk = ShapeWalk::new(TOLERANCE_INCHES * per_inch);
    walk.shapes_in(root, &[k, 0.0, 0.0, k, 0.0, 0.0], 0);
    let names = cut_layer_names(root);
    let name = |n: i64| names.get(&n).cloned().unwrap_or_else(|| tf!("Layer {n}"));
    let used: BTreeSet<i64> = walk.lines.iter().map(|l| l.0).chain(walk.texts.iter().map(|t| t.0)).collect();
    let several = used.len() > 1;
    let layers = if several { walk.lines.iter().map(|l| name(l.0)).collect() } else { Vec::new() };
    let paths: Vec<Path> = walk.lines.into_iter().map(|l| l.1).collect();
    let texts: Vec<ImportedText> = walk
        .texts
        .into_iter()
        .map(|(index, text)| ImportedText { layer: if several { name(index) } else { String::new() }, ..text })
        .collect();
    Ok(Layered { paths, layers, texts, left_out: walk.left_out, said: Vec::new() })
}

/// The names of the project's cut layers, by their numbers. A layer with no name has none here.
fn cut_layer_names(root: roxmltree::Node) -> HashMap<i64, String> {
    let value = |setting: roxmltree::Node, name: &str| {
        setting.children().find(|n| n.has_tag_name(name)).and_then(|n| n.attribute("Value")).map(|v| v.trim().to_string())
    };
    root.children()
        .filter(|n| n.tag_name().name().starts_with("CutSetting"))
        .filter_map(|setting| {
            let index = value(setting, "index")?.parse().ok()?;
            Some((index, value(setting, "name").filter(|n| !n.is_empty())?))
        })
        .collect()
}

#[cfg(test)]
mod tests;
