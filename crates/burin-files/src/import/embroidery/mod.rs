//! Reading embroidery stitch files (.dst, and the stitch block of .pes and .pec files): each run of
//! stitches between two jumps or changes of thread becomes an open line through its stitches, on
//! a layer by thread when there are several. The drawing is put with its lower left corner at the
//! sheet's. Burin's own reader.

use super::Layered;
use burin_base::i18n::tr;
use burin_geometry::geom::Path;

mod dst;
mod needle;
mod pec;

/// The stitch files' unit, a tenth of a millimetre, in an inch.
const UNITS_PER_INCH: f64 = 254.0;

/// Reads an embroidery file's stitches, telling the kinds apart by how they begin. `per_inch` is
/// the job's units in an inch (25.4 for millimetres).
pub fn read(bytes: &[u8], per_inch: f64) -> Result<Layered, String> {
    let (needle, whole) = if bytes.starts_with(b"#PES") {
        pec::read_pes(bytes)?
    } else if bytes.starts_with(b"#PEC") {
        pec::read(bytes, pec::PEC_FILE_BLOCK)?
    } else {
        dst::read(bytes)?
    };
    let runs = needle.finish();
    let corner = runs.iter().flat_map(|r| r.1.iter()).fold([f64::INFINITY; 2], |c, p| [c[0].min(p[0]), c[1].min(p[1])]);
    let lines = runs
        .into_iter()
        .map(|(thread, run)| {
            let pts = run
                .iter()
                .map(|p| [(p[0] - corner[0]) * per_inch / UNITS_PER_INCH, (p[1] - corner[1]) * per_inch / UNITS_PER_INCH])
                .collect();
            (thread, Path::open(pts))
        })
        .collect();
    let mut drawing = Layered::new(lines, |thread| tf!("Thread colour {}", thread + 1));
    if !whole {
        drawing.said.push(tr("The file ends before its last stitch: what comes before came in.").into());
    }
    Ok(drawing)
}

#[cfg(test)]
mod tests;
