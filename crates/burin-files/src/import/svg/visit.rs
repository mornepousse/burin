//! The walk through a drawing's elements: what each draws, where, and what is left out.

use super::groups::{drawn_inside, layer_name, version_drawn};
use super::matrix::{transform_of, Matrix};
use super::picture::{picture, size_at};
use super::shape::{element_outlines, is_shape, Units};
use super::style::Styles;
use super::types::SvgDrawing;
use super::viewport::{fitted, view_box};
use super::writing::{is_blank, written};
use crate::import::{Budget, ImportedText, LeftOut};
use roxmltree::{Node, NodeId};
use std::collections::HashMap;

/// How deep groups within groups are followed.
const DEEPEST: usize = 100;
/// How deep copies of copies are followed.
const DEEPEST_COPY: usize = 12;
/// The most elements drawn, copies counted: past it a file is damaged or made to hang programs.
const MOST_DRAWN: usize = 300_000;
/// The most elements gone through, copies counted, whatever they draw: ten times as many as are
/// drawn. Copies of a group of many empty elements would hang the reading otherwise.
const MOST_VISITED: usize = 3_000_000;

/// Where an element is drawn.
#[derive(Clone, Copy)]
pub(super) struct Place {
    pub(super) m: Matrix,
    /// The frame it is in: its size, for percentages.
    pub(super) units: Units,
    masked: bool,
    visible: bool,
    depth: usize,
    copies: usize,
}

impl Place {
    pub(super) fn new(m: Matrix, units: Units) -> Place {
        Place { m, units, masked: false, visible: true, depth: 0, copies: 0 }
    }
}

/// Draws a document's elements.
pub(super) struct Walk<'a, 'input> {
    ids: HashMap<&'a str, Node<'a, 'input>>,
    styles: Styles,
    /// How closely curves are followed, in job units.
    tolerance: f64,
    drawn: usize,
    visited: usize,
    /// What may still be made: points, words, pictures and layer names, all copies counted.
    budget: Budget,
    /// How many shapes each hidden element holds, counted once, not again for each copy.
    hidden_inside: HashMap<NodeId, usize>,
    /// The layer being drawn, by name; empty outside layers.
    layer: String,
    pub(super) out: SvgDrawing,
}

impl<'a, 'input> Walk<'a, 'input> {
    pub(super) fn new(root: Node<'a, 'input>, tolerance: f64, budget: Budget) -> Walk<'a, 'input> {
        let mut ids = HashMap::new();
        for node in root.descendants() {
            if let Some(id) = node.attribute("id") {
                ids.entry(id).or_insert(node);
            }
        }
        Walk {
            ids,
            styles: Styles::of(root),
            tolerance,
            drawn: 0,
            visited: 0,
            budget,
            hidden_inside: HashMap::new(),
            layer: String::new(),
            out: SvgDrawing::default(),
        }
    }

    /// Everything inside `node`.
    pub(super) fn inside(&mut self, node: Node<'a, 'input>, place: Place) {
        if place.depth >= DEEPEST {
            self.out.left_out.add(LeftOut::TooMany);
            return;
        }
        for child in node.children().filter(Node::is_element) {
            if self.visited >= MOST_VISITED {
                self.out.left_out.add(LeftOut::TooMany);
                return;
            }
            self.visited += 1;
            self.element(child, Place { depth: place.depth + 1, ..place });
        }
    }

    fn element(&mut self, node: Node<'a, 'input>, place: Place) {
        let says = |property: &str| self.styles.of_element(node, property);
        if says("display").as_deref() == Some("none") {
            let count = *self.hidden_inside.entry(node.id()).or_insert_with(|| drawn_inside(node));
            self.out.left_out.add_some(LeftOut::Hidden, count);
            return;
        }
        let masks = |property: &str| says(property).is_some_and(|v| v != "none");
        let here = Place {
            m: node.attribute("transform").map_or(place.m, |t| place.m.then_inner(transform_of(t))),
            masked: place.masked || masks("clip-path") || masks("mask"),
            visible: says("visibility").map_or(place.visible, |v| v == "visible" || v == "inherit" && place.visible),
            ..place
        };
        match node.tag_name().name() {
            "g" => match layer_name(node) {
                Some(name) => {
                    let outside = std::mem::replace(&mut self.layer, name);
                    self.inside(node, here);
                    self.layer = outside;
                }
                None => self.inside(node, here),
            },
            "a" => self.inside(node, here),
            "svg" => self.frame(node, node, here),
            "switch" => {
                if let Some(chosen) = version_drawn(node) {
                    self.element(chosen, Place { depth: here.depth + 1, ..here });
                }
            }
            "use" => self.copy(node, here),
            "image" => self.image(node, &here),
            "text" => self.text(node, &here),
            "flowRoot" | "foreignObject" => self.out.left_out.add(LeftOut::Text),
            name if is_shape(name) => self.shape(node, here),
            _ => {}
        }
    }

