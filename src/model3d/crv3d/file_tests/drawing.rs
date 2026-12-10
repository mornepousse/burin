//! Tests of reading the material, the drawing and the document's own data.

use super::text_bytes;
use crate::model3d::crv3d::document::{read_guides, read_look, read_snap_grid, SavedGrid};
use crate::model3d::crv3d::outline::{bezier_steps, tabs_after};
use crate::model3d::crv3d::read;
use crate::model3d::crv3d::samples::*;

/// A version 8 material with its Z zero on top, its job type and its flip.
fn material_with_sides(min: [f64; 3], max: [f64; 3], datum: u32, job_type: u32, flip: u32) -> Vec<u8> {
    let mut m = material(min, max, datum);
    for v in [0u32, job_type, flip, 0] {
        m.extend_from_slice(&v.to_le_bytes());
    }
    m
}

#[test]
fn the_sides_and_the_flip_are_read() {
    let p = read(&compound(&material_with_sides([0.0, 0.0, -3.0], [10.0, 10.0, 0.0], 0, 1, 1), &sample())).unwrap();
    assert_eq!((p.job_type, p.side_flip), (1, 1));
    // Older layouts have neither: one side.
    let p = read(&compound(&material([0.0, 0.0, -3.0], [10.0, 10.0, 0.0], 0), &sample())).unwrap();
    assert_eq!((p.job_type, p.side_flip), (0, 0));
}

/// A V-bit's record has its kind (3) and the cone's height where an end mill has 1 and 0: it
/// is read, and its angle comes from the radius and the height (bytes from a saved job).
/// The tabs kept after a shape's outline, as the person's tab job has them: each on a piece of
/// the outline, part way along it.
#[test]
fn tabs_put_on_a_shape_are_read_as_points_on_its_outline() {
    let square = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
    let spans = vec![(0, 1), (1, 2), (2, 3), (3, 4)];
    let mut d = vec![0u8; 16];
    d.extend([0xFF, 0xFF, 0xFF, 0xFF, 0, 0]);
    d.extend(2u32.to_le_bytes());
    let tab = |d: &mut Vec<u8>, first: bool, span: u32, t: f64| {
        if first {
            d.extend([0xFF, 0xFF, 1, 0, 13, 0]);
            d.extend(b"vcToolpathTab");
        } else {
            d.extend([0x15, 0x80]);
        }
        d.extend(1u32.to_le_bytes());
        d.extend(span.to_le_bytes());
        d.extend(t.to_le_bytes());
        d.extend(1u32.to_le_bytes());
    };
    tab(&mut d, true, 0, 0.5);
    tab(&mut d, false, 3, 0.25);
    let tabs = tabs_after(&d, 0, &square, &spans, true);
    assert_eq!(tabs, vec![[5.0, 0.0], [0.0, 7.5]], "the last piece runs back to the first point");
    // Anything else after the outline: no tabs.
    assert!(tabs_after(&[0u8; 40], 0, &square, &spans, true).is_empty());
    // A version that isn't read either.
    let mut newer = d.clone();
    let last = newer.len() - 4;
    newer[last..].copy_from_slice(&2u32.to_le_bytes());
    assert!(tabs_after(&newer, 0, &square, &spans, true).is_empty());
}

/// A long, gentle cubic (110 mm, bowing 2 mm) is drawn in steps that stay within
/// `geom::ARC_SAG_MM` of it.
#[test]
fn a_long_gentle_curve_is_drawn_close_to_it() {
    let (a, c1, c2, b) = ([0.0, 0.0], [36.0, 2.6], [74.0, 2.6], [110.0, 0.0]);
    let n = bezier_steps(a, c1, c2, b, crate::geom::ARC_SAG_MM);
    let at = |t: f64| {
        let u = 1.0 - t;
        [
            u * u * u * a[0] + 3.0 * u * u * t * c1[0] + 3.0 * u * t * t * c2[0] + t * t * t * b[0],
            u * u * u * a[1] + 3.0 * u * u * t * c1[1] + 3.0 * u * t * t * c2[1] + t * t * t * b[1],
        ]
    };
    let mut worst = 0f64;
    for i in 0..n {
        let (p, q) = (at(i as f64 / n as f64), at((i + 1) as f64 / n as f64));
        for k in 1..10 {
            let m = at((i as f64 + k as f64 / 10.0) / n as f64);
            worst = worst.max(crate::geom::dist2_seg(m, p, q).sqrt());
        }
    }
    assert!(worst <= crate::geom::ARC_SAG_MM + crate::geom::NEAR, "{n} steps stray {worst:.4}");
}

