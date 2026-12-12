//! Reading a model file's triangles.

use super::{obj, threemf};
use burin_base::i18n::tr;
use burin_model3d::mesh::Triangle;

/// The triangles of an STL file, in either of its two forms.
pub fn parse_stl(bytes: &[u8]) -> Result<Vec<Triangle>, String> {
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
pub fn parse_model(name: &str, bytes: &[u8]) -> Result<Vec<Triangle>, String> {
    if threemf::is_archive(bytes) {
        return threemf::read(bytes);
    }
    if !name.to_ascii_lowercase().ends_with(".obj") {
        return parse_stl(bytes);
    }
    let tris = obj::parse_obj(&String::from_utf8_lossy(bytes));
    if tris.is_empty() {
        return Err(tr("This file has no 3D surface this program can read.").into());
    }
    Ok(tris)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square pyramid: base 10 by 10 at z = 0, top at z = 5.
    fn pyramid() -> Vec<Triangle> {
        let (a, b, c, d) = ([0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0], [0.0, 10.0, 0.0]);
        let tip = [5.0, 5.0, 5.0];
        vec![[a, b, tip], [b, c, tip], [c, d, tip], [d, a, tip], [a, c, b], [a, d, c]]
    }

    fn binary(tris: &[Triangle]) -> Vec<u8> {
        let mut out = vec![0u8; 80];
        out.extend_from_slice(&(tris.len() as u32).to_le_bytes());
        for t in tris {
            out.extend_from_slice(&[0u8; 12]);
            for p in t {
                for v in p {
                    out.extend_from_slice(&v.to_le_bytes());
                }
            }
            out.extend_from_slice(&[0u8; 2]);
        }
        out
    }

    fn ascii(tris: &[Triangle]) -> String {
        let mut s = String::from("solid demo\n");
        for t in tris {
            s += " facet normal 0 0 1\n  outer loop\n";
            for p in t {
                s += &format!("   vertex {} {} {}\n", p[0], p[1], p[2]);
            }
            s += "  endloop\n endfacet\n";
        }
        s + "endsolid demo\n"
    }

    #[test]
    fn both_stl_forms_read_the_same_triangles() {
        let bin = parse_stl(&binary(&pyramid())).unwrap();
        let txt = parse_stl(ascii(&pyramid()).as_bytes()).unwrap();
        assert_eq!(bin.len(), 6);
        assert_eq!(bin, txt);
        assert!(parse_stl(b"nothing useful here").unwrap_err().contains("no 3D surface"));
    }
}
