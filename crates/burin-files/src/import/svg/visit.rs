//! The walk through a drawing's elements: what each draws, where, and what is left out.

use super::element_memo::ElementMemo;
use super::groups::layer_name;
use super::matrix::Matrix;
use super::picture::{picture, size_at};
use super::place::Place;
use super::shape::{element_outlines, is_shape, Units};
use super::style::Styles;
use super::types::SvgDrawing;
use super::viewport::{fitted, view_box};
use super::writing::written;
use crate::import::{Budget, ImportedText, LeftOut};
use roxmltree::Node;
use std::collections::HashMap;

/// How deep groups within groups are followed.
const DEEPEST: usize = 100;
/// How deep copies of copies are followed.
const DEEPEST_COPY: usize = 12;
/// The most elements drawn, copies counted: past it a file is damaged or made to hang programs.
const MOST_DRAWN: usize = 300_000;
/// How many elements may be gone through, copies counted, whatever they draw: ten times as many
/// as are drawn. Copies of a group of many empty elements would hang the reading otherwise.
const VISIT_ALLOWANCE: usize = 3_000_000;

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
    /// What is worked out once for an element, not again for each copy.
    memo: ElementMemo<'a, 'input>,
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
            memo: ElementMemo::default(),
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
            if self.visited >= VISIT_ALLOWANCE {
                self.out.left_out.add(LeftOut::TooMany);
                return;
            }
            self.visited += 1;
            self.element(child, Place { depth: place.depth + 1, ..place });
        }
    }

    fn element(&mut self, node: Node<'a, 'input>, place: Place) {
        if !self.budget.take_work(ElementMemo::weight(node)) {
            self.out.left_out.add(LeftOut::TooBig);
            return;
        }
        let Some(here) = self.place_of(node, place) else {
            let count = self.memo.hidden(node);
            self.out.left_out.add_some(LeftOut::Hidden, count);
            return;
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
                if let Some(chosen) = self.memo.version(node) {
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

    /// Where an element is drawn, as its style and its transform say; none when it isn't
    /// (`display: none`). Style sheets too long to try use the allowance up.
    fn place_of(&mut self, node: Node, place: Place) -> Option<Place> {
        let says = |property: &str| self.styles.of_element(node, property);
        let shown = says("display").as_deref() != Some("none");
        let masks = |property: &str| says(property).is_some_and(|v| v != "none");
        let here = shown.then(|| Place {
            masked: place.masked || masks("clip-path") || masks("mask"),
            visible: says("visibility").map_or(place.visible, |v| v == "visible" || v == "inherit" && place.visible),
            ..place
        });
        if self.styles.is_worn_out() {
            self.budget.use_up();
        }
        let here = here?;
        let m = self.memo.transform(node).map_or(place.m, |t| place.m.then_inner(t));
        Some(Place { m, ..here })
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
        let lettering = self.memo.lettering(node, &self.styles, here.units.per_inch);
        let words = lettering.words.len();
        // Its words are gone through again for each copy, blank or not.
        if !self.budget.take_work(words) {
            self.out.left_out.add(LeftOut::TooBig);
            return;
        }
        if words == 0 {
            return;
        }
        if !here.visible {
            self.out.left_out.add(LeftOut::Hidden);
            return;
        }
        if !self.budget.take_bytes(words + self.layer.len()) {
            self.out.left_out.add(LeftOut::TooBig);
            return;
        }
        let lettering = self.memo.lettering(node, &self.styles, here.units.per_inch);
        match written(node, here, lettering) {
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
