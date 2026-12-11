//! Shapes as EPS and Adobe Illustrator files, which are both PostScript.

use crate::geometry::geom::Path;

/// The days of the week as a long date names them, Sunday first.
const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

/// The months as a long date names them, January first.
const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// Today as these files write it ("%A, %B %d, %Y": "Sunday, November 08, 2026").
pub(super) fn long_date() -> String {
    let (date, _) = crate::base::platform::now_strings();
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

/// The shapes' box in points for the EPS and AI exports: whole points outwards
/// for `%%BoundingBox`, eight decimals for `%%HiResBoundingBox`.
fn point_box(paths: &[Path], k: f64) -> (String, String) {
    let (lo, hi) = crate::geometry::geom::bbox(paths).unwrap_or(([0.0, 0.0], [0.0, 0.0]));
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
