//! Tests of the files written for other programs.

use super::*;
use crate::geometry::geom::{rect, Path};

#[test]
fn an_svg_can_be_read_back_at_the_same_place() {
    let paths = vec![Path::closed(rect([2.5, 2.5], 3.0, 1.0, 0.0))];
    let text = svg_text(&paths, 10.0, 8.0, "in");
    assert!(text.contains("width=\"10in\"") && text.contains("viewBox=\"0 0 10 8\""));
    // Y is measured from the top in the file: 8 - 2 = 6 for the lowest corner.
    assert!(text.contains(" 6 "), "{text}");
    assert!(crate::files::import::svg::read(&text, 1.0).is_ok());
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
    assert!(postscript::long_date().contains(", "));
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

#[test]
fn a_dxf_can_be_read_back() {
    let shapes = vec![Path::closed(rect([1.0, 1.0], 2.0, 2.0, 0.0)), Path::open(vec![[0.0, 0.0], [3.0, 4.0]])];
    let drawing = crate::files::import::dxfin::read(dxf_text(&shapes).as_bytes(), true).unwrap();
    let read: Vec<Path> = drawing.shapes.into_iter().map(|s| s.path).collect();
    assert_eq!(read.len(), 2);
    assert!(read[0].closed && !read[1].closed);
    assert_eq!(read[1].pts[1], [3.0, 4.0]);
}
