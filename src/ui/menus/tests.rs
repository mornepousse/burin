//! Tests of the menus' own commands: the next file number, the selections, the exports.

use crate::export::{grey_picture, stl_bytes};
use crate::geom::{self, rect, Path};
use crate::project::{Layer, Prim, Units};
use crate::ui::app::*;
use crate::ui::drawing::types::Edge;
use crate::ui::files::file_actions::incremented;
use std::path::Path as FilePath;

fn app_with(paths: Vec<Vec<Path>>) -> App {
    let mut a = App::for_tests();
    a.new_file();
    a.drawing.in_hand.form = LeftForm::None;
    for p in paths {
        a.work.doc.add_vector(p, Prim::Free);
    }
    a
}

#[test]
fn the_next_number_follows_a_hyphen_an_underscore_or_a_space() {
    let name = |p: &str| incremented(FilePath::new(p)).unwrap().to_string_lossy().into_owned();
    assert_eq!(name("/nowhere/plate_1.burin"), "/nowhere/plate_2.burin");
    assert_eq!(name("/nowhere/plate-9.burin"), "/nowhere/plate-10.burin");
    assert_eq!(name("/nowhere/plate 3.burin"), "/nowhere/plate 4.burin");
    assert_eq!(name("/nowhere/plate_007.burin"), "/nowhere/plate_8.burin", "no zeros are kept");
    assert_eq!(name("/nowhere/plate.burin"), "/nowhere/plate_1.burin");
    assert_eq!(name("/nowhere/plate2.burin"), "/nowhere/plate2_1.burin");
    assert_eq!(name("/nowhere/_3.burin"), "/nowhere/_3_1.burin", "there has to be a name before it");
}

