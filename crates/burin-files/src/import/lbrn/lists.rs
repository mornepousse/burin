//! A path's lists of points and of pieces, as a laser project writes them: in a line of text
//! (`V12 5c0x14c0y5V20 5` and `L0 1B1 2`), or in an element each (`<V vx= vy=/>`, `<P T= p0= p1=/>`).

use super::types::{Piece, Vertex};
use roxmltree::Node;

/// The most points or pieces one path may hold: past it the file is damaged.
const MOST_IN_LIST: usize = 1_000_000;

/// The points of a list written as text: each `V` and its two numbers, then perhaps its handles,
/// `c0x`, `c0y` (the curve leaving it) and `c1x`, `c1y` (the curve coming to it). A handle with only
/// one of its numbers is no handle.
pub(super) fn vertices_of_text(text: &str) -> Vec<Vertex> {
    let mut out = Vec::new();
    for part in text.split('V').skip(1).take(MOST_IN_LIST) {
        let (place, handles) = part.split_once('c').unwrap_or((part, ""));
        let mut numbers = place.split_whitespace().filter_map(|n| n.parse::<f64>().ok());
        let (Some(x), Some(y)) = (numbers.next(), numbers.next()) else { continue };
        let mut handle = [[None, None], [None, None]];
        for one in handles.split('c') {
            let mut letters = one.chars();
            let (Some(which), Some(axis)) = (letters.next(), letters.next()) else { continue };
            let value = letters.as_str().trim().parse::<f64>().ok();
            let which = match which {
                '0' => 0,
                '1' => 1,
                _ => continue,
            };
            match axis {
                'x' => handle[which][0] = value,
                'y' => handle[which][1] = value,
                _ => {}
            }
        }
        let point = |h: [Option<f64>; 2]| Some([h[0]?, h[1]?]);
        out.push(Vertex { at: [x, y], out: point(handle[0]), back: point(handle[1]) });
    }
    out
}

/// The pieces of a list written as text: `L` for a line and `B` for a curve, each with the
/// numbers of its two points. `LineClosed` joins all `count` points in turn, back to the first.
pub(super) fn pieces_of_text(text: &str, count: usize) -> Vec<Piece> {
    let text = text.trim();
    if text.starts_with("LineClosed") || text.starts_with("LineOpen") {
        let closed = text.starts_with("LineClosed");
        let mut out: Vec<Piece> = (1..count.min(MOST_IN_LIST)).map(|k| Piece::Line(k - 1, k)).collect();
        if closed && count > 2 {
            out.push(Piece::Line(count - 1, 0));
        }
        return out;
    }
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find(['L', 'B']) {
        let kind = &rest[start..=start];
        rest = &rest[start + 1..];
        let end = rest.find(['L', 'B']).unwrap_or(rest.len());
        let mut numbers = rest[..end].split_whitespace().filter_map(|n| n.parse::<usize>().ok());
        if let (Some(a), Some(b)) = (numbers.next(), numbers.next()) {
            out.push(if kind == "L" { Piece::Line(a, b) } else { Piece::Curve(a, b) });
        }
        if out.len() >= MOST_IN_LIST {
            break;
        }
        rest = &rest[end..];
    }
    out
}

/// The points of a path written an element each.
pub(super) fn vertices_of_elements(shape: Node) -> Vec<Vertex> {
    let number = |n: Node, name: &str| n.attribute(name).and_then(|v| v.trim().parse::<f64>().ok());
    let handle = |n: Node, x: &str, y: &str| Some([number(n, x)?, number(n, y)?]);
    shape
        .children()
        .filter(|n| n.has_tag_name("V"))
        .filter_map(|n| {
            Some(Vertex { at: [number(n, "vx")?, number(n, "vy")?], out: handle(n, "c0x", "c0y"), back: handle(n, "c1x", "c1y") })
        })
        .take(MOST_IN_LIST)
        .collect()
}

/// The pieces of a path written an element each.
pub(super) fn pieces_of_elements(shape: Node) -> Vec<Piece> {
    let index = |n: Node, name: &str| n.attribute(name).and_then(|v| v.trim().parse::<usize>().ok());
    shape
        .children()
        .filter(|n| n.has_tag_name("P"))
        .filter_map(|n| {
            let (a, b) = (index(n, "p0")?, index(n, "p1")?);
            Some(if n.attribute("T") == Some("B") { Piece::Curve(a, b) } else { Piece::Line(a, b) })
        })
        .take(MOST_IN_LIST)
        .collect()
}
