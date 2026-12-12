//! The parts the toolpaths cut out, as solids: worked out from the drawing, named after its
//! pieces, and written as STEP or STL. Burin's own.

use crate::Doc;
use burin_geometry::geom::regions::Shapes;
use burin_geometry::geom::{self, Path};
use burin_model3d::solid::Removal;
use cuts::machined_parts;

mod cuts;

/// A name made fit for a file: the characters that can't be in one become underscores.
pub fn file_stem_of(name: &str) -> String {
    let stem: String = name.chars().map(|c| if ":\"/'<>?*|^\\".contains(c) { '_' } else { c }).collect();
    let stem = stem.trim();
    if stem.is_empty() {
        "toolpaths".to_string()
    } else {
        stem.to_string()
    }
}

/// Each machined part as a solid in millimetres, named after the drawing's piece it lies in
/// (`stem-name`), or numbered: (file stem, bytes), as STEP (`step`) or STL.
pub fn carved_piece_files_as(doc: &Doc, stem: &str, step: bool) -> Vec<(String, Vec<u8>)> {
    carved_part_solids(doc, stem)
        .into_iter()
        .map(|(file, solid)| {
            let bytes =
                if step { burin_model3d::solid::step_text(&solid, &file).into_bytes() } else { burin_model3d::solid::stl_bytes(&solid) };
            (file, bytes)
        })
        .collect()
}

/// Every machined part in one STEP assembly, each a component where it lies on the sheet, to
/// open at once in a CAD program and put together. Burin's own.
pub fn carved_assembly_step(doc: &Doc, stem: &str) -> Option<Vec<u8>> {
    let parts = carved_part_solids(doc, stem);
    (!parts.is_empty()).then(|| burin_model3d::solid::step_assembly(&parts, stem).into_bytes())
}

/// Each machined part as a solid in millimetres, with its file stem.
fn carved_part_solids(doc: &Doc, stem: &str) -> Vec<(String, burin_model3d::solid::Solid)> {
    let scale = if doc.job.units == crate::Units::Mm { 1.0 } else { 25.4 };
    named_parts(doc, stem)
        .into_iter()
        .filter_map(|(file, _, outline, removals)| {
            burin_model3d::solid::part_solid(&outline, &removals, doc.job.thickness(), scale).map(|solid| (file, solid))
        })
        .collect()
}

/// Each machined part, biggest first, with its file stem (`stem-name`, or numbered) and its
/// name: the drawing's piece it lies in, or "Part n".
pub fn named_parts(doc: &Doc, stem: &str) -> Vec<(String, String, Shapes, Vec<Removal>)> {
    let shapes = doc.vectors.current_paths();
    let named: Vec<(String, Vec<Path>)> = doc
        .pieces()
        .rows()
        .into_iter()
        .map(|row| (row.name, row.shapes.iter().filter_map(|id| shapes.get(id)).flatten().filter(|p| p.closed).cloned().collect()))
        .collect();
    let mut parts = machined_parts(doc);
    // Biggest first, as a person lists them.
    parts.sort_by(|a, b| geom::signed_area(&b.0[0][0]).total_cmp(&geom::signed_area(&a.0[0][0])));
    let count = parts.len();
    let mut out: Vec<(String, String, Shapes, Vec<Removal>)> = Vec::new();
    for (k, (outline, removals)) in parts.into_iter().enumerate() {
        let ring = &outline[0][0];
        let (a, b) = (ring[0], ring[1]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = dx.hypot(dy).max(geom::NIL);
        let at = [(a[0] + b[0]) / 2.0 - dy / len * 1e-3, (a[1] + b[1]) / 2.0 + dx / len * 1e-3];
        let piece = named.iter().find(|(_, paths)| geom::inside_even_odd(paths.iter(), at)).map(|(name, _)| name.clone());
        let mut file = match (&piece, count) {
            (Some(n), _) => format!("{stem}-{}", file_stem_of(n)),
            (None, 1) => stem.to_string(),
            (None, _) => format!("{stem}-{}", k + 1),
        };
        if out.iter().any(|(f, ..)| *f == file) {
            file = format!("{file}-{}", k + 1);
        }
        let mut name = piece.unwrap_or_else(|| tf!("Part {}", k + 1));
        if out.iter().any(|(_, n, ..)| *n == name) {
            name = format!("{name} {}", k + 1);
        }
        out.push((file, name, outline, removals));
    }
    out
}
