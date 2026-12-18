//! 3D models in OBJ files.

use burin_model3d::mesh::Triangle;

/// The triangles read at most, as for 3MF files.
#[cfg(not(test))]
const TRIANGLE_BUDGET: usize = 20_000_000;
/// Smaller in tests, so a hostile file reaches it quickly.
#[cfg(test)]
const TRIANGLE_BUDGET: usize = 100_000;

/// The triangles of an OBJ file; a face with more corners is cut into triangles from its first.
pub fn parse_obj(text: &str) -> Vec<Triangle> {
    let mut points: Vec<[f32; 3]> = Vec::new();
    let mut out = Vec::new();
    // A long line goes on after a backslash.
    for line in text.replace("\\\r\n", " ").replace("\\\n", " ").lines() {
        let mut words = line.split_whitespace();
        match words.next() {
            Some("v") => {
                let v: Vec<f32> = words.filter_map(|w| w.parse().ok()).collect();
                if let [x, y, z, ..] = v[..] {
                    points.push([x, y, z]);
                }
            }
            Some("f") => {
                // Counted from 1, or backwards from the last point read.
                let corners: Vec<[f32; 3]> = words
                    .filter_map(|w| {
                        let k: i64 = w.split('/').next()?.parse().ok()?;
                        let at = if k < 0 { points.len() as i64 + k } else { k - 1 };
                        points.get(usize::try_from(at).ok()?).copied()
                    })
                    .collect();
                for k in 2..corners.len() {
                    if out.len() >= TRIANGLE_BUDGET {
                        return out;
                    }
                    out.push([corners[0], corners[k - 1], corners[k]]);
                }
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_obj_file_is_read() {
        let text = "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nvn 0 0 1\nf 1//1 2//1 \\\n3//1 4//1\nf -1 -2 99\n";
        let tris = parse_obj(text);
        assert_eq!(tris.len(), 2);
        assert_eq!(tris[1], [[0.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]]);
    }

    #[test]
    fn a_face_of_endless_corners_stops_at_the_triangle_limit() {
        // Two bytes a corner, each a triangle of 36 bytes.
        let text = format!("v 0 0 0\nv 1 0 0\nv 1 1 0\nf{}\n", " 1".repeat(3 * TRIANGLE_BUDGET));
        assert_eq!(parse_obj(&text).len(), TRIANGLE_BUDGET);
    }
}
