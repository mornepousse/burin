//! The walk through a laser project's shapes: what each draws, where, on which cut layer.

use super::lists::{pieces_of_elements, pieces_of_text, vertices_of_elements, vertices_of_text};
use super::outlines::outlines;
use super::types::{Piece, Vertex};
use crate::import::affine::{apply, then, Affine};
use crate::import::{ImportedText, LeftOut, LeftOuts};
use burin_geometry::fonts::TextAlign;
use burin_geometry::geom::{self, Path};
use roxmltree::Node;
use std::collections::HashMap;

/// How deep groups within groups are followed.
const DEEPEST: usize = 64;
/// The most shapes drawn: past it a file is damaged or made to hang programs.
const MOST_DRAWN: usize = 300_000;

/// Draws a project's shapes, each with the number of its cut layer.
pub(super) struct ShapeWalk {
    /// How closely curves are followed, in the job's units.
    tolerance: f64,
    /// The lists of points and pieces of paths, by the number other paths copy them by.
    vertices: HashMap<String, Vec<Vertex>>,
    pieces: HashMap<String, Vec<Piece>>,
    pub(super) lines: Vec<(i64, Path)>,
    pub(super) texts: Vec<(i64, ImportedText)>,
    pub(super) left_out: LeftOuts,
    drawn: usize,
}

impl ShapeWalk {
    pub(super) fn new(tolerance: f64) -> ShapeWalk {
        ShapeWalk {
            tolerance,
            vertices: HashMap::new(),
            pieces: HashMap::new(),
            lines: Vec::new(),
            texts: Vec::new(),
            left_out: LeftOuts::default(),
            drawn: 0,
        }
    }

    /// Every shape among the children of `node`, placed by `outer`.
    pub(super) fn shapes_in(&mut self, node: Node, outer: &Affine, depth: usize) {
        for shape in node.children().filter(|n| n.has_tag_name("Shape")) {
            self.shape(shape, outer, depth);
        }
    }

    fn shape(&mut self, node: Node, outer: &Affine, depth: usize) {
        if depth >= DEEPEST || self.drawn >= MOST_DRAWN {
            self.left_out.add(LeftOut::TooMany);
            return;
        }
        self.drawn += 1;
        let m = then(&placing(node), outer);
        let layer = node.attribute("CutIndex").and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(0);
        let number = |name: &str| node.attribute(name).and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite());
        let outline = match node.attribute("Type").unwrap_or("") {
            "Rect" => {
                let (w, h) = (number("W").unwrap_or(0.0), number("H").unwrap_or(0.0));
                (w > 0.0 && h > 0.0).then(|| vec![Path::closed(geom::rect([0.0, 0.0], w, h, number("Cr").unwrap_or(0.0)))])
            }
            "Ellipse" => {
                let (rx, ry) = (number("Rx").unwrap_or(0.0), number("Ry").unwrap_or(0.0));
                (rx > 0.0 && ry > 0.0).then(|| vec![Path::closed(geom::ellipse([0.0, 0.0], rx, ry))])
            }
            "Path" => return self.path(node, &m, layer),
            "Text" => return self.text(node, &m, layer),
            "Group" => {
                self.shapes_in(node, &m, depth + 1);
                for children in node.children().filter(|n| n.has_tag_name("Children")) {
                    self.shapes_in(children, &m, depth + 1);
                }
                return;
            }
            "Bitmap" => return self.left_out.add(LeftOut::Picture),
            _ => None,
        };
        match outline {
            Some(paths) => self.add(layer, paths, &m),
            None => self.left_out.add(LeftOut::Other),
        }
    }

    /// The shape's lines placed by `m`, on its layer.
    fn add(&mut self, layer: i64, paths: Vec<Path>, m: &Affine) {
        for path in paths {
            let pts = path.pts.iter().map(|p| apply(m, *p)).collect();
            self.lines.push((layer, Path { pts, closed: path.closed }));
        }
    }

    /// A path of lines and curves: its lists its own, or those of the path it copies.
    fn path(&mut self, node: Node, m: &Affine, layer: i64) {
        let vertices = self.vertices_of(node);
        let pieces = self.pieces_of(node, vertices.len());
        let placed: Vec<Vertex> = vertices
            .iter()
            .map(|v| Vertex { at: apply(m, v.at), out: v.out.map(|p| apply(m, p)), back: v.back.map(|p| apply(m, p)) })
            .collect();
        let found = outlines(&placed, &pieces, self.tolerance);
        if found.is_empty() {
            self.left_out.add(LeftOut::Other);
        }
        self.lines.extend(found.into_iter().map(|p| (layer, p)));
    }

    fn vertices_of(&mut self, node: Node) -> Vec<Vertex> {
        let id = node.attribute("VertID").unwrap_or("").to_string();
        let own = match node.children().find(|n| n.has_tag_name("VertList")) {
            Some(list) => vertices_of_text(list.text().unwrap_or("")),
            None => vertices_of_elements(node),
        };
        if own.is_empty() {
            return self.vertices.get(&id).cloned().unwrap_or_default();
        }
        if !id.is_empty() {
            self.vertices.insert(id, own.clone());
        }
        own
    }

    fn pieces_of(&mut self, node: Node, count: usize) -> Vec<Piece> {
        let id = node.attribute("PrimID").unwrap_or("").to_string();
        let own = match node.children().find(|n| n.has_tag_name("PrimList")) {
            Some(list) => pieces_of_text(list.text().unwrap_or(""), count),
            None => pieces_of_elements(node),
        };
        if own.is_empty() {
            return self.pieces.get(&id).cloned().unwrap_or_default();
        }
        if !id.is_empty() {
            self.pieces.insert(id, own.clone());
        }
        own
    }

    /// A text: its words, as tall as it says, its line starting where it is placed.
    fn text(&mut self, node: Node, m: &Affine, layer: i64) {
        let words = node.attribute("Str").unwrap_or("").replace("\r\n", "\n");
        let height = node.attribute("H").and_then(|v| v.trim().parse::<f64>().ok()).unwrap_or(0.0);
        let align = match node.attribute("Ah").map(str::trim) {
            Some("1") => TextAlign::Centre,
            Some("2") => TextAlign::Right,
            _ => TextAlign::Left,
        };
        let text = ImportedText::new(words, [0.0, 0.0], height, align).placed(m);
        if text.is_sane() {
            self.texts.push((layer, text));
        } else {
            self.left_out.add(LeftOut::Text);
        }
    }
}

/// A shape's own six numbers, in its `XForm`; none move it when it has none.
fn placing(node: Node) -> Affine {
    let text = node.children().find(|n| n.has_tag_name("XForm")).and_then(|n| n.text()).unwrap_or("");
    let numbers: Vec<f64> = text.split_whitespace().filter_map(|n| n.parse().ok()).collect();
    match numbers[..] {
        [a, b, c, d, e, f] if numbers.iter().all(|v| v.is_finite()) => [a, b, c, d, e, f],
        _ => [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
    }
}
