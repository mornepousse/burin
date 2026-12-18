//! What the groups of a drawing are: layers, versions of a `switch`, what a hidden one holds.

use super::length::INKSCAPE;
use super::shape::is_shape;
use roxmltree::Node;

/// The name of a group of the drawing's top that its program marks as a layer
/// (`inkscape:groupmode="layer"`, named by `inkscape:label`, else by its id).
pub(super) fn layer_name(group: Node) -> Option<String> {
    let at_top = group.parent_element().is_some_and(|p| p.parent_element().is_none());
    if !at_top || group.attribute((INKSCAPE, "groupmode")) != Some("layer") {
        return None;
    }
    Some(group.attribute((INKSCAPE, "label")).or_else(|| group.attribute("id")).unwrap_or("").trim().to_string())
}

/// The version of a `switch` that is drawn: the first that asks for nothing special.
pub(super) fn version_drawn<'a, 'input>(switch: Node<'a, 'input>) -> Option<Node<'a, 'input>> {
    let mut versions = switch.children().filter(|n| n.is_element() && n.tag_name().name() != "foreignObject");
    let first = versions.clone().next();
    versions.find(|n| !n.has_attribute("requiredExtensions") && !n.has_attribute("systemLanguage")).or(first)
}

/// How many shapes a hidden element holds.
pub(super) fn drawn_inside(node: Node) -> usize {
    node.descendants().filter(|n| matches!(n.tag_name().name(), "use" | "image" | "text") || is_shape(n.tag_name().name())).count()
}
