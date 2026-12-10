//! The shapes and models written as files other programs read: SVG, EPS, AI, PDF, STL and a grey
//! picture of heights. No window here: the menus call these with what to write.

use crate::geom::Path;

/// Points to the millimetre, as the EPS and AI exports scale: 72 / 25.4.
pub const POINTS_PER_MM: f64 = 2.834645669291339;

/// The days of the week as a long date names them, Sunday first.
const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

/// The months as a long date names them, January first.
const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// A triangle of a solid's surface: its three corners.
type Triangle = [[f32; 3]; 3];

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

/// Today as these files write it ("%A, %B %d, %Y": "Sunday, November 08, 2026").
fn long_date() -> String {
    let (date, _) = crate::cam::postp::now_strings();
    let parts: Vec<i64> = date.split('-').filter_map(|p| p.parse().ok()).collect();
    let [y, m, d] = parts[..] else { return date };
    // Sakamoto's day of the week.
    let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let yy = if m < 3 { y - 1 } else { y };
    let wd = (yy + yy / 4 - yy / 100 + yy / 400 + t[(m - 1) as usize] + d).rem_euclid(7) as usize;
    format!("{}, {} {:02}, {}", DAYS[wd], MONTHS[(m - 1) as usize], d, y)
}

/// Encapsulated PostScript: the shapes' box, the
/// title and date, empty setup and prolog, then each shape stroked. Points are 72 to the inch.
pub fn eps_text(paths: &[Path], _width: f64, _height: f64, points_per_unit: f64) -> String {
    let (bbox, hires) = point_box(paths, points_per_unit);
    format!(
        "%!PS-Adobe-3.0 EPSF-3.0\n{bbox}{hires}%%Creator: Burin\n%%Title: Exported data from Burin\n%%CreationDate: {}\n%%EndComments\n%%BeginSetup\n%%EndSetup\n%%BeginProlog\n%%EndProlog\n\n{}",
        long_date(),
        ps_paths(paths, points_per_unit, "moveto", "lineto", "stroke"),
    )
}

/// An Adobe Illustrator 3 file: the same box and
/// date, the AI3 resources it names, black stroke (`0 0 0 1 K`, `0 J 0 j 1 w 4 M []0 d`), then each
/// shape with `m`, `L` and `S`. Burin's shapes are lines.
pub fn ai_text(paths: &[Path], points_per_unit: f64) -> String {
    let (bbox, hires) = point_box(paths, points_per_unit);
    let mut s = String::from("%!PS-Adobe-3.0\n%%Creator: Adobe Illustrator(TM) 3.2\n%%Title: Exported data from Burin\n");
    s.push_str(&format!("%%CreationDate: {}\n{bbox}{hires}", long_date()));
    for line in [
        "%%DocumentProcessColors: Black",
        "%%DocumentNeededResources: procset Adobe_packedarray 2.0 0",
        "%%+ procset Adobe_cshow 1.1 0",
        "%%+ procset Adobe_customcolor 1.0 0",
        "%%+ procset Adobe_Illustrator_AI3 1.0 1",
        "%%AI3_ColorUsage: Color",
        "%%AI3_DocumentPreview: None",
        "%%PageOrigin:0 0",
        "%%EndComments",
        "%%BeginProlog",
        "%%IncludeResource: procset Adobe_packedarray 2.0 0",
        "Adobe_packedarray /initialize get exec",
        "%%IncludeResource: procset Adobe_cshow 1.1 0",
        "%%IncludeResource: procset Adobe_customcolor 1.0 0",
        "%%IncludeResource: procset Adobe_Illustrator_AI3 1.0 1",
        "%%EndProlog",
        "%%BeginSetup",
        "Adobe_cshow /initialize get exec",
        "Adobe_customcolor /initialize get exec",
        "Adobe_Illustrator_AI3 /initialize get exec",
        "%%EndSetup",
        "0 A",
        "0 R",
        "0 0 0 1 K",
        "0 J 0 j 1 w 4 M []0 d",
    ] {
        s.push_str(line);
        s.push('\n');
    }
    s.push_str(&ps_paths(paths, points_per_unit, "m", "L", "S"));
    for line in [
        "%%PageTrailer",
        "gsave annotatepage grestore showpage",
        "%%Trailer",
        "Adobe_Illustrator_AI3 /terminate get exec",
        "Adobe_customcolor /terminate get exec",
        "Adobe_cshow /terminate get exec",
        "Adobe_packedarray /terminate get exec",
        "%%EOF",
    ] {
        s.push_str(line);
        s.push('\n');
    }
    s
}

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

/// The drawing operators both EPS and PDF use, in points from the job's bottom left corner.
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

