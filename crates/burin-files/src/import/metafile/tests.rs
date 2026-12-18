//! Tests of the metafile reader, on small invented files built here.

use super::*;
use crate::import::LeftOuts;
use burin_geometry::geom::{Path, P};

/// A 16-bit metafile of these records (each its number and its 16-bit values), behind the header
/// giving its box and units in an inch when there is one.
fn wmf(records: &[(u16, Vec<u16>)], boxed: Option<([i16; 4], u16)>) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some((b, per_inch)) = boxed {
        out.extend(0x9AC6_CDD7u32.to_le_bytes());
        out.extend(0u16.to_le_bytes());
        b.iter().for_each(|v| out.extend(v.to_le_bytes()));
        out.extend(per_inch.to_le_bytes());
        out.extend([0; 6]);
    }
    for word in [1u16, 9, 0x0300, 0, 0, 0, 0, 0, 0] {
        out.extend(word.to_le_bytes());
    }
    for (kind, values) in records.iter().chain([&(0u16, Vec::new())]) {
        out.extend((3 + values.len() as u32).to_le_bytes());
        out.extend(kind.to_le_bytes());
        values.iter().for_each(|v| out.extend(v.to_le_bytes()));
    }
    out
}

/// A 16-bit value of a signed number.
fn s(v: i16) -> u16 {
    v as u16
}

/// An enhanced metafile of these records (each its number and its 32-bit values), its device a
/// thousand units of a tenth of a millimetre.
fn emf(records: &[(u32, Vec<u32>)]) -> Vec<u8> {
    let mut header = [0u32; 27];
    header[0] = 1;
    header[1] = 108;
    header[4] = 99;
    header[5] = 99;
    header[8] = 1000;
    header[9] = 1000;
    header[10] = 0x464D_4520;
    header[18] = 1000;
    header[19] = 1000;
    header[20] = 100;
    header[21] = 100;
    header[25] = 100_000;
    header[26] = 100_000;
    let mut out: Vec<u8> = header.iter().flat_map(|w| w.to_le_bytes()).collect();
    for (kind, values) in records.iter().chain([&(14u32, vec![0, 0, 20])]) {
        out.extend(kind.to_le_bytes());
        out.extend((8 + 4 * values.len() as u32).to_le_bytes());
        values.iter().for_each(|v| out.extend(v.to_le_bytes()));
    }
    out
}

/// 32-bit values of signed numbers.
fn w(values: &[i32]) -> Vec<u32> {
    values.iter().map(|v| *v as u32).collect()
}

/// Points of two 16-bit numbers, each pair in one 32-bit value.
fn pairs(pts: &[(i16, i16)]) -> Vec<u32> {
    pts.iter().map(|(x, y)| u32::from(*x as u16) | (u32::from(*y as u16) << 16)).collect()
}

fn read_mm(bytes: &[u8]) -> Layered {
    read(bytes, 25.4).unwrap()
}

fn corners(p: &Path) -> (P, P) {
    burin_geometry::geom::bbox(std::slice::from_ref(p)).unwrap()
}

