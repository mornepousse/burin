//! Tests of the DXF reader.

use super::*;
use crate::files::import::LeftOut;

fn shapes(dxf: &str) -> Vec<Shape> {
    read(dxf.as_bytes(), true).unwrap().shapes
}

fn dxf(blocks: &str, entities: &str) -> String {
    format!("0\nSECTION\n2\nBLOCKS\n{blocks}0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{entities}0\nENDSEC\n0\nEOF\n")
}

/// A block of a 10 × 5 rectangle inserted twice, once moved, once turned a quarter and doubled;
/// its layer-0 lines take each INSERT's layer.
#[test]
fn blocks_are_placed_where_they_are_inserted() {
    let block = "0\nBLOCK\n8\n0\n2\nPLATE\n10\n0\n20\n0\n0\nLWPOLYLINE\n8\n0\n90\n4\n70\n1\n10\n0\n20\n0\n10\n10\n20\n0\n10\n10\n20\n5\n10\n0\n20\n5\n0\nENDBLK\n";
    let inserts = "0\nINSERT\n8\nCUT\n2\nPLATE\n10\n100\n20\n50\n0\nINSERT\n8\nENGRAVE\n2\nPLATE\n10\n0\n20\n0\n41\n2\n42\n2\n50\n90\n";
    let shapes = shapes(&dxf(block, inserts));
    assert_eq!(shapes.len(), 2);
    assert_eq!(shapes[0].layer, "CUT");
    let (lo, hi) = crate::geometry::geom::bbox(std::slice::from_ref(&shapes[0].path)).unwrap();
    assert!((lo[0] - 100.0).abs() < 1e-9 && (hi[0] - 110.0).abs() < 1e-9 && (hi[1] - 55.0).abs() < 1e-9);
    assert_eq!(shapes[1].layer, "ENGRAVE");
    let (lo, hi) = crate::geometry::geom::bbox(std::slice::from_ref(&shapes[1].path)).unwrap();
    // Turned a quarter: 20 wide becomes 20 high, going left.
    assert!((lo[0] + 10.0).abs() < 1e-9 && (hi[1] - 20.0).abs() < 1e-9 && hi[0].abs() < 1e-9, "{lo:?} {hi:?}");
}

/// An ellipse 20 across and 10 up, whole; half of one; and a circle drawn seen from below.
#[test]
fn ellipses_and_mirrored_arcs() {
    let e = "0\nELLIPSE\n8\nA\n10\n50\n20\n50\n11\n10\n21\n0\n40\n0.5\n41\n0\n42\n6.283185307179586\n0\nELLIPSE\n8\nA\n10\n0\n20\n0\n11\n10\n21\n0\n40\n0.5\n41\n0\n42\n3.141592653589793\n0\nCIRCLE\n8\nB\n10\n30\n20\n0\n40\n5\n230\n-1\n";
    let shapes = shapes(&dxf("", e));
    assert_eq!(shapes.len(), 3);
    let (lo, hi) = crate::geometry::geom::bbox(std::slice::from_ref(&shapes[0].path)).unwrap();
    assert!(shapes[0].path.closed && (hi[0] - lo[0] - 20.0).abs() < 1e-6 && (hi[1] - lo[1] - 10.0).abs() < 1e-3, "{lo:?} {hi:?}");
    let half = &shapes[1].path;
    assert!(!half.closed && half.pts.iter().all(|p| p[1] >= -1e-9), "the upper half");
    let (lo, _) = crate::geometry::geom::bbox(std::slice::from_ref(&shapes[2].path)).unwrap();
    assert!((lo[0] + 35.0).abs() < 1e-6, "mirrored to x = -30: {lo:?}");
    assert_eq!(shapes[2].layer, "B");
}

fn box_of(shapes: &[Shape]) -> (crate::geometry::geom::P, crate::geometry::geom::P) {
    crate::geometry::geom::bbox(shapes.iter().map(|s| &s.path)).unwrap()
}

/// A drawing with its header's variables and its tables, as they are written.
fn whole(header: &str, tables: &str, blocks: &str, entities: &str) -> String {
    let section = |name: &str, body: &str| format!("0\nSECTION\n2\n{name}\n{body}0\nENDSEC\n");
    [section("HEADER", header), section("TABLES", tables), section("BLOCKS", blocks), section("ENTITIES", entities), "0\nEOF\n".into()]
        .concat()
}

fn line(layer: &str, to: f64) -> String {
    format!("0\nLINE\n8\n{layer}\n10\n0\n20\n0\n11\n{to}\n21\n{to}\n")
}