fn sample_file() -> Vec<u8> {
    compound(&material([0.0, -200.0, -13.0], [300.0, 0.0, 0.0], 3), &sample())
}

#[test]
fn the_material_and_where_its_origin_is_are_read() {
    let p = read(&sample_file()).unwrap();
    assert_eq!(p.min, [0.0, -200.0, -13.0]);
    assert_eq!(p.max, [300.0, 0.0, 0.0]);
    assert_eq!(p.datum, 3);
}

#[test]
fn shapes_come_in_with_their_kind_and_size() {
    let p = read(&sample_file()).unwrap();
    assert_eq!(p.shapes.len(), 3, "the preview's outline is left out");
    let rect = &p.shapes[0].1;
    assert!(rect.closed);
    assert_eq!(rect.pts.len(), 4);
    assert_eq!(rect.pts[0], [10.0, -10.0]);
    // Positive bulge turns anticlockwise, so this is a true circle around (50, -25).
    let circle = &p.shapes[1].1;
    assert!(circle.closed);
    let (c, r) = crate::geom::as_circle(circle).expect("seen as a circle");
    assert!((c[0] - 50.0).abs() < crate::geom::NEAR && (c[1] + 25.0).abs() < crate::geom::NEAR, "{c:?}");
    assert!((r - 10.0).abs() < crate::geom::NEAR, "{r}");
    for q in &circle.pts {
        assert!(((q[0] - 50.0).hypot(q[1] + 25.0) - 10.0).abs() < crate::geom::NEAR, "{q:?}");
    }
    let open = &p.shapes[2].1;
    assert!(!open.closed);
    assert_eq!(open.pts[0], [120.0, -10.0]);
    assert_eq!(*open.pts.last().unwrap(), [150.0, -10.0]);
    // A Bezier with these controls dips three quarters of the way to them.
    let low = open.pts.iter().map(|q| q[1]).fold(f64::MAX, f64::min);
    assert!((low + 25.0).abs() < 0.1, "{low}");
}

#[test]
fn layers_keep_their_names_and_colours_and_empty_ones_stay_behind() {
    let p = read(&sample_file()).unwrap();
    let names: Vec<&str> = p.layers.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["per\u{e7}age", "courbes"]);
    assert_eq!(p.layers[0].color, [255, 0, 0]);
    assert_eq!(p.layers[1].color, [0, 0, 255]);
    assert_eq!(p.shapes.iter().map(|s| s.0).collect::<Vec<_>>(), [0, 0, 1]);
}

#[test]
fn older_files_with_named_pieces_are_read_too() {
    // Version 4: each piece begins with its class, new the first time and a reference after.
    let mut v = layer(&[5u8; 16], "Couche 1", [0, 0, 0]);
    v.extend_from_slice(&[0u8; 24]);
    v.extend_from_slice(&2u32.to_le_bytes());
    v.extend_from_slice(&0xFFFFu16.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&9u16.to_le_bytes());
    v.extend_from_slice(b"vdContour");
    v.extend_from_slice(&4u32.to_le_bytes());
    v.extend_from_slice(&u32::MAX.to_le_bytes());
    v.extend_from_slice(&0.001f64.to_le_bytes());
    v.push(0);
    v.extend_from_slice(&0f64.to_le_bytes());
    v.push(0);
    v.extend_from_slice(&3u32.to_le_bytes());
    for (i, (a, b)) in [([0.0, 0.0], [4.0, 0.0]), ([4.0, 0.0], [4.0, 3.0]), ([4.0, 3.0], [0.0, 0.0])].into_iter().enumerate() {
        if i == 0 {
            v.extend_from_slice(&0xFFFFu16.to_le_bytes());
            v.extend_from_slice(&1u16.to_le_bytes());
            v.extend_from_slice(&10u16.to_le_bytes());
            v.extend_from_slice(b"vdLineSpan");
        } else {
            v.extend_from_slice(&0x8008u16.to_le_bytes());
        }
        v.extend_from_slice(&line(a, b)[1..]);
    }
    let p = read(&compound(&material([0.0, 0.0, -3.0], [10.0, 10.0, 0.0], 0), &v)).unwrap();
    assert_eq!(p.shapes.len(), 1);
    assert!(p.shapes[0].1.closed);
    assert_eq!(p.shapes[0].1.pts.len(), 3);
}

