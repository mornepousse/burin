//! Shapes as an SVG file.

use super::num;
use crate::geometry::geom::Path;

/// The shapes as an SVG file, at their real size. SVG's Y goes down, and the job's goes up.
pub fn svg_text(paths: &[Path], width: f64, height: f64, unit: &str) -> String {
    let mut s = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}{unit}\" height=\"{h}{unit}\" viewBox=\"0 0 {w} {h}\">\n",
        w = num(width),
        h = num(height),
    );
    for path in paths {
        let mut d = String::new();
        for (i, p) in path.pts.iter().enumerate() {
            d.push_str(&format!("{}{} {} ", if i == 0 { "M" } else { "L" }, num(p[0]), num(height - p[1])));
        }
        if path.closed {
            d.push('Z');
        }
        s.push_str(&format!(
            "<path d=\"{}\" fill=\"none\" stroke=\"black\" stroke-width=\"{}\"/>\n",
            d.trim_end(),
            num(width.max(height) / 1000.0)
        ));
    }
    s.push_str("</svg>\n");
    s
}