/// A model's surface as a closed binary STL, with no more than about `most` squares of it.
pub fn stl_bytes(model: &crate::model3d::relief::Grid, most: usize) -> Vec<u8> {
    let stride = (((model.nx * model.ny) as f64 / most.max(1) as f64).sqrt().ceil() as usize).max(1);
    let columns: Vec<usize> = (0..model.nx).step_by(stride).collect();
    let rows: Vec<usize> = (0..model.ny).step_by(stride).collect();
    let bottom = model.data.iter().copied().filter(|z| z.is_finite()).fold(0.0f32, f32::min) - model.cell as f32;
    let mut triangles: Vec<Triangle> = Vec::new();
    top_and_bottom(model, &columns, &rows, bottom, &mut triangles);
    walls(model, &columns, &rows, bottom, &mut triangles);
    stl_of(&triangles)
}

/// The model's height at a place of its grid; nought where it has none.
fn height(model: &crate::model3d::relief::Grid, ix: usize, iy: usize) -> f32 {
    let z = model.data[ix + iy * model.nx];
    if z.is_finite() {
        z
    } else {
        0.0
    }
}

/// The point of the solid over a place of the model's grid, at height `z`.
fn corner(model: &crate::model3d::relief::Grid, ix: usize, iy: usize, z: f32) -> [f32; 3] {
    [(ix as f64 * model.cell) as f32, (iy as f64 * model.cell) as f32, z]
}

/// A square as two triangles.
fn square(triangles: &mut Vec<Triangle>, a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]) {
    triangles.push([a, b, c]);
    triangles.push([a, c, d]);
}

/// The model's surface and the flat bottom under it, a square of each for each square of the grid kept.
fn top_and_bottom(model: &crate::model3d::relief::Grid, columns: &[usize], rows: &[usize], bottom: f32, triangles: &mut Vec<Triangle>) {
    for j in 1..rows.len() {
        for i in 1..columns.len() {
            let (x0, x1, y0, y1) = (columns[i - 1], columns[i], rows[j - 1], rows[j]);
            square(
                triangles,
                corner(model, x0, y0, height(model, x0, y0)),
                corner(model, x1, y0, height(model, x1, y0)),
                corner(model, x1, y1, height(model, x1, y1)),
                corner(model, x0, y1, height(model, x0, y1)),
            );
            square(
                triangles,
                corner(model, x0, y0, bottom),
                corner(model, x0, y1, bottom),
                corner(model, x1, y1, bottom),
                corner(model, x1, y0, bottom),
            );
        }
    }
}

/// The four walls that close the solid, from the bottom up to the surface along each side.
fn walls(model: &crate::model3d::relief::Grid, columns: &[usize], rows: &[usize], bottom: f32, triangles: &mut Vec<Triangle>) {
    let (first_x, last_x, first_y, last_y) = (columns[0], *columns.last().unwrap_or(&0), rows[0], *rows.last().unwrap_or(&0));
    for i in 1..columns.len() {
        let (x0, x1) = (columns[i - 1], columns[i]);
        square(
            triangles,
            corner(model, x0, first_y, bottom),
            corner(model, x1, first_y, bottom),
            corner(model, x1, first_y, height(model, x1, first_y)),
            corner(model, x0, first_y, height(model, x0, first_y)),
        );
        square(
            triangles,
            corner(model, x1, last_y, bottom),
            corner(model, x0, last_y, bottom),
            corner(model, x0, last_y, height(model, x0, last_y)),
            corner(model, x1, last_y, height(model, x1, last_y)),
        );
    }
    for j in 1..rows.len() {
        let (y0, y1) = (rows[j - 1], rows[j]);
        square(
            triangles,
            corner(model, last_x, y0, bottom),
            corner(model, last_x, y1, bottom),
            corner(model, last_x, y1, height(model, last_x, y1)),
            corner(model, last_x, y0, height(model, last_x, y0)),
        );
        square(
            triangles,
            corner(model, first_x, y1, bottom),
            corner(model, first_x, y0, bottom),
            corner(model, first_x, y0, height(model, first_x, y0)),
            corner(model, first_x, y1, height(model, first_x, y1)),
        );
    }
}

