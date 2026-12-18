//! Reading drawings from SVG files, whichever program wrote them: the page's real size and each
//! program's own dots to the inch (length.rs), frames and how they fit (viewport.rs), style
//! sheets (style.rs), copies, groups, layers and what is hidden (visit.rs), texts (writing.rs).

use crate::import::Budget;
use length::{dots_per_inch, doubt, is_real};
use matrix::{transform_of, Matrix};
use place::Place;
use shape::Units;
pub use types::{Source, SvgDrawing, SvgPicture};
use viewport::{fitted, page_size, view_box};
use visit::Walk;

mod element_memo;
mod entities;
mod file;
mod groups;
mod length;
mod matrix;
mod outlines;
mod picture;
mod place;
mod scan;
mod shape;
mod style;
mod types;
mod viewport;
mod visit;
mod writing;

/// How many nodes (elements, texts, comments) a drawing may hold: a drawing of 100 MB holds a
/// few million at most; past it the file is made to fill the memory.
const NODE_ALLOWANCE: u32 = 5_000_000;

/// Reads a drawing from its file, packed or not. See `read`.
pub fn read_file(bytes: &[u8], per_inch: f64) -> Result<SvgDrawing, String> {
    read(&file::text_of(bytes)?, per_inch)
}

/// Reads a drawing, at its real size in job units (`per_inch` is 1 for inches, 25.4 for mm).
/// The bottom of the drawing's page lands on Y = 0, as SVG counts downward from the top.
pub fn read(text: &str, per_inch: f64) -> Result<SvgDrawing, String> {
    read_within(text, per_inch, Budget::for_one_file())
}

/// `read`, making no more than `budget` allows.
fn read_within(text: &str, per_inch: f64, budget: Budget) -> Result<SvgDrawing, String> {
    // Entities are let through for the names programs give their namespaces; any other is dropped first.
    let text = entities::check(text)?;
    let text: &str = &text;
    let options = roxmltree::ParsingOptions { allow_dtd: true, nodes_limit: NODE_ALLOWANCE, ..Default::default() };
    let doc = roxmltree::Document::parse_with_options(text, options).map_err(|e| tf!("This SVG file can't be read: {e}"))?;
    let root = doc.root_element();
    if root.tag_name().name() != "svg" {
        return Err(burin_base::i18n::tr("This file is not an SVG drawing.").into());
    }
    let dots = dots_per_inch(text, root);
    let k = per_inch / dots;
    let (width, height) = page_size(root, dots);
    // Page coordinates to job coordinates: same scale, Y turned over.
    let mut m = Matrix([k, 0.0, 0.0, -k, 0.0, height.unwrap_or(0.0) * k]);
    let mut frame = [width.unwrap_or(0.0), height.unwrap_or(0.0)];
    if let (Some(view), Some(w), Some(h)) = (view_box(root), width, height) {
        m = m.then_inner(fitted(root, view, [w, h]));
        frame = [view[2], view[3]];
    }
    if let Some(t) = root.attribute("transform") {
        m = m.then_inner(transform_of(t));
    }
    let mut walk = Walk::new(root, 0.002 * per_inch, budget);
    walk.inside(root, Place::new(m, Units { frame, per_inch: dots }));
    let mut out = walk.out;
    // Layers only say something when there are several.
    if out.layers.windows(2).all(|w| w[0] == w[1]) {
        out.layers.clear();
    }
    // With no page height to go by, the drawing itself sits on Y = 0.
    if height.is_none() {
        rest_on_zero(&mut out);
    }
    if !["width", "height"].iter().any(|n| root.attribute(*n).is_some_and(is_real)) {
        out.size_doubt = Some(doubt(dots, per_inch));
    }
    Ok(out)
}

/// Moves the drawing up or down so that its lowest point is on Y = 0.
fn rest_on_zero(out: &mut SvgDrawing) {
    let low = out.objects.iter().flatten().flat_map(|p| p.pts.iter()).map(|p| p[1]).fold(f64::MAX, f64::min);
    if low == f64::MAX {
        return;
    }
    for p in out.objects.iter_mut().flatten().flat_map(|p| p.pts.iter_mut()) {
        p[1] -= low;
    }
    for p in &mut out.pictures {
        p.middle[1] -= low;
    }
    for t in &mut out.texts {
        t.at[1] -= low;
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_hostile;
