//! Reading a DXF drawing, from the oldest versions to the newest, as text or in binary: lines,
//! arcs, circles, ellipses, polylines (with their bulges), filled corners and splines, each with
//! the layer it is on, and blocks placed by INSERT (moved, scaled, mirrored, turned, in rows and
//! columns, blocks within blocks), at the size the file's unit says. Hatchings give the outlines
//! they fill, dimensions the lines and words of their blocks, texts and paragraphs come in as
//! texts. What is hidden, and what else isn't lines, is left out and counted. Burin's own reader.

use super::{Budget, ImportedText, LeftOuts, SizeDoubt};
use burin_geometry::geom::Path;
use placing::Placer;
use sections::Sections;

mod entity;
mod hatch;
mod pairs;
mod placing;
mod polyline;
pub(super) mod round;
mod sections;
mod spline;
mod unit;
mod writing;

/// A line of the drawing and the DXF layer it is on.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub layer: String,
    pub path: Path,
}

/// What a DXF file gave.
#[derive(Debug)]
pub struct Drawing {
    pub shapes: Vec<Shape>,
    /// Texts, each with its layer.
    pub texts: Vec<ImportedText>,
    pub left_out: LeftOuts,
    /// When the file gives no unit, or another than the job's.
    pub size_doubt: Option<SizeDoubt>,
}

/// Every line of a DXF drawing, with its layer, blocks placed where they are inserted, in the
/// job's unit (`metric`: millimetres, else inches). Curves are drawn as closely on the part in
/// either (`geom::arc_sag`).
pub fn read(bytes: &[u8], metric: bool) -> Result<Drawing, String> {
    read_within(bytes, metric, Budget::for_one_file())
}

/// `read`, making no more than `budget` allows.
fn read_within(bytes: &[u8], metric: bool, budget: Budget) -> Result<Drawing, String> {
    if bytes.starts_with(b"AC10") {
        return Err(burin_base::i18n::tr("This is a DWG file, which Burin can't read: save the drawing as DXF instead.").into());
    }
    let text = pairs::as_text(bytes);
    let sections = Sections::of(&pairs::of(&text));
    let unit = unit::Unit::of_code(sections.unit_code);
    let scale = unit.as_ref().map_or(1.0, |u| u.in_job(metric));
    let mut placer = Placer::new(&sections, burin_geometry::geom::arc_sag(metric), budget);
    placer.place_all(scale);
    let (shapes, texts, left_out) = placer.finish();
    Ok(Drawing { shapes, texts, left_out, size_doubt: unit::doubt(unit, sections.metric, metric) })
}

#[cfg(test)]
mod arcs_in_inches;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_curves;
#[cfg(test)]
mod tests_hostile;
#[cfg(test)]
mod tests_texts;
#[cfg(test)]
mod try_files;
