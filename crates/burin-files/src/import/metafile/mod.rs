//! Reading vector metafiles: the 16-bit kind (.wmf, with or without the header giving its box and
//! units) and the 32-bit enhanced kind (.emf). Their lines, polygons, curves, rectangles, ellipses
//! and arcs come in with the transforms in force, the right way up, on a layer by pen colour when
//! there are several. Texts and pictures are left out and counted, and so are the records of the
//! newer form an enhanced file may hold, unless the other records draw the same. Burin's own
//! reader.

use super::{Layered, LeftOut};
use burin_base::i18n::tr;
use burin_geometry::geom::ARC_SAG_MM;

mod affine;
mod canvas;
mod emf;
mod mapping;
mod objects;
mod player;
mod record;
mod shapes;
mod types;
mod wmf;

/// Reads a metafile's drawing. `per_inch` is the job's units in an inch (25.4 for millimetres).
pub fn read(bytes: &[u8], per_inch: f64) -> Result<Layered, String> {
    let per_mm = per_inch / 25.4;
    let sag = ARC_SAG_MM * per_mm;
    let mut played = if emf::is_one(bytes) {
        emf::read(bytes, per_mm, sag)
    } else if wmf::is_one(bytes) {
        wmf::read(bytes, per_mm, sag)
    } else {
        return Err(tr("This is not a metafile Burin can read.").into());
    };
    if played.newer_records > 0 && played.newer_only {
        if played.lines.is_empty() {
            return Err(tr("This file keeps its drawing in a newer form Burin doesn't read. Save it again as a plain metafile.").into());
        }
        played.left_out.add_some(LeftOut::Other, played.newer_records);
    }
    let drawing = Layered::new(played.lines, colour_name);
    let mut said = Vec::new();
    if !played.sized {
        said.push(tf!("The file doesn't say its real size: it was counted at {} dots to the inch.", wmf::UNSAID_PER_INCH));
    }
    Ok(Layered { left_out: played.left_out, said, ..drawing })
}

/// A layer's name for the lines of a colour given with red in its lowest byte.
fn colour_name(colour: usize) -> String {
    let [red, green, blue] = [colour & 0xFF, (colour >> 8) & 0xFF, (colour >> 16) & 0xFF];
    tf!("Pen colour {}", format!("#{red:02X}{green:02X}{blue:02X}"))
}

#[cfg(test)]
mod tests;