fn near(a: P, b: P) -> bool {
    (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6
}

#[test]
fn a_rectangle_in_a_window_spread_over_the_box_comes_in_millimetres_the_right_way_up() {
    // An inch by half an inch, the window 200 by 100.
    let records = [(0x020B, vec![0, 0]), (0x020C, vec![100, 200]), (0x041B, vec![100, 200, 0, 0])];
    let d = read_mm(&wmf(&records, Some(([0, 0, 1440, 720], 1440))));
    assert_eq!(d.paths.len(), 1);
    assert!(d.paths[0].closed && d.said.is_empty());
    let (lo, hi) = corners(&d.paths[0]);
    assert!(near(lo, [0.0, -12.7]) && near(hi, [25.4, 0.0]), "{lo:?} {hi:?}");
}

#[test]
fn lines_drawn_with_two_pens_go_on_a_layer_each() {
    let red = vec![0, 1, 0, 0x00FF, 0];
    let blue = vec![0, 1, 0, 0, 0x00FF];
    let records = [
        (0x02FA, red),
        (0x012D, vec![0]),
        (0x0214, vec![0, 0]),
        (0x0213, vec![0, 1440]),
        (0x0213, vec![1440, 1440]),
        (0x02FA, blue),
        (0x012D, vec![1]),
        (0x0325, vec![3, 0, 0, s(-1440), 0, s(-1440), s(-1440)]),
    ];
    let d = read_mm(&wmf(&records, None));
    assert_eq!(d.paths.len(), 2);
    assert_eq!(d.layers, ["Pen colour #FF0000", "Pen colour #0000FF"]);
    assert!(!d.paths[0].closed && d.paths[0].pts.len() == 3);
    // An inch, counted at 1440 dots, and turned up: down the file is down the sheet.
    assert!(near(d.paths[0].pts[2], [25.4, -25.4]), "{:?}", d.paths[0].pts);
    assert_eq!(d.said.len(), 1, "the size is a guess");
}

#[test]
fn ellipses_pies_and_rounded_rectangles_are_closed_and_texts_are_counted() {
    let records = [
        (0x0418, vec![100, 200, 0, 0]),
        (0x081A, vec![0, 0, 50, 200, 100, 200, 0, 0]),
        (0x061C, vec![20, 20, 100, 200, 0, 0]),
        (0x0817, vec![0, 0, 50, 200, 100, 200, 0, 0]),
        (0x0521, vec![2, 0x6968, 0, 0]),
    ];
    let d = read_mm(&wmf(&records, Some(([0, 0, 200, 100], 100))));
    assert_eq!(d.paths.len(), 4);
    assert!(d.paths[..3].iter().all(|p| p.closed) && !d.paths[3].closed);
    let (lo, hi) = corners(&d.paths[0]);
    assert!(near(lo, [0.0, -25.4]) && near(hi, [50.8, 0.0]), "{lo:?} {hi:?}");
    assert_eq!(d.left_out.of(LeftOut::Text), 1);
}

#[test]
fn an_arc_goes_the_other_way_from_the_clock_unless_told() {
    // From the right of the circle to its top, which the device has above.
    let arc = (45, w(&[-100, -100, 100, 100, 100, 0, 0, -100]));
    let d = read_mm(&emf(std::slice::from_ref(&arc)));
    let quarter = &d.paths[0];
    assert!(quarter.pts.iter().all(|p| p[0] > -1e-9 && p[1] > -1e-9), "{:?}", quarter.pts);
    assert!(near(quarter.pts[0], [10.0, 0.0]) && near(quarter.pts[quarter.pts.len() - 1], [0.0, 10.0]));
    let d = read_mm(&emf(&[(57, vec![2]), arc]));
    assert!(d.paths[0].pts.iter().any(|p| p[1] < -9.0), "three quarters, through the bottom");
}

#[test]
fn polygons_and_paths_of_an_enhanced_file_come_in_with_its_window() {
    let records = [
        (17, vec![8]),
        (9, w(&[10, 10])),
        (11, w(&[100, 100])),
        (86, [w(&[0, 0, 0, 0, 4]), pairs(&[(0, 0), (20, 0), (20, 10), (0, 10)])].concat()),
        (59, vec![]),
        (27, w(&[30, 0])),
        (88, [w(&[0, 0, 0, 0, 3]), pairs(&[(30, -10), (40, -10), (40, 0)])].concat()),
        (54, w(&[40, 10])),
        (61, vec![]),
        (60, vec![]),
        (64, vec![]),
        (84, vec![0; 12]),
    ];
    let d = read_mm(&emf(&records));
    assert_eq!(d.paths.len(), 2);
    assert!(d.paths.iter().all(|p| p.closed));
    let (lo, hi) = corners(&d.paths[0]);
    assert!(near(lo, [0.0, -10.0]) && near(hi, [20.0, 0.0]), "{lo:?} {hi:?}");
    let (lo, hi) = corners(&d.paths[1]);
    assert!(near(lo, [30.0, -10.0]) && hi[1] > 7.0, "{lo:?} {hi:?}");
    assert_eq!(d.left_out.of(LeftOut::Text), 1);
}

#[test]
fn a_transform_is_saved_and_brought_back() {
    let double = [2.0f32, 0.0, 0.0, 2.0, 0.0, 0.0].map(f32::to_bits).to_vec();
    let square = (43, w(&[0, 0, 100, 100]));
    let records = [(33, vec![]), (35, double), square.clone(), (34, w(&[-1])), square];
    let d = read_mm(&emf(&records));
    assert_eq!(d.paths.len(), 2);
    assert!(near(corners(&d.paths[0]).1, [20.0, 0.0]) && near(corners(&d.paths[1]).1, [10.0, 0.0]));
}

#[test]
fn records_of_the_newer_form_alone_are_refused_and_a_copy_is_not_counted() {
    let newer = |flags: u32| (70, vec![12, 0x2B46_4D45, 0x4001 | (flags << 16)]);
    assert!(read(&emf(&[newer(0)]), 25.4).is_err());
    let square = (43, w(&[0, 0, 100, 100]));
    assert_eq!(read_mm(&emf(&[newer(1), square.clone()])).left_out, LeftOuts::default());
    assert_eq!(read_mm(&emf(&[newer(0), square])).left_out.of(LeftOut::Other), 1);
}

#[test]
fn a_pen_that_draws_nothing_leaves_outlines_out_but_fills_in_the_brush_colour() {
    let records = [
        (37, vec![0x8000_0008]),
        (4, [w(&[0, 0, 0, 0, 2]), w(&[0, 0, 10, 10])].concat()),
        (39, vec![1, 0, 0x0000_FF00]),
        (37, vec![1]),
        (43, w(&[0, 0, 100, 100])),
    ];
    let d = read_mm(&emf(&records));
    assert_eq!(d.paths.len(), 1);
    assert_eq!(d.left_out.of(LeftOut::Hidden), 1);
}

#[test]
fn what_is_no_metafile_is_refused() {
    assert!(read(b"not a drawing at all", 25.4).is_err());
    assert!(read(&[], 25.4).is_err());
}

#[test]
fn a_path_gathered_and_never_drawn_stops_at_the_point_limit() {
    // A path begun, then rounded rectangles so wide that each is 16,000 points, never drawn: the
    // points are counted as they are gathered, not only when the path is drawn.
    let huge = (44, w(&[-2_000_000_000, -2_000_000_000, 2_000_000_000, 2_000_000_000, 2_000_000_000, 2_000_000_000]));
    let records: Vec<(u32, Vec<u32>)> = std::iter::once((59, vec![])).chain(std::iter::repeat_n(huge, 400)).collect();
    let started = std::time::Instant::now();
    let d = read_mm(&emf(&records));
    assert!(d.paths.is_empty());
    assert!(d.left_out.of(LeftOut::TooMany) > 0, "{:?}", d.left_out);
    assert!(started.elapsed().as_secs() < 10);
}

#[test]
fn a_record_of_endless_curves_stops_at_the_point_limit() {
    // One record of 10,000 curves of 400 steps each: made only while there is room for them.
    let corner = [-2_000_000_000, 2_000_000_000];
    let mut values = w(&[0, 0, 0, 0, 1 + 3 * 10_000, 0, 0]);
    for k in 0..30_000 {
        values.extend(w(&[corner[k % 2], corner[(k + 1) % 2]]));
    }
    let d = read_mm(&emf(&[(2, values)]));
    let points: usize = d.paths.iter().map(|p| p.pts.len()).sum();
    assert!(points <= 1_000_000, "{points}");
    assert!(d.left_out.of(LeftOut::TooMany) > 0, "{:?}", d.left_out);
}