#[test]
fn damaged_and_foreign_files_are_explained_not_crashed_on() {
    assert!(read(b"not a project").unwrap_err().contains("not a project file"));
    assert!(read(&[]).is_err());
    let good = sample_file();
    // Cut short anywhere, it either reads what it can or explains.
    for keep in [100, 511, 600, 1024, 1536, 2048, good.len() - 300] {
        let _ = read(&good[..keep]);
    }
    // Scrambled bytes in the vectors stop that shape, without a panic.
    let mut bad = sample();
    for b in bad.iter_mut().skip(200).step_by(7) {
        *b = 0xFF;
    }
    let _ = read(&compound(&material([0.0, 0.0, -3.0], [10.0, 10.0, 0.0], 0), &bad));
    // A material with no size is refused.
    assert!(read(&compound(&material([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], 0), &sample())).unwrap_err().contains("material"));
}

#[test]
fn a_circle_going_the_other_way_is_still_a_circle() {
    let k = -std::f64::consts::FRAC_PI_8.tan();
    let mark = [7u8; 16];
    let mut v = layer(&mark, "a", [0, 0, 0]);
    v.extend(shape(
        &mark,
        &[
            arc([10.0, 0.0], [0.0, -10.0], k),
            arc([0.0, -10.0], [-10.0, 0.0], k),
            arc([-10.0, 0.0], [0.0, 10.0], k),
            arc([0.0, 10.0], [10.0, 0.0], k),
        ],
    ));
    let p = read(&compound(&material([-20.0, -20.0, -1.0], [20.0, 20.0, 0.0], 4), &v)).unwrap();
    let (c, r) = crate::geom::as_circle(&p.shapes[0].1).unwrap();
    assert!(c[0].abs() < crate::geom::NEAR && c[1].abs() < crate::geom::NEAR && (r - 10.0).abs() < crate::geom::NEAR);
}

#[test]
fn guide_lines_are_read_as_the_file_has_them() {
    // From a user's own file: four guides, three up and down and one across.
    let hex = "766347756964654c696e654d616e61676572010000000104000000ffff01000b00766347756964654c696e65020000000000000000001040b22727e426a659400000000000000000000000000000f03f0000000000805640010000000000ff008034002e336600f3fff91fc01e0680020000000000000000001c400000000000001240000000000000f03f00000000000000000000000000000000020000000000ff008034002e336600f3fff91fc01e0680020000000000000000406d408c81421d521b4c400000000000000000000000000000f03f000000000080564001000000006964594900002e3366004f00310cc16706800200000000000000008047c0e196e18a401a57400000000000000000000000000000f03f000000000080564001000000006964594900002e3366004f00310cc167ffff01000a007663536e617047726964";
    let d: Vec<u8> = (0..hex.len()).step_by(2).map(|k| u8::from_str_radix(&hex[k..k + 2], 16).unwrap()).collect();
    let (shown, guides) = read_guides(&d);
    assert!(shown);
    assert_eq!(guides.len(), 4);
    assert_eq!((guides[0].kind, guides[0].point[0], guides[0].angle), (1, 4.0, 90.0));
    assert_eq!((guides[1].kind, guides[1].point[1], guides[1].direction), (2, 4.5, [1.0, 0.0]));
    assert_eq!((guides[2].kind, guides[2].point[0]), (1, 234.0));
    assert_eq!((guides[3].kind, guides[3].point[0]), (1, -47.0));
    // The snap grid after them, as in the user's files: hidden, not snapping, 5 apart.
    let grid = [b"vcSnapGrid".as_slice(), &[1, 0, 0, 0, 0, 0], &5.0f64.to_le_bytes(), &[1, 0, 0, 0]].concat();
    assert_eq!(read_snap_grid(&grid), Some(SavedGrid { visible: false, snap: false, spacing: 5.0 }));
}

#[test]
fn the_models_look_is_read_after_its_level() {
    let mut d = b"VectricModelManager".to_vec();
    d.extend(text_bytes("bb32689a-d12f-4c8e-a88d-75f5a73511d3"));
    d.extend(text_bytes("Niveau 1"));
    d.extend_from_slice(&[1, 0, 0, 0]);
    d.extend(text_bytes("   Canadian Maple"));
    assert_eq!(read_look(&d).as_deref(), Some("Canadian Maple"));
    let mut bare = text_bytes("Niveau 1");
    bare.extend(text_bytes("Niveau 1"));
    assert_eq!(read_look(&bare), None);
}