#[test]
fn the_files_unit_sets_the_size() {
    let file = |unit: &str| whole(&format!("9\n$ACADVER\n1\nAC1015\n9\n$INSUNITS\n70\n{unit}\n"), "", "", &line("0", 10.0));
    let wide = |unit: &str, metric: bool| {
        let d = read(file(unit).as_bytes(), metric).unwrap();
        (box_of(&d.shapes).1[0], d.size_doubt.map(|d| d.said))
    };
    assert_eq!(wide("4", true), (10.0, None));
    let (w, said) = wide("1", true);
    assert!((w - 254.0).abs() < 1e-9 && said.is_some_and(|s| s.contains("inches")));
    assert!((wide("5", true).0 - 100.0).abs() < 1e-9);
    assert!((wide("6", true).0 - 10_000.0).abs() < 1e-9);
    assert!((wide("4", false).0 - 10.0 / 25.4).abs() < 1e-9);
    // With no unit, its numbers are the job's, and that is said.
    let (w, said) = wide("0", true);
    assert!(w == 10.0 && said.is_some_and(|s| s.contains("doesn't say")));
}

#[test]
fn an_old_polyline_keeps_its_first_corner_with_no_place_in_its_header() {
    let vertex = |x: i32, y: i32, flags: i32| format!("0\nVERTEX\n8\n0\n10\n{x}\n20\n{y}\n70\n{flags}\n");
    let poly = |header: &str| {
        let points = [vertex(1, 1, 0), vertex(9, 9, 16), vertex(5, 1, 0), vertex(5, 4, 0)].concat();
        dxf("", &format!("0\nPOLYLINE\n8\n0\n66\n1\n{header}{points}0\nSEQEND\n8\n0\n"))
    };
    for header in ["10\n0\n20\n0\n30\n0\n70\n1\n", "70\n1\n"] {
        let s = shapes(&poly(header));
        // The point that only pulls the curve isn't on it.
        assert_eq!(s[0].path.pts, [[1.0, 1.0], [5.0, 1.0], [5.0, 4.0]], "{header}");
        assert!(s[0].path.closed);
    }
    // A vertex's flags are no closing of the line; and a mesh is no line.
    assert!(!shapes(&dxf("", &format!("0\nPOLYLINE\n8\n0\n{}{}0\nSEQEND\n", vertex(0, 0, 1), vertex(5, 0, 1))))[0].path.closed);
    let mesh = read(poly("70\n64\n").as_bytes(), true).unwrap();
    assert_eq!((mesh.shapes.len(), mesh.left_out.of(LeftOut::Solid)), (0, 1));
}

#[test]
fn what_is_seen_from_below_is_mirrored() {
    // Half an ellipse, its long axis along x: seen from below it goes round the other way.
    let half = "0\nELLIPSE\n8\n0\n10\n0\n20\n0\n11\n10\n21\n0\n40\n0.5\n41\n0\n42\n3.141592653589793\n230\n-1\n";
    let (lo, hi) = box_of(&shapes(&dxf("", half)));
    assert!(hi[1].abs() < 1e-9 && (lo[1] + 5.0).abs() < 1e-2, "{lo:?} {hi:?}");
    let block = format!("0\nBLOCK\n8\n0\n2\nB\n10\n0\n20\n0\n{}0\nENDBLK\n", line("0", 10.0));
    let (lo, hi) = box_of(&shapes(&dxf(&block, "0\nINSERT\n8\n0\n2\nb\n10\n100\n20\n0\n230\n-1\n")));
    assert!((lo[0] + 110.0).abs() < 1e-9 && (hi[0] + 100.0).abs() < 1e-9, "{lo:?} {hi:?}");
}

#[test]
fn wide_circles_stay_round() {
    let s = shapes(&dxf("", "0\nCIRCLE\n8\n0\n10\n0\n20\n0\n40\n700\n0\nARC\n8\n0\n10\n0\n20\n0\n40\n700\n50\n0\n51\n90\n"));
    for shape in &s {
        let off = shape.path.pts.windows(2).map(|w| 700.0 - ((w[0][0] + w[1][0]) / 2.0).hypot((w[0][1] + w[1][1]) / 2.0));
        assert!(off.fold(0.0, f64::max) <= crate::geometry::geom::ARC_SAG_MM * 1.01);
    }
}

#[test]
fn hidden_things_and_the_printed_page_are_left_out_and_counted() {
    let layer = |name: &str, colour: i32, flags: i32| format!("0\nLAYER\n2\n{name}\n70\n{flags}\n62\n{colour}\n");
    let tables =
        ["0\nTABLE\n2\nLAYER\n70\n3\n", &layer("Off", -7, 0), &layer("Frozen", 7, 1), &layer("Shown", 7, 0), "0\nENDTAB\n"].concat();
    let entities = [
        line("Shown", 1.0),
        line("OFF", 1.0),
        line("Frozen", 1.0),
        "0\nLINE\n8\nShown\n60\n1\n10\n0\n20\n0\n11\n5\n21\n5\n".into(),
        "0\nLINE\n8\nShown\n67\n1\n10\n0\n20\n0\n11\n5\n21\n5\n0\nVIEWPORT\n8\n0\n67\n1\n".into(),
    ]
    .concat();
    let d = read(whole("", &tables, "", &entities).as_bytes(), true).unwrap();
    assert_eq!(d.shapes.len(), 1);
    assert_eq!((d.left_out.of(LeftOut::Hidden), d.left_out.of(LeftOut::Paper)), (3, 1));
}

