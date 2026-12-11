//! Tests of bringing pictures and models in as 3D shapes.

use super::picture_heights::{inverted, picture_heights, smoothed};
use super::reading::parse_stl;
use super::top_view::top_view;
use super::*;
use crate::model3d::mesh::{ModelFile, Triangle, Up};
use crate::model3d::relief::{compose, Combine, Component, Profile};
use crate::project::pictures::Image;
use crate::project::{Doc, Units};
use crate::ui::ui_tests::new_job as app;
use std::sync::Arc;

/// A square pyramid: base 10 by 10 at z = 0, top at z = 5.
fn pyramid() -> Vec<Triangle> {
    let (a, b, c, d) = ([0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0], [0.0, 10.0, 0.0]);
    let tip = [5.0, 5.0, 5.0];
    vec![[a, b, tip], [b, c, tip], [c, d, tip], [d, a, tip], [a, c, b], [a, d, c]]
}

fn binary(tris: &[Triangle]) -> Vec<u8> {
    let mut out = vec![0u8; 80];
    out.extend_from_slice(&(tris.len() as u32).to_le_bytes());
    for t in tris {
        out.extend_from_slice(&[0u8; 12]);
        for p in t {
            for v in p {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        out.extend_from_slice(&[0u8; 2]);
    }
    out
}

fn ascii(tris: &[Triangle]) -> String {
    let mut s = String::from("solid demo\n");
    for t in tris {
        s += " facet normal 0 0 1\n  outer loop\n";
        for p in t {
            s += &format!("   vertex {} {} {}\n", p[0], p[1], p[2]);
        }
        s += "  endloop\n endfacet\n";
    }
    s + "endsolid demo\n"
}

#[test]
fn both_stl_forms_read_the_same_triangles() {
    let bin = parse_stl(&binary(&pyramid())).unwrap();
    let txt = parse_stl(ascii(&pyramid()).as_bytes()).unwrap();
    assert_eq!(bin.len(), 6);
    assert_eq!(bin, txt);
    assert!(parse_stl(b"nothing useful here").unwrap_err().contains("no 3D surface"));
}

#[test]
fn a_pyramid_seen_from_above_peaks_in_the_middle() {
    let v = top_view(&pyramid(), 100).unwrap();
    assert_eq!((v.w, v.h), (100, 100));
    assert_eq!(v.size, [10.0, 10.0, 5.0]);
    let at = |x: usize, y: usize| v.heights[y * v.w + x] as f64 / 65535.0;
    assert!(at(50, 50) > 0.97, "{}", at(50, 50));
    assert!(at(25, 50) > 0.45 && at(25, 50) < 0.55, "halfway up: {}", at(25, 50));
    assert!(at(1, 1) < 0.06, "{}", at(1, 1));
    assert!(v.heights.iter().all(|h| *h > 0), "no pinholes between the triangles");
}

#[test]
fn parts_the_model_does_not_cover_stay_empty() {
    // One triangle covers only half of its box.
    let v = top_view(&[[[0.0, 0.0, 0.0], [10.0, 0.0, 1.0], [0.0, 10.0, 2.0]]], 50).unwrap();
    assert_eq!(v.heights[v.w * v.h - 1], 0);
    assert!(v.heights[0] > 0);
}

#[test]
fn a_model_with_no_width_is_explained() {
    let wall = [[[0.0, 0.0, 0.0], [0.0, 10.0, 0.0], [0.0, 0.0, 5.0]]];
    assert!(top_view(&wall, 50).unwrap_err().contains("no width"));
}

#[test]
fn broken_numbers_in_a_model_do_not_spoil_it() {
    let mut tris = pyramid();
    tris.push([[f32::NAN, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    assert_eq!(top_view(&tris, 20).unwrap().size, [10.0, 10.0, 5.0]);
}

#[test]
fn a_picture_keeps_top_at_the_top_and_light_high() {
    // Two rows: white on top, black underneath.
    let img = Image { w: 1, h: 2, rgba: Arc::new(vec![255, 255, 255, 255, 0, 0, 0, 255]) };
    let (w, h, heights) = picture_heights(&img, 100);
    assert_eq!((w, h), (1, 2));
    assert!(heights[0] < 10, "row 0 of the result is the bottom of the picture");
    assert!(heights[1] > 65000);
    let flipped = inverted(&heights);
    assert!(flipped[0] > 65000 && flipped[1] < 10);
}

#[test]
fn large_pictures_are_reduced() {
    let img = Image { w: 3000, h: 1500, rgba: Arc::new(vec![128; 3000 * 1500 * 4]) };
    let (w, h, heights) = picture_heights(&img, 800);
    assert!(w <= 800 && h <= 800 && heights.len() == w * h, "{w} {h}");
}

#[test]
fn smoothing_softens_steps_and_leaves_empty_cells_alone() {
    let heights = vec![1000, 1000, 0, 3000, 3000, 0];
    let soft = smoothed(&heights, 3, 2, 1);
    assert!(soft[0] > 1000 && soft[0] < 3000, "{soft:?}");
    assert_eq!(soft[2], 0);
    assert_eq!(smoothed(&heights, 3, 2, 0), heights);
}

#[test]
fn a_model_lands_on_the_job_with_its_proportions_and_undo_removes_it() {
    let mut a = app();
    a.work.doc.job.thickness = 10.0;
    a.open_model_bytes("demo.stl".into(), &binary(&pyramid())).unwrap();
    let LeftForm::Relief(f) = a.drawing.in_hand.form.clone() else { panic!("the form is open") };
    assert!((f.width - 10.0).abs() < 1e-9, "fills the 10 wide job");
    assert!((f.height - 5.0).abs() < 1e-9, "true proportions: {}", f.height);
    a.apply_relief(&f);
    assert!(matches!(a.drawing.in_hand.form, LeftForm::None));
    assert!(a.layout.view3d);
    assert_eq!(a.work.doc.components.len(), 1);
    let j = &a.work.doc.job;
    let grid = compose(&a.work.doc.components, j.width, j.height, 40_000).unwrap();
    assert!((grid.sample(5.0, 5.0) - 5.0).abs() < 0.1, "peak {}", grid.sample(5.0, 5.0));
    assert!((grid.sample(2.5, 5.0) - 2.5).abs() < 0.1, "slope {}", grid.sample(2.5, 5.0));
    a.do_undo();
    assert!(a.work.doc.components.is_empty());
}

/// Two pyramids, the second half as big, standing higher and apart.
fn two_pyramids() -> Vec<Triangle> {
    let small = pyramid().into_iter().map(|t| t.map(|p| [p[0] / 2.0 + 20.0, p[1] / 2.0, p[2] / 2.0 + 1.0]));
    pyramid().into_iter().chain(small).collect()
}

#[test]
fn a_models_pieces_become_3d_shapes_of_their_own() {
    let mut a = app();
    a.work.doc.job.thickness = 10.0;
    a.open_model_bytes("demo.stl".into(), &binary(&two_pyramids())).unwrap();
    let LeftForm::Relief(mut f) = a.drawing.in_hand.form.clone() else { panic!("the form is open") };
    assert_eq!(f.pieces.len(), 2);
    f.apart = true;
    // 25 wide on a job of 10: everything at 0.4.
    a.apply_relief(&f);
    assert_eq!(a.work.doc.components.len(), 2);
    let (big, small) = (&a.work.doc.components[0], &a.work.doc.components[1]);
    assert!((big.height - 2.0).abs() < 1e-6 && (small.height - 1.0).abs() < 1e-6);
    assert!((small.base - 0.4).abs() < 1e-6, "{}", small.base);
    let (m, n) = (big.surface.as_ref().unwrap(), small.surface.as_ref().unwrap());
    assert!((n.at[0] - m.at[0] - 8.0).abs() < 1e-6 && (n.width - 2.0).abs() < 0.02);
    a.do_undo();
    assert!(a.work.doc.components.is_empty(), "one step of undo");
    // Only the second one, its front up.
    f.apart = false;
    (f.file.piece, f.file.up) = (Some(1), Up::Front);
    f.lay_again(&a.work.doc.job.clone()).unwrap();
    assert!((f.file.size[0] - 5.0).abs() < 1e-5 && (f.file.size[1] - 2.5).abs() < 1e-5, "{:?}", f.file.size);
}

#[test]
fn a_models_file_is_read_again_the_same_way() {
    let mut a = app();
    a.work.doc.job.thickness = 10.0;
    let file = std::env::temp_dir().join(format!("burin-again-{}.stl", std::process::id()));
    std::fs::write(&file, binary(&pyramid())).unwrap();
    a.open_model_file(&file).unwrap();
    let LeftForm::Relief(mut f) = a.drawing.in_hand.form.clone() else { panic!("the form is open") };
    f.file.up = Up::Front;
    f.lay_again(&a.work.doc.job.clone()).unwrap();
    (f.width, f.at) = (4.0, [1.0, 1.0]);
    f.height = 4.0;
    a.apply_relief(&f);
    // Twice as big in its file: twice as big here, about the same middle, still its front up.
    let bigger: Vec<Triangle> = pyramid().into_iter().map(|t| t.map(|p| p.map(|v| v * 2.0))).collect();
    std::fs::write(&file, binary(&bigger)).unwrap();
    a.read_model_again(0);
    let c = &a.work.doc.components[0];
    let map = c.surface.as_ref().unwrap();
    assert!((map.width - 8.0).abs() < 1e-6 && (c.height - 8.0).abs() < 1e-6);
    assert!((map.at[0] + 4.0 - 3.0).abs() < 1e-6);
    assert_eq!(c.file.as_ref().unwrap().up, Up::Front);
    // Brought in once more, the form starts with the same.
    a.open_model_file(&file).unwrap();
    let LeftForm::Relief(f) = a.drawing.in_hand.form.clone() else { panic!("the form is open") };
    assert!(f.file.up == Up::Front && (f.width - 8.0).abs() < 1e-6 && (f.height - 8.0).abs() < 1e-6);
    // Once its heights are worked on, it isn't the file's any more.
    a.work.selection.component = Some(0);
    a.bake_component();
    assert!(a.work.doc.components[0].file.is_none());
    std::fs::remove_file(&file).unwrap();
    a.work.doc.components[0].file = Some(Box::new(ModelFile { file: file.display().to_string(), ..Default::default() }));
    a.read_model_again(0);
    assert!(a.work.notices.message.take().is_some_and(|m| m.contains("Could not read")));
}

#[test]
fn a_model_taller_than_the_material_starts_at_the_material_thickness() {
    let mut a = app();
    a.open_model_bytes("demo.stl".into(), &binary(&pyramid())).unwrap();
    let LeftForm::Relief(f) = a.drawing.in_hand.form.clone() else { panic!("the form is open") };
    assert!((f.height - a.work.doc.job.thickness).abs() < 1e-9);
    assert!((f.true_ratio.unwrap() * f.width - 5.0).abs() < 1e-9);
}

#[test]
fn placing_a_picture_puts_its_height_where_it_was_asked() {
    let mut a = app();
    let img = Image { w: 2, h: 2, rgba: Arc::new(vec![255; 16]) };
    a.open_relief_picture("white".into(), &img);
    let LeftForm::Relief(mut f) = a.drawing.in_hand.form.clone() else { panic!("the form is open") };
    f.at = [2.0, 3.0];
    f.width = 2.0;
    f.height = 0.4;
    f.smooth = 0;
    a.apply_relief(&f);
    let j = &a.work.doc.job;
    let grid = compose(&a.work.doc.components, j.width, j.height, 90_000).unwrap();
    assert!((grid.sample(3.0, 4.0) - 0.4).abs() < 0.01, "inside: {}", grid.sample(3.0, 4.0));
    assert_eq!(grid.sample(6.0, 8.0), 0.0, "nothing outside");
    assert_eq!(grid.sample(1.5, 4.0), 0.0);
}

#[test]
fn imported_reliefs_survive_saving_and_units() {
    let mut a = app();
    let img = Image { w: 2, h: 2, rgba: Arc::new(vec![200; 16]) };
    a.open_relief_picture("grey".into(), &img);
    let LeftForm::Relief(f) = a.drawing.in_hand.form.clone() else { panic!("the form is open") };
    a.apply_relief(&f);
    let text = serde_json::to_string(&a.work.doc).unwrap();
    let back: Doc = serde_json::from_str(&text).unwrap();
    let s = back.components[0].surface.as_ref().unwrap();
    assert_eq!((s.w, s.h), (f.w, f.h));
    let mut mm = back.clone();
    mm.set_units(Units::Mm);
    let s = mm.components[0].surface.as_ref().unwrap();
    assert!((s.width - f.width * 25.4).abs() < 1e-6);
}

#[test]
fn older_projects_without_reliefs_still_open() {
    let mut a = app();
    a.work.doc.components.push(Component {
        name: "old".into(),
        paths: Vec::new(),
        profile: Profile::Flat,
        height: 1.0,
        base: 0.0,
        combine: Combine::Add,
        visible: true,
        surface: None,
        whole: false,
        ..Default::default()
    });
    let text = serde_json::to_string(&a.work.doc).unwrap();
    assert!(!text.contains("surface"), "nothing extra is written for ordinary shapes");
    let back: Doc = serde_json::from_str(&text).unwrap();
    assert!(back.components[0].surface.is_none());
}
