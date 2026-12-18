//! The pictures of a drawing, and where they are.

use super::shape::Units;
use super::types::{Source, SvgPicture};
use super::visit::Place;
use burin_geometry::geom::P;
use roxmltree::Node;

/// An `x` or a `y` (nought when it isn't given).
pub(super) fn size_at(units: &Units, node: Node, name: &str) -> f64 {
    if name == "x" { units.across(node, name) } else { units.up(node, name) }.unwrap_or(0.0)
}

/// A picture: what's inside the file, or the name of the file it's in.
pub(super) fn picture(node: Node, here: &Place) -> Option<SvgPicture> {
    let link = node.attributes().find(|a| a.name() == "href")?.value().trim();
    let source = match link.strip_prefix("data:") {
        Some(data) => {
            let (kind, text) = data.split_once(',')?;
            Source::Inside(crate::import::base64::decode(text).filter(|_| kind.ends_with("base64"))?)
        }
        // Nothing is fetched from the web.
        None if link.contains("://") => return None,
        None => Source::File(link.to_string()),
    };
    let units = &here.units;
    let (x, y) = (size_at(units, node, "x"), size_at(units, node, "y"));
    let (w, h) = (units.across(node, "width")?, units.up(node, "height")?);
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let (o, right, down) = (here.m.apply([x, y]), here.m.apply([x + w, y]), here.m.apply([x, y + h]));
    let way = |p: P| [p[0] - o[0], p[1] - o[1]];
    let (right, down) = (way(right), way(down));
    let size = [right[0].hypot(right[1]), down[0].hypot(down[1])];
    Some(SvgPicture { source, middle: here.m.apply([x + w / 2.0, y + h / 2.0]), size, angle: right[1].atan2(right[0]).to_degrees() })
}
