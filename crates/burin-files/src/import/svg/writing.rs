//! The texts of a drawing: their words line by line, where they start, how tall and which way
//! they are set.

use super::length::length;
use super::place::Place;
use super::style::Styles;
use super::types::Lettering;
use crate::import::ImportedText;
use burin_geometry::fonts::TextAlign;
use roxmltree::Node;

/// How tall capitals are, as a share of the size of their font.
const CAPITALS: f64 = 0.7;
/// The size of a font no style gives, in dots.
const PLAIN_SIZE: f64 = 16.0;

/// What a text says, and the size and the alignment its style gives, in dots (`per_inch` to the inch).
pub(super) fn lettering(node: Node, styles: &Styles, per_inch: f64) -> Lettering {
    let first = first_line(node);
    let size = inherited(first, styles, "font-size")
        .and_then(|v| length(&v, PLAIN_SIZE, per_inch))
        .filter(|s| *s > 0.0 && s.is_finite())
        .unwrap_or(PLAIN_SIZE);
    let align = match inherited(first, styles, "text-anchor").as_deref() {
        Some("middle") => TextAlign::Centre,
        Some("end") => TextAlign::Right,
        _ => TextAlign::Left,
    };
    Lettering { words: words_of(node), size, align }
}

/// A text where the drawing places it: its words, at the size and the alignment its style
/// gives, from the place its first line starts.
pub(super) fn written(node: Node, here: &Place, lettering: &Lettering) -> Option<ImportedText> {
    let first = first_line(node);
    let units = &here.units;
    let x = units.across(node, "x").or_else(|| units.across(first, "x")).unwrap_or(0.0);
    let y = units.up(node, "y").or_else(|| units.up(first, "y")).unwrap_or(0.0);
    let text = ImportedText::new(lettering.words.clone(), [x, y], lettering.size * CAPITALS, lettering.align).placed(&here.m.0);
    text.is_sane().then_some(text)
}

/// The part of a text that sets its first line: its first `tspan`, or the text itself.
fn first_line<'a, 'input>(node: Node<'a, 'input>) -> Node<'a, 'input> {
    node.children().find(|n| n.has_tag_name("tspan")).unwrap_or(node)
}

/// What the element or the nearest of those round it says of a property.
fn inherited(node: Node, styles: &Styles, property: &str) -> Option<String> {
    node.ancestors().filter(Node::is_element).find_map(|n| styles.of_element(n, property)).filter(|v| v != "inherit")
}

/// The words of a text, a line for each part of it set on a line of its own; spaces between
/// words kept single.
fn words_of(node: Node) -> String {
    let mut lines = vec![String::new()];
    for child in node.children() {
        let own_line =
            child.is_element() && (child.has_attribute("y") || child.attributes().any(|a| a.name() == "role" && a.value() == "line"));
        if own_line && lines.last().is_some_and(|l| !l.trim().is_empty()) {
            lines.push(String::new());
        }
        let said: String = child.descendants().filter(Node::is_text).filter_map(|n| n.text()).collect();
        if let Some(line) = lines.last_mut() {
            line.push_str(&said);
        }
    }
    let lines: Vec<String> = lines.iter().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()).collect();
    lines.join("\n")
}
