//! Reading drawings from SVG files.

use crate::geom::{Path, P};
use matrix::{transform_of, Matrix};
use outlines::Outlines;
use scan::numbers;
pub use types::{Source, SvgDrawing, SvgPicture};

mod matrix;
mod outlines;
mod scan;
mod types;

/// Reads a drawing, at its real size in job units (`per_inch` is 1 for inches, 25.4 for mm).
/// The bottom of the drawing's page lands on Y = 0, as SVG counts downward from the top.
pub fn read(text: &str, per_inch: f64) -> Result<SvgDrawing, String> {
    let options = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    let doc = roxmltree::Document::parse_with_options(text, options).map_err(|e| tf!("This SVG file can't be read: {e}"))?;
    let root = doc.root_element();
    if root.tag_name().name() != "svg" {
        return Err(crate::i18n::tr("This file is not an SVG drawing.").into());
    }
    let view = root.attribute("viewBox").map(numbers).filter(|v| v.len() == 4 && v[2] > 0.0 && v[3] > 0.0);
    let (width, height) = (root.attribute("width").and_then(inches), root.attribute("height").and_then(inches));
    let inch_per_unit = match (&view, width) {
        (Some(v), Some(w)) if w > 0.0 => w / v[2],
        _ => 1.0 / 96.0,
    };
    let k = inch_per_unit * per_inch;
    let (x0, y0, page) = match &view {
        Some(v) => (v[0], v[1], Some(v[3])),
        None => (0.0, 0.0, height.map(|h| h * 96.0)),
    };
    // Page coordinates to job coordinates: same scale, Y turned over.
    let flip = Matrix([k, 0.0, 0.0, -k, -x0 * k, (page.unwrap_or(0.0) + y0) * k]);
    let top = root.attribute("transform").map_or(flip, |t| flip.then_inner(transform_of(t)));
    let mut out = SvgDrawing { objects: Vec::new(), pictures: Vec::new(), skipped: 0, masked: 0 };
    visit(root, top, 0.002 * per_inch, false, &mut out);
    // With no page height to go by, the drawing itself sits on Y = 0.
    if page.is_none() {
        let low = out.objects.iter().flatten().flat_map(|p| p.pts.iter()).map(|p| p[1]).fold(f64::MAX, f64::min);
        for p in out.objects.iter_mut().flatten().flat_map(|p| p.pts.iter_mut()) {
            p[1] -= low;
        }
        if low < f64::MAX {
            for p in &mut out.pictures {
                p.middle[1] -= low;
            }
        }
    }
    Ok(out)
}

/// A length with its unit, in inches. Percentages have no size of their own.
fn inches(text: &str) -> Option<f64> {
    let text = text.trim();
    let split = text.find(|c: char| c.is_ascii_alphabetic() || c == '%').unwrap_or(text.len());
    let value: f64 = text[..split].trim().parse().ok()?;
    let per_inch = match text[split..].trim() {
        "mm" => 25.4,
        "cm" => 2.54,
        "in" => 1.0,
        "pt" => 72.0,
        "pc" => 6.0,
        "" | "px" => 96.0,
        _ => return None,
    };
    Some(value / per_inch)
}

fn visit(node: roxmltree::Node, m: Matrix, tolerance: f64, inside_mask: bool, out: &mut SvgDrawing) {
    for child in node.children().filter(|c| c.is_element()) {
        if hidden(child) {
            continue;
        }
        let masked = inside_mask || has_mask(child);
        let here = child.attribute("transform").map_or(m, |t| m.then_inner(transform_of(t)));
        match child.tag_name().name() {
            "g" | "a" | "svg" | "switch" => visit(child, here, tolerance, masked, out),
            "image" => match picture(child, &here) {
                Some(p) => out.pictures.push(p),
                None => out.skipped += 1,
            },
            "text" | "use" | "flowRoot" => out.skipped += 1,
            name => {
                let done = element_outlines(name, child, here, tolerance);
                if !done.is_empty() {
                    out.masked += usize::from(masked);
                    out.objects.push(done);
                }
            }
        }
    }
}