#[test]
fn taken_numbers_are_passed_over_a_hundred_times_at_most() {
    let folder = std::env::temp_dir().join(format!("burin-increment-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    for n in 2..=102 {
        crate::platform::write(folder.join(format!("plate_{n}.burin")), "taken").unwrap();
    }
    assert_eq!(incremented(&folder.join("plate_1.burin")), None);
    std::fs::remove_file(folder.join("plate_102.burin")).unwrap();
    assert_eq!(incremented(&folder.join("plate_1.burin")).unwrap().file_name().unwrap(), "plate_102.burin");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn duplicates_are_within_the_tolerance_of_a_twentieth_of_a_millimetre() {
    let square = |x: f64| vec![Path::closed(rect([5.0 + x, 5.0], 2.0, 2.0, 0.0))];
    let mut a = app_with(vec![square(0.0)]);
    a.work.doc.job.units = Units::Mm;
    a.select_duplicates();
    assert!(a.work.selection.shapes.is_empty());
    assert_eq!(a.work.notices.status, "No duplicate vectors in design");
    let close = a.work.doc.add_vector(square(0.03), Prim::Free);
    let far = a.work.doc.add_vector(square(0.2), Prim::Free);
    a.select_duplicates();
    assert_eq!(a.work.selection.shapes, [close]);
    assert!(!a.work.selection.shapes.contains(&far));
    // In inches the same distance is much wider than the tolerance.
    a.work.doc.job.units = Units::Inches;
    a.select_duplicates();
    assert!(a.work.selection.shapes.is_empty());
    // The same square, started from another corner, isn't taken for one.
    a.work.doc.job.units = Units::Mm;
    let mut turned = square(0.0);
    turned[0].pts.rotate_left(1);
    a.work.doc.add_vector(turned, Prim::Free);
    a.select_duplicates();
    assert_eq!(a.work.selection.shapes, [close]);
    // Nor are locked layers looked at.
    a.work.doc.layers[0].locked = true;
    a.select_duplicates();
    assert!(a.work.selection.shapes.is_empty());
}

#[test]
fn with_shift_the_others_move_as_one_block() {
    let square = |x: f64, y: f64| vec![Path::closed(rect([x, y], 2.0, 2.0, 0.0))];
    let mut a = app_with(vec![square(1.0, 2.0), square(1.0, 6.0), square(8.0, 4.0)]);
    // The others' sides: one at 0 to 2, the other at 2 to 4 after this move.
    let ids: Vec<u64> = a.work.doc.vectors.iter().map(|v| v.id()).collect();
    a.work.doc.vectors.translate(&[ids[1]], 2.0, 0.0);
    a.work.selection.shapes = ids.clone();
    a.align_to_last_edge_as(Edge::Right, false, true);
    let left = |a: &App, i: usize| geom::bbox(&a.work.doc.vectors[i].paths).unwrap().0[0];
    assert!((left(&a, 0) - 9.0).abs() < 1e-9, "the block's left side reaches the target's right side");
    assert!((left(&a, 1) - 11.0).abs() < 1e-9, "and they keep their places in it");
    let mut b = app_with(vec![square(1.0, 2.0), square(3.0, 6.0), square(8.0, 4.0)]);
    b.work.selection.shapes = b.work.doc.vectors.iter().map(|v| v.id()).collect();
    b.align_to_last_edge_as(Edge::Right, false, false);
    assert!((left(&b, 0) - 9.0).abs() < 1e-9 && (left(&b, 1) - 9.0).abs() < 1e-9, "each on its own");
}

#[test]
fn selections_of_the_edit_menu() {
    let square = || vec![Path::closed(rect([1.0, 1.0], 2.0, 2.0, 0.0))];
    let mut a = app_with(vec![square(), square(), vec![Path::open(vec![[0.0, 0.0], [1.0, 1.0]])]]);
    let ids: Vec<u64> = a.work.doc.vectors.iter().map(|v| v.id()).collect();
    a.select_open();
    assert_eq!(a.work.selection.shapes, [ids[2]]);
    a.select_duplicates();
    assert_eq!(a.work.selection.shapes, [ids[1]], "the first copy stays out");
    a.select_on_active_layer(false);
    assert_eq!(a.work.selection.shapes.len(), 3);
    // With Shift, what's on another layer stays selected.
    a.work.doc.layers.push(Layer::named("Other"));
    a.work.doc.active_layer = 1;
    let other = a.work.doc.add_vector(square(), Prim::Free);
    a.select_on_active_layer(true);
    assert_eq!(a.work.selection.shapes.len(), 4);
    a.select_on_active_layer(false);
    assert_eq!(a.work.selection.shapes, [other]);
    // A hidden or locked layer gives nothing, and says so for open lines.
    a.work.doc.layers[0].locked = true;
    a.select_open();
    assert!(a.work.selection.shapes.is_empty());
    assert_eq!(a.work.notices.status, "No open vectors in design");
    a.work.doc.layers[0].locked = false;
    a.work.doc.layers[1].visible = false;
    a.work.selection.shapes = vec![ids[0]];
    a.select_on_active_layer(false);
    assert!(a.work.selection.shapes.is_empty());
}

#[test]
fn select_all_leaves_out_hidden_and_locked_layers() {
    let square = || vec![Path::closed(rect([1.0, 1.0], 2.0, 2.0, 0.0))];
    let mut a = app_with(vec![square()]);
    let first = a.work.doc.vectors[0].id();
    a.work.doc.layers.push(Layer::named("Locked"));
    a.work.doc.layers.push(Layer::named("Hidden"));
    a.work.doc.active_layer = 1;
    a.work.doc.add_vector(square(), Prim::Free);
    a.work.doc.active_layer = 2;
    a.work.doc.add_vector(square(), Prim::Free);
    a.work.doc.layers[1].locked = true;
    a.work.doc.layers[2].visible = false;
    a.work.select_all();
    assert_eq!(a.work.selection.shapes, [first]);
}

#[test]
fn a_closed_line_with_next_to_no_area_counts_as_open() {
    let there_and_back = vec![Path::closed(vec![[0.0, 0.0], [1.0, 0.0]])];
    let sliver = vec![Path::closed(vec![[0.0, 0.0], [1.0, 0.0], [0.0, 2e-10]])];
    let small = vec![Path::closed(vec![[0.0, 0.0], [1.0, 0.0], [0.0, 2e-8]])];
    let mut a = app_with(vec![there_and_back, sliver, small]);
    let ids: Vec<u64> = a.work.doc.vectors.iter().map(|v| v.id()).collect();
    a.select_open();
    assert_eq!(a.work.selection.shapes, [ids[0], ids[1]]);
}

#[test]
fn closing_goes_back_to_the_first_screen() {
    let mut a = app_with(vec![vec![Path::closed(rect([1.0, 1.0], 2.0, 2.0, 0.0))]]);
    a.layout.screen = Screen::Work;
    a.close_project();
    assert!(a.layout.screen == Screen::Start);
    assert!(a.work.doc.vectors.is_empty() && a.work.path.is_none() && !a.work.has_unsaved_work());
}

#[test]
fn an_stl_is_closed_and_has_as_many_triangles_as_it_says() {
    let mut model = crate::model3d::relief::Grid::new(4.0, 2.0, 64, 0.0);
    let (nx, ny) = (model.nx, model.ny);
    model.data[nx + 1] = 0.5;
    let bytes = stl_bytes(&model, 1_000_000);
    let count = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
    assert_eq!(bytes.len(), 84 + count * 50);
    // Top and bottom, two triangles a square, and two a square of each of the four walls.
    assert_eq!(count, 4 * (nx - 1) * (ny - 1) + 4 * (nx - 1) + 4 * (ny - 1));
    // Every edge of a closed surface belongs to two triangles.
    let mut edges = std::collections::HashMap::<[[u32; 3]; 2], i32>::new();
    for t in bytes[84..].chunks(50) {
        let p: Vec<[u32; 3]> = (0..3)
            .map(|k| {
                let at = 12 + k * 12;
                [0, 4, 8].map(|o| u32::from_le_bytes(t[at + o..at + o + 4].try_into().unwrap()))
            })
            .collect();
        for k in 0..3 {
            let (a, b) = (p[k], p[(k + 1) % 3]);
            *edges.entry(if a < b { [a, b] } else { [b, a] }).or_default() += 1;
        }
    }
    assert!(edges.values().all(|n| *n == 2), "not closed");
    assert!(stl_bytes(&model, 4).len() < bytes.len(), "fewer squares when asked");
}

#[test]
fn the_grey_picture_is_white_at_the_highest_with_its_top_at_the_top() {
    let mut model = crate::model3d::relief::Grid::new(4.0, 2.0, 64, 0.0);
    let at = model.nx * (model.ny - 1);
    model.data[at] = 2.0;
    let picture = grey_picture(&model);
    assert_eq!(picture.get_pixel(0, 0).0[0], 65535);
    assert_eq!(picture.get_pixel(1, 1).0[0], 0);
}
