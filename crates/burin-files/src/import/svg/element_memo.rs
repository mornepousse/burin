//! What the walk works out once for an element of the drawing and keeps, so that each copy of it
//! (`use`) only looks it up: its transform, its text, the version of a `switch` that is drawn,
//! how many shapes a hidden one holds.

use super::groups::{drawn_inside, version_drawn};
use super::matrix::{transform_of, Matrix};
use super::style::Styles;
use super::types::Lettering;
use super::writing::lettering;
use roxmltree::{Node, NodeId};
use std::collections::HashMap;

/// What has been worked out for elements already gone through, by element.
#[derive(Default)]
pub(super) struct ElementMemo<'a, 'input> {
    transforms: HashMap<NodeId, Matrix>,
    letterings: HashMap<NodeId, Lettering>,
    versions: HashMap<NodeId, Option<Node<'a, 'input>>>,
    hidden: HashMap<NodeId, usize>,
}

impl<'a, 'input> ElementMemo<'a, 'input> {
    /// How much going through the element once costs, in bytes of the file: its attributes, and
    /// the versions a `switch` chooses among. Not kept: working it out costs no more.
    pub(super) fn weight(node: Node) -> usize {
        let attributes: usize = node.attributes().map(|a| a.value().len() + 1).sum();
        let versions = if node.tag_name().name() == "switch" { node.children().count() } else { 0 };
        1 + attributes + versions
    }

    /// The element's own transform, if it has one.
    pub(super) fn transform(&mut self, node: Node) -> Option<Matrix> {
        let text = node.attribute("transform")?;
        Some(*self.transforms.entry(node.id()).or_insert_with(|| transform_of(text)))
    }

    /// What a text says and how it is set.
    pub(super) fn lettering(&mut self, node: Node, styles: &Styles, per_inch: f64) -> &Lettering {
        self.letterings.entry(node.id()).or_insert_with(|| lettering(node, styles, per_inch))
    }

    /// The version of a `switch` that is drawn.
    pub(super) fn version(&mut self, switch: Node<'a, 'input>) -> Option<Node<'a, 'input>> {
        *self.versions.entry(switch.id()).or_insert_with(|| version_drawn(switch))
    }

    /// How many shapes a hidden element holds.
    pub(super) fn hidden(&mut self, node: Node) -> usize {
        *self.hidden.entry(node.id()).or_insert_with(|| drawn_inside(node))
    }
}