/// The outlines one element draws: a path, a rectangle, a circle, an ellipse, a line, a polyline
/// or a polygon. None for anything else.
fn element_outlines(name: &str, child: roxmltree::Node, here: Matrix, tolerance: f64) -> Vec<Path> {
    let mut shape = Outlines::new(here, tolerance);
    match name {
        "path" => shape.path_data(child.attribute("d").unwrap_or("")),
        "rect" => {
            let (rx, ry) = (child.attribute("rx").map(|_| attr(child, "rx")), child.attribute("ry").map(|_| attr(child, "ry")));
            let (rx, ry) = (rx.or(ry).unwrap_or(0.0), ry.or(rx).unwrap_or(0.0));
            let (w, h) = (attr(child, "width"), attr(child, "height"));
            if w > 0.0 && h > 0.0 {
                shape.rectangle(attr(child, "x"), attr(child, "y"), w, h, rx, ry);
            }
        }
        "circle" => {
            let r = attr(child, "r");
            if r > 0.0 {
                shape.ellipse([attr(child, "cx"), attr(child, "cy")], r, r);
            }
        }
        "ellipse" => {
            let (rx, ry) = (attr(child, "rx"), attr(child, "ry"));
            if rx > 0.0 && ry > 0.0 {
                shape.ellipse([attr(child, "cx"), attr(child, "cy")], rx, ry);
            }
        }
        "line" => {
            shape.current.push([attr(child, "x1"), attr(child, "y1")]);
            shape.current.push([attr(child, "x2"), attr(child, "y2")]);
            shape.finish(false);
        }
        "polyline" | "polygon" => {
            let v = numbers(child.attribute("points").unwrap_or(""));
            shape.current.extend(v.chunks_exact(2).map(|c| [c[0], c[1]]));
            shape.finish(name == "polygon");
        }
        _ => {}
    }
    shape.done
}

fn hidden(node: roxmltree::Node) -> bool {
    let plain = |t: &str| t.replace(' ', "");
    node.attribute("display") == Some("none") || node.attribute("style").is_some_and(|s| plain(s).contains("display:none"))
}

fn has_mask(node: roxmltree::Node) -> bool {
    node.attribute("clip-path").is_some() || node.attribute("style").is_some_and(|s| s.contains("clip-path"))
}

/// A picture: what's inside the file, or the name of the file it's in.
fn picture(node: roxmltree::Node, m: &Matrix) -> Option<SvgPicture> {
    let link = node.attributes().find(|a| a.name() == "href")?.value().trim();
    let source = match link.strip_prefix("data:") {
        Some(data) => {
            let (kind, text) = data.split_once(',')?;
            Source::Inside(crate::base64::decode(text).filter(|_| kind.ends_with("base64"))?)
        }
        // Nothing is fetched from the web.
        None if link.contains("://") => return None,
        None => Source::File(link.to_string()),
    };
    let (x, y, w, h) = (attr(node, "x"), attr(node, "y"), attr(node, "width"), attr(node, "height"));
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let (o, right, down) = (m.apply([x, y]), m.apply([x + w, y]), m.apply([x, y + h]));
    let way = |p: P| [p[0] - o[0], p[1] - o[1]];
    let (right, down) = (way(right), way(down));
    let size = [right[0].hypot(right[1]), down[0].hypot(down[1])];
    Some(SvgPicture { source, middle: m.apply([x + w / 2.0, y + h / 2.0]), size, angle: right[1].atan2(right[0]).to_degrees() })
}

/// A plain number from an attribute; `10px` counts as 10.
fn attr(node: roxmltree::Node, name: &str) -> f64 {
    node.attribute(name).and_then(|t| numbers(t).first().copied()).unwrap_or(0.0)
}

#[cfg(test)]
mod tests;
