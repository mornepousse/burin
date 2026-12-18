//! Reading drawings from PDF, Illustrator (.ai) and EPS files: the lines and curves a page paints,
//! as shapes at their real size. A PDF's page (and an .ai file of Illustrator 9 or later, which is a
//! PDF) is found through its objects, packed ones included; EPS and older .ai files are PostScript,
//! read from their drawing commands. Text, pictures and hidden layers are left out and counted;
//! clipping is passed over. Burin's own reader.

use super::LeftOuts;
use burin_geometry::geom::Path;
use document::read_pdf;
use painter::{NoDocument, Painter};

mod commands;
mod document;
mod layers;
mod objects;
mod painter;
mod postscript;
mod streams;

/// One PostScript point is this much of an inch.
const INCH_PER_POINT: f64 = 1.0 / 72.0;

/// What a file gave: each painted path as a shape (its outlines), in the job's units, and what was
/// left out.
#[derive(Debug, Default)]
pub struct Drawing {
    pub objects: Vec<Vec<Path>>,
    pub left_out: LeftOuts,
    /// What else there is to say of the file.
    pub said: Vec<String>,
}

/// Reads a PDF, Illustrator or EPS file's drawing. `per_inch` is the job's units in an inch (25.4
/// for millimetres).
pub fn read(bytes: &[u8], per_inch: f64) -> Result<Drawing, String> {
    let scale = per_inch * INCH_PER_POINT;
    // Curves are followed as closely on the part whichever unit the job is in.
    let sag = burin_geometry::geom::ARC_SAG_MM / 25.4 * per_inch;
    if bytes.starts_with(b"%PDF") || find(bytes, b"%PDF-", 0).is_some_and(|i| i < 1024) {
        return read_pdf(bytes, scale, sag);
    }
    // A DOS EPS (Windows) holds the PostScript at an offset given in its header.
    let ps = if bytes.starts_with(&[0xC5, 0xD0, 0xD3, 0xC6]) && bytes.len() > 12 {
        let at = u32::from_le_bytes(bytes[4..8].try_into().unwrap_or([0; 4])) as usize;
        let len = u32::from_le_bytes(bytes[8..12].try_into().unwrap_or([0; 4])) as usize;
        bytes.get(at..at.saturating_add(len)).ok_or_else(|| burin_base::i18n::tr("This EPS file is cut short.").to_string())?
    } else {
        // Files sent by a printer driver begin with an end-of-job mark.
        &bytes[bytes.iter().take_while(|b| **b == 4 || b.is_ascii_whitespace()).count()..]
    };
    if ps.starts_with(b"%!") {
        let mut painter = Painter::new([scale, 0.0, 0.0, scale, 0.0, 0.0], sag);
        painter.run(ps, true, &NoDocument);
        return Ok(Drawing { objects: dedupe(painter.objects), left_out: painter.left_out, said: Vec::new() });
    }
    Err(burin_base::i18n::tr("This file is neither a PDF nor a PostScript drawing.").into())
}

fn find(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if from >= hay.len() || needle.is_empty() {
        return None;
    }
    hay[from..].windows(needle.len()).position(|w| w == needle).map(|p| p + from)
}

/// Removes repeated shapes: a page often fills a path, then strokes the same path again. Each
/// shape is known by a hash of its points, compared in full only with those of the same hash, so
/// no second copy of the drawing is made.
fn dedupe(objects: Vec<Vec<Path>>) -> Vec<Vec<Path>> {
    use std::hash::{BuildHasher, Hash, Hasher};
    let hashing = std::collections::hash_map::RandomState::new();
    let mut seen: std::collections::HashMap<u64, Vec<usize>> = std::collections::HashMap::new();
    let mut kept: Vec<Vec<Path>> = Vec::new();
    for o in objects {
        let mut h = hashing.build_hasher();
        key(&o).for_each(|k| k.hash(&mut h));
        let same = seen.entry(h.finish()).or_default();
        if !same.iter().any(|&i| key(&kept[i]).eq(key(&o))) {
            same.push(kept.len());
            kept.push(o);
        }
    }
    kept
}

/// A shape's points, rounded, as shapes are told apart.
fn key(o: &[Path]) -> impl Iterator<Item = (i64, i64)> + '_ {
    o.iter().flat_map(|p| p.pts.iter()).map(|q| ((q[0] * 1e4).round() as i64, (q[1] * 1e4).round() as i64))
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod try_files;
