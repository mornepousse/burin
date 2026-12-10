//! Reading a model file's triangles.

use crate::i18n::tr;
use crate::import::mesh::{self, Triangle};
use crate::import::threemf;

/// The triangles of an STL file, in either of its two forms.
pub(super) fn parse_stl(bytes: &[u8]) -> Result<Vec<Triangle>, String> {
    if bytes.len() >= 84 {
        let count = u32::from_le_bytes([bytes[80], bytes[81], bytes[82], bytes[83]]) as usize;
        if count > 0 && count.checked_mul(50).is_some_and(|len| len <= bytes.len() - 84) {
            // Some programs write a few bytes more after the last triangle.
            let tris = bytes[84..84 + count * 50]
                .as_chunks::<50>()
                .0
                .iter()
                .map(|t| {
                    let at = |i: usize| f32::from_le_bytes([t[i], t[i + 1], t[i + 2], t[i + 3]]);
                    [[at(12), at(16), at(20)], [at(24), at(28), at(32)], [at(36), at(40), at(44)]]
                })
                .collect();
            return Ok(tris);
        }
    }
    let text = String::from_utf8_lossy(bytes);
    let mut corners: Vec<[f32; 3]> = Vec::new();
    for line in text.lines() {
        let mut words = line.split_whitespace();
        if words.next().is_some_and(|w| w.eq_ignore_ascii_case("vertex")) {
            let v: Vec<f32> = words.filter_map(|w| w.parse().ok()).collect();
            if v.len() == 3 {
                corners.push([v[0], v[1], v[2]]);
            }
        }
    }
    let tris: Vec<Triangle> = corners.as_chunks::<3>().0.to_vec();
    if tris.is_empty() {
        return Err(tr("This file has no 3D surface this program can read.").into());
    }
    Ok(tris)
}

/// The triangles of an STL, OBJ or 3MF file.
pub(super) fn parse_model(name: &str, bytes: &[u8]) -> Result<Vec<Triangle>, String> {
    if threemf::is_archive(bytes) {
        return threemf::read(bytes);
    }
    if !name.to_ascii_lowercase().ends_with(".obj") {
        return parse_stl(bytes);
    }
    let tris = mesh::parse_obj(&String::from_utf8_lossy(bytes));
    if tris.is_empty() {
        return Err(tr("This file has no 3D surface this program can read.").into());
    }
    Ok(tris)
}
