//! Tests of the 2D view: lines left out, zooming out, colours made readable.

use super::paint_shapes::{contrast, readable_on};
use super::paint_toolpaths::off_to_one_side;
use crate::ui::app::App;
use crate::ui::theme;
use egui::{pos2, vec2, Color32, Pos2, Rect};

#[test]
fn a_line_is_only_left_out_when_it_cannot_cross_the_view() {
    let view = Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 100.0));
    assert!(off_to_one_side(pos2(-5.0, 10.0), pos2(-1.0, 90.0), view));
    assert!(off_to_one_side(pos2(110.0, 10.0), pos2(120.0, 90.0), view));
    assert!(off_to_one_side(pos2(10.0, -5.0), pos2(90.0, -1.0), view));
    assert!(off_to_one_side(pos2(10.0, 105.0), pos2(90.0, 101.0), view));
    assert!(!off_to_one_side(pos2(10.0, 10.0), pos2(20.0, 20.0), view), "inside");
    assert!(!off_to_one_side(pos2(-50.0, 50.0), pos2(150.0, 50.0), view), "right across, with both ends outside");
}

/// A sheet of 1.2 × 5 m in a small window: zooming out goes far enough to see it whole with
/// room around it (at the old floor of 0.2 pixel per unit it stayed 1,000 pixels tall).
#[test]
fn a_very_big_sheet_can_be_zoomed_out_to_see_whole() {
    let mut a = App::for_tests();
    a.work.doc.job.set_width(1200.0);
    a.work.doc.job.set_height(5000.0);
    a.drawing.view2d.camera.rect = Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0));
    a.drawing.view2d.camera.scale = 1.0;
    for _ in 0..40 {
        a.zoom_about(pos2(300.0, 200.0), 0.8);
    }
    assert!(a.drawing.view2d.camera.scale * 5000.0 < 400.0 * 0.5, "the whole sheet fits with room: {}", a.drawing.view2d.camera.scale);
    assert!(a.drawing.view2d.camera.scale > 0.0);
    // A small sheet keeps the old floor.
    a.work.doc.job.set_width(100.0);
    a.work.doc.job.set_height(100.0);
    for _ in 0..40 {
        a.zoom_about(pos2(300.0, 200.0), 0.8);
    }
    assert!((a.drawing.view2d.camera.scale - 0.2).abs() < 1e-6, "{}", a.drawing.view2d.camera.scale);
}

/// On the dark bench, black and dark blue layers are lightened until they stand out; red,
/// which already does, is left alone. On the white sheet nothing changes for black.
#[test]
fn dark_lines_are_lightened_on_the_dark_ground_only() {
    let bench = Color32::from_rgb(14, 17, 22);
    for c in [Color32::BLACK, Color32::from_rgb(0, 0, 255), Color32::from_rgb(24, 26, 30)] {
        let seen = readable_on(c, bench);
        assert!(contrast(seen, bench) >= 3.0, "{c:?} → {seen:?}");
    }
    let blue = readable_on(Color32::from_rgb(0, 0, 255), bench);
    assert!(blue.b() > blue.r() && blue.b() > blue.g(), "still blue: {blue:?}");
    assert_eq!(readable_on(Color32::from_rgb(255, 0, 0), bench), Color32::from_rgb(255, 0, 0));
    assert_eq!(readable_on(Color32::BLACK, theme::SHEET), Color32::BLACK);
}
