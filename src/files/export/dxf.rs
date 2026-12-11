//! Shapes as a DXF file.

use crate::geometry::geom::Path;

/// The shapes as polylines.
pub fn dxf_text(paths: &[Path]) -> String {
    let mut s = String::from("0\nSECTION\n2\nENTITIES\n");
    for p in paths {
        s += &format!("0\nLWPOLYLINE\n8\n0\n90\n{}\n70\n{}\n", p.pts.len(), p.closed as i32);
        for q in &p.pts {
            s += &format!("10\n{:.5}\n20\n{:.5}\n", q[0], q[1]);
        }
    }
    s + "0\nENDSEC\n0\nEOF\n"
}