/// Triangles as a binary STL file.
fn stl_of(triangles: &[Triangle]) -> Vec<u8> {
    let mut out = Vec::with_capacity(84 + triangles.len() * 50);
    out.extend_from_slice(&[0u8; 80]);
    out.extend_from_slice(&(triangles.len() as u32).to_le_bytes());
    for triangle in triangles {
        out.extend_from_slice(&[0u8; 12]);
        for point in triangle {
            for v in point {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        out.extend_from_slice(&[0u8; 2]);
    }
    out
}

/// A model's heights as a 16 bit grey picture: white is the highest. The first row of a picture is its top.
pub fn grey_picture(model: &crate::model3d::relief::Grid) -> image::ImageBuffer<image::Luma<u16>, Vec<u16>> {
    let finite = || model.data.iter().copied().filter(|z| z.is_finite());
    let low = finite().fold(f32::INFINITY, f32::min);
    let high = finite().fold(f32::NEG_INFINITY, f32::max);
    let range = (high - low).max(1e-9);
    image::ImageBuffer::from_fn(model.nx as u32, model.ny as u32, |x, y| {
        let z = model.data[x as usize + (model.ny - 1 - y as usize) * model.nx];
        let level = if z.is_finite() { (z - low) / range } else { 0.0 };
        image::Luma([(level.clamp(0.0, 1.0) * 65535.0) as u16])
    })
}

/// Number text for drawing files, with no more digits than it needs.
fn num(v: f64) -> String {
    let text = format!("{v:.5}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// The shapes' box in points for the EPS and AI exports: whole points outwards
/// for `%%BoundingBox`, eight decimals for `%%HiResBoundingBox`.
fn point_box(paths: &[Path], k: f64) -> (String, String) {
    let (lo, hi) = crate::geom::bbox(paths).unwrap_or(([0.0, 0.0], [0.0, 0.0]));
    (
        format!(
            "%%BoundingBox: {} {} {} {}\n",
            (lo[0] * k).floor() as i64,
            (lo[1] * k).floor() as i64,
            (hi[0] * k).ceil() as i64,
            (hi[1] * k).ceil() as i64
        ),
        format!("%%HiResBoundingBox: {:.8} {:.8} {:.8} {:.8}\n", lo[0] * k, lo[1] * k, hi[0] * k, hi[1] * k),
    )
}

/// Each shape as a move, its lines, and its stroke. A closed one draws its last side back to the
/// start rather than closing.
fn ps_paths(paths: &[Path], k: f64, moveto: &str, lineto: &str, stroke: &str) -> String {
    let mut s = String::new();
    for path in paths.iter().filter(|p| !p.pts.is_empty()) {
        let pts = path.pts.iter().chain(path.closed.then(|| &path.pts[0]));
        for (i, p) in pts.enumerate() {
            s.push_str(&format!("{:.6} {:.6} {}\n", p[0] * k, p[1] * k, if i == 0 { moveto } else { lineto }));
        }
        s.push_str(stroke);
        s.push('\n');
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::rect;

    #[test]
    fn an_svg_can_be_read_back_at_the_same_place() {
        let paths = vec![Path::closed(rect([2.5, 2.5], 3.0, 1.0, 0.0))];
        let text = svg_text(&paths, 10.0, 8.0, "in");
        assert!(text.contains("width=\"10in\"") && text.contains("viewBox=\"0 0 10 8\""));
        // Y is measured from the top in the file: 8 - 2 = 6 for the lowest corner.
        assert!(text.contains(" 6 "), "{text}");
        assert!(crate::import::svg::read(&text, 1.0).is_ok());
    }

    #[test]
    fn eps_and_pdf_are_in_points_at_the_real_size() {
        let paths = vec![Path::closed(rect([1.0, 1.0], 1.0, 1.0, 0.0))];
        let eps = eps_text(&paths, 10.0, 5.0, 72.0);
        // The shapes' own box, in whole points outwards, and the last side drawn back to the start.
        assert!(
            eps.starts_with("%!PS-Adobe-3.0 EPSF-3.0\n")
                && eps.contains("%%BoundingBox: 36 36 108 108\n")
                && eps.contains("%%HiResBoundingBox: 36.00000000 36.00000000 108.00000000 108.00000000"),
            "{eps}"
        );
        assert!(!eps.contains("closepath") && eps.matches("lineto").count() == 4 && eps.trim_end().ends_with("stroke"));
        let ai = ai_text(&paths, 72.0);
        assert!(ai.starts_with("%!PS-Adobe-3.0\n%%Creator: Adobe Illustrator(TM) 3.2\n") && ai.contains("%%BoundingBox: 36 36 108 108\n"));
        assert!(
            ai.contains("0 0 0 1 K\n0 J 0 j 1 w 4 M []0 d\n36.000000 36.000000 m\n")
                && ai.matches(" L\n").count() == 4
                && ai.contains("\nS\n%%PageTrailer\n")
                && ai.ends_with("%%EOF\n")
        );
        assert!(long_date().contains(", "));
        let pdf = pdf_bytes(&paths, 10.0, 5.0, 72.0);
        let text = String::from_utf8(pdf).unwrap();
        assert!(text.starts_with("%PDF-1.4") && text.contains("/MediaBox [0 0 720 360]"));
        // The table at the end says where it starts, and each object is where it says.
        let table: usize = text.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
        assert!(text[table..].starts_with("xref"));
        for (i, line) in text[table..].lines().skip(3).take(4).enumerate() {
            let at: usize = line[..10].parse().unwrap();
            assert!(text[at..].starts_with(&format!("{} 0 obj", i + 1)));
        }
    }
}