#[test]
fn what_has_no_lines_is_counted_by_kind() {
    let kinds = ["TEXT", "MTEXT", "HATCH", "DIMENSION", "POINT", "3DSOLID", "INSERT", "SOMETHING", "SEQEND"];
    let entities: String = kinds.iter().map(|k| format!("0\n{k}\n8\n0\n2\nNONE\n")).collect();
    let solid = "0\nSOLID\n8\n0\n10\n0\n20\n0\n11\n4\n21\n0\n12\n0\n22\n2\n13\n4\n23\n2\n";
    let d = read(dxf("", &(entities + solid)).as_bytes(), true).unwrap();
    assert_eq!(d.shapes.len(), 1);
    assert_eq!(d.shapes[0].path.pts, [[0.0, 0.0], [4.0, 0.0], [4.0, 2.0], [0.0, 2.0]]);
    use LeftOut::*;
    let of = |k| d.left_out.of(k);
    assert_eq!([of(Text), of(Hatch), of(Dimension), of(Point), of(Solid), of(Missing), of(Other)], [2, 1, 1, 1, 1, 1, 1]);
}

#[test]
fn blocks_of_blocks_without_end_stop() {
    let mut blocks = String::new();
    for k in 0..9 {
        let insert = format!("0\nINSERT\n8\n0\n2\nB{}\n70\n50\n71\n50\n", k + 1);
        blocks += &format!("0\nBLOCK\n2\nB{k}\n{insert}0\nENDBLK\n");
    }
    let d = read(dxf(&blocks, "0\nINSERT\n8\n0\n2\nB0\n").as_bytes(), true).unwrap();
    assert!(d.left_out.of(LeftOut::TooMany) > 0 || d.left_out.of(LeftOut::Missing) > 0);
}

/// A drawing in the binary form, with codes in two bytes (the newer files) or one.
fn binary(wide: bool) -> Vec<u8> {
    let mut out = b"AutoCAD Binary DXF\r\n\x1a\0".to_vec();
    let code = |out: &mut Vec<u8>, c: i16| {
        if wide {
            out.extend(c.to_le_bytes());
        } else {
            out.push(c as u8);
        }
    };
    let text = |out: &mut Vec<u8>, c: i16, t: &str| {
        code(out, c);
        out.extend(t.as_bytes());
        out.push(0);
    };
    for (c, t) in [(0, "SECTION"), (2, "HEADER"), (9, "$INSUNITS")] {
        text(&mut out, c, t);
    }
    code(&mut out, 70);
    out.extend(1i16.to_le_bytes());
    for (c, t) in [(0, "ENDSEC"), (0, "SECTION"), (2, "ENTITIES"), (0, "LINE"), (8, "A")] {
        text(&mut out, c, t);
    }
    for (c, v) in [(10, 0.0f64), (20, 0.0), (11, 2.0), (21, 3.0)] {
        code(&mut out, c);
        out.extend(v.to_le_bytes());
    }
    for t in ["ENDSEC", "EOF"] {
        text(&mut out, 0, t);
    }
    out
}

#[test]
fn binary_files_are_read_and_dwg_files_named() {
    for wide in [true, false] {
        let d = read(&binary(wide), true).unwrap();
        let hi = box_of(&d.shapes).1;
        assert!((hi[0] - 50.8).abs() < 1e-9 && (hi[1] - 76.2).abs() < 1e-9, "{hi:?}");
    }
    assert!(read(b"AC1032\0\0\0", true).unwrap_err().contains("DWG"));
}

#[test]
fn old_line_ends_and_stray_lines_do_not_lose_the_drawing() {
    let text = dxf("", &line("a", 3.0));
    assert_eq!(shapes(&text.replace('\n', "\r")).len(), 1);
    assert_eq!(shapes(&format!("a stray first line\n{text}")).len(), 1);
    // A layer's name in the old Western letters.
    let mut bytes = text.replace("\n8\na\n", "\n8\n~\n").into_bytes();
    bytes.iter_mut().filter(|b| **b == b'~').for_each(|b| *b = 0xE9);
    assert_eq!(read(&bytes, true).unwrap().shapes[0].layer, "é");
}

#[test]
fn how_much_the_size_is_doubted_goes_by_what_the_file_says() {
    use crate::files::import::Weight;
    let weight = |header: &str| read(whole(header, "", "", &line("0", 10.0)).as_bytes(), true).unwrap().size_doubt.map(|d| d.weight);
    assert_eq!(weight(""), Some(Weight::IfOdd));
    assert_eq!(weight("9\n$INSUNITS\n70\n4\n9\n$MEASUREMENT\n70\n1\n"), None);
    assert_eq!(weight("9\n$INSUNITS\n70\n1\n"), Some(Weight::Real));
    // Millimetres, but a drawing in inches.
    assert_eq!(weight("9\n$MEASUREMENT\n70\n0\n9\n$INSUNITS\n70\n4\n"), Some(Weight::Real));
}
