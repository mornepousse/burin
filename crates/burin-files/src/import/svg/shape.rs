//! The outlines one element of a drawing draws.

use super::length::length;
use super::matrix::Matrix;
use super::outlines::Outlines;
use super::scan::numbers;
use crate::import::Budget;
use burin_geometry::geom::Path;
use roxmltree::Node;

/// What an element's numbers are counted in: the frame it is in (for percentages), and dots.
#[derive(Clone, Copy)]
pub(super) struct Units {
    /// The frame's width and height, in its own units.
    pub(super) frame: [f64; 2],
    pub(super) per_inch: f64,
}

impl Units {
    /// A length across the frame.
    pub(super) fn across(&self, node: Node, name: &str) -> Option<f64> {
        self.length(node, name, self.frame[0])
    }

    /// A length up the frame.
    pub(super) fn up(&self, node: Node, name: &str) -> Option<f64> {
        self.length(node, name, self.frame[1])
    }

    /// A length in neither direction, a radius: by the frame's diagonal.
    fn any_way(&self, node: Node, name: &str) -> Option<f64> {
        self.length(node, name, self.frame[0].hypot(self.frame[1]) / std::f64::consts::SQRT_2)
    }

    fn length(&self, node: Node, name: &str, whole: f64) -> Option<f64> {
        let text = node.attribute(name)?;
        length(text, whole, self.per_inch).or_else(|| numbers(text).first().copied())
    }
}

/// Whether elements of this name draw outlines.
pub(super) fn is_shape(name: &str) -> bool {
    matches!(name, "path" | "rect" | "circle" | "ellipse" | "line" | "polyline" | "polygon")
}

/// The outlines one element draws: a path, a rectangle, a circle, an ellipse, a line, a polyline
/// or a polygon. None for anything else. Its points are taken from `budget`: when it runs out, what
/// is given is part of the element only, and the caller leaves it out.
pub(super) fn element_outlines(node: Node, here: Matrix, tolerance: f64, units: &Units, budget: &mut Budget) -> Vec<Path> {
    let mut shape = Outlines::new(here, tolerance, budget);
    let across = |name: &str| units.across(node, name).unwrap_or(0.0);
    let up = |name: &str| units.up(node, name).unwrap_or(0.0);
    let name = node.tag_name().name();
    match name {
        "path" => shape.path_data(node.attribute("d").unwrap_or("")),
        "rect" => {
            let (rx, ry) = (units.across(node, "rx"), units.up(node, "ry"));
            let (rx, ry) = (rx.or(ry).unwrap_or(0.0), ry.or(rx).unwrap_or(0.0));
            let (w, h) = (across("width"), up("height"));
            if w > 0.0 && h > 0.0 {
                shape.rectangle(across("x"), up("y"), w, h, rx, ry);
            }
        }
        "circle" => {
            let r = units.any_way(node, "r").unwrap_or(0.0);
            if r > 0.0 {
                shape.ellipse([across("cx"), up("cy")], r, r);
            }
        }
        "ellipse" => {
            let (rx, ry) = (across("rx"), up("ry"));
            if rx > 0.0 && ry > 0.0 {
                shape.ellipse([across("cx"), up("cy")], rx, ry);
            }
        }
        "line" => {
            shape.put_all(&[[across("x1"), up("y1")], [across("x2"), up("y2")]]);
            shape.finish(false);
        }
        "polyline" | "polygon" => {
            let v = numbers(node.attribute("points").unwrap_or(""));
            shape.put_all(v.as_chunks::<2>().0);
            shape.finish(name == "polygon");
        }
        _ => {}
    }
    shape.done
}
