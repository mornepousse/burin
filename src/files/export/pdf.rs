//! Shapes as a page of a PDF file.

use super::num;
use crate::geometry::geom::Path;

/// The shapes on a page the size of the job.
pub fn pdf_bytes(paths: &[Path], width: f64, height: f64, points_per_unit: f64) -> Vec<u8> {
    let content = format!("0.5 w\n{}", line_art(paths, points_per_unit, "m", "l", "h", "S"));
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Contents 4 0 R >>",
            num(width * points_per_unit),
            num(height * points_per_unit)
        ),
        format!("<< /Length {} >>\nstream\n{content}endstream", content.len()),
    ];
    let mut out = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    for (i, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.push_str(&format!("{} 0 obj\n{object}\nendobj\n", i + 1));
    }
    let table = out.len();
    out.push_str(&format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1));
    for offset in offsets {
        out.push_str(&format!("{offset:010} 00000 n \n"));
    }
    out.push_str(&format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n", objects.len() + 1));
    out.into_bytes()
}

/// The shapes drawn with these operators, in points from the job's bottom left corner.
fn line_art(paths: &[Path], points_per_unit: f64, moveto: &str, lineto: &str, close: &str, stroke: &str) -> String {
    let mut s = String::new();
    for path in paths {
        for (i, p) in path.pts.iter().enumerate() {
            s.push_str(&format!(
                "{} {} {}\n",
                num(p[0] * points_per_unit),
                num(p[1] * points_per_unit),
                if i == 0 { moveto } else { lineto }
            ));
        }
        if path.closed {
            s.push_str(close);
            s.push('\n');
        }
        s.push_str(stroke);
        s.push('\n');
    }
    s
}