    fn shape(&mut self, node: Node, here: Place) {
        if !here.visible {
            self.out.left_out.add(LeftOut::Hidden);
            return;
        }
        if self.drawn >= MOST_DRAWN {
            self.out.left_out.add(LeftOut::TooMany);
            return;
        }
        self.drawn += 1;
        if self.budget.is_used_up() {
            self.out.left_out.add(LeftOut::TooBig);
            return;
        }
        let done = element_outlines(node, here.m, self.tolerance, &here.units, &mut self.budget);
        if self.budget.is_used_up() || !self.budget.take_bytes(self.layer.len()) {
            self.out.left_out.add(LeftOut::TooBig);
            return;
        }
        if !done.is_empty() {
            self.out.masked += usize::from(here.masked);
            self.out.objects.push(done);
            self.out.layers.push(self.layer.clone());
        }
    }

    /// A picture, its bytes taken from the allowance before they are read.
    fn image(&mut self, node: Node, here: &Place) {
        if !here.visible {
            self.out.left_out.add(LeftOut::Hidden);
            return;
        }
        let link = node.attributes().find(|a| a.name() == "href").map_or(0, |a| a.value().len());
        if !self.budget.take_bytes(link) {
            self.out.left_out.add(LeftOut::TooBig);
            return;
        }
        match picture(node, here) {
            Some(p) => self.out.pictures.push(p),
            None => self.out.left_out.add(LeftOut::Picture),
        }
    }

    /// A text, written as a text of the job; one with no words is passed over.
    fn text(&mut self, node: Node, here: &Place) {
        if self.budget.is_used_up() {
            self.out.left_out.add(LeftOut::TooBig);
            return;
        }
        if is_blank(node) {
            return;
        }
        if !here.visible {
            self.out.left_out.add(LeftOut::Hidden);
            return;
        }
        let words: usize = node.descendants().filter(Node::is_text).filter_map(|n| n.text()).map(str::len).sum();
        if !self.budget.take_bytes(words + self.layer.len()) {
            self.out.left_out.add(LeftOut::TooBig);
            return;
        }
        match written(node, here, &self.styles) {
            Some(text) => self.out.texts.push(ImportedText { layer: self.layer.clone(), ..text }),
            None => self.out.left_out.add(LeftOut::Text),
        }
    }

    /// A drawing within the drawing, in a frame of its own placed by the attributes of `by`.
    fn frame(&mut self, node: Node<'a, 'input>, by: Node, here: Place) {
        let units = here.units;
        // Copied by a `use`, its size is what the `use` says first; its place was then made already.
        let copied = by != node;
        let size = |of: Node, name: &str| if name == "width" { units.across(of, name) } else { units.up(of, name) };
        let of_either = |name: &str, whole: f64| size(by, name).or_else(|| size(node, name)).unwrap_or(whole);
        let (w, h) = (of_either("width", units.frame[0]), of_either("height", units.frame[1]));
        let is_symbol = node.tag_name().name() == "symbol";
        let at = |name: &str| if copied && is_symbol { 0.0 } else { size_at(&units, node, name) };
        let moved = here.m.then_inner(Matrix([1.0, 0.0, 0.0, 1.0, at("x"), at("y")]));
        let mut inner = Place { m: moved, units: Units { frame: [w, h], ..units }, ..here };
        if let Some(view) = view_box(node).filter(|_| w > 0.0 && h > 0.0) {
            inner.m = moved.then_inner(fitted(node, view, [w, h]));
            inner.units.frame = [view[2], view[3]];
        }
        self.inside(node, inner);
    }

    /// A shape of the file drawn again (`use`).
    fn copy(&mut self, node: Node<'a, 'input>, here: Place) {
        let link = node.attributes().find(|a| a.name() == "href").map_or("", |a| a.value().trim());
        let Some(&original) = link.strip_prefix('#').and_then(|id| self.ids.get(id)) else {
            self.out.left_out.add(LeftOut::Missing);
            return;
        };
        self.drawn += 1;
        if here.copies >= DEEPEST_COPY || here.depth >= DEEPEST || self.drawn >= MOST_DRAWN {
            self.out.left_out.add(LeftOut::TooMany);
            return;
        }
        let (x, y) = (size_at(&here.units, node, "x"), size_at(&here.units, node, "y"));
        let placed =
            Place { m: here.m.then_inner(Matrix([1.0, 0.0, 0.0, 1.0, x, y])), copies: here.copies + 1, depth: here.depth + 1, ..here };
        match original.tag_name().name() {
            "symbol" | "svg" => self.frame(original, node, placed),
            _ => self.element(original, placed),
        }
    }
}
