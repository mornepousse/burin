//! Tests of the SVG reader.

use super::*;
use crate::geom::{bbox, signed_area, Path};

fn box_of(paths: &[Path]) -> (P, P) {
    bbox(paths).unwrap()
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 0.02, "{a} is not {b}");
}

#[test]
fn real_size_comes_from_the_page_and_y_is_turned_over() {
    let s = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="50mm" viewBox="0 0 200 100">
            <rect x="20" y="10" width="40" height="20"/></svg>"#;
    let d = read(s, 25.4).unwrap();
    let (lo, hi) = box_of(&d.objects[0]);
    // Two page units are one millimetre; 10 down from the top of 100 is 45 up.
    near(lo[0], 10.0);
    near(hi[0], 30.0);
    near(hi[1], 45.0);
    near(lo[1], 35.0);
    assert!(d.objects[0][0].closed);
}

#[test]
fn the_same_file_reads_in_inches_too() {
    let s = r#"<svg width="1in" height="1in" viewBox="0 0 10 10"><rect width="10" height="10"/></svg>"#;
    let (lo, hi) = box_of(&read(s, 1.0).unwrap().objects[0]);
    near(hi[0] - lo[0], 1.0);
}

#[test]
fn a_page_with_no_size_counts_96_units_to_the_inch() {
    let s = r#"<svg viewBox="0 0 96 96"><rect width="96" height="48"/></svg>"#;
    let (lo, hi) = box_of(&read(s, 1.0).unwrap().objects[0]);
    near(hi[0] - lo[0], 1.0);
    near(hi[1] - lo[1], 0.5);
}

#[test]
fn circles_and_ellipses_have_the_right_size_and_area() {
    let s = r#"<svg width="100" height="100" viewBox="0 0 100 100"><circle cx="50" cy="50" r="48"/><ellipse cx="50" cy="50" rx="48" ry="24"/></svg>"#;
    let d = read(s, 96.0).unwrap();
    assert_eq!(d.objects.len(), 2);
    let area = signed_area(&d.objects[0][0].pts).abs();
    assert!((area - std::f64::consts::PI * 48.0 * 48.0).abs() < 40.0, "{area}");
    let (lo, hi) = box_of(&d.objects[1]);
    near(hi[0] - lo[0], 96.0);
    near(hi[1] - lo[1], 48.0);
}

#[test]
fn path_commands_draw_what_they_say() {
    // Relative moves, horizontal and vertical lines, close.
    let s = r#"<svg width="100" height="100" viewBox="0 0 100 100"><path d="M10 10h20v20H10z"/></svg>"#;
    let d = read(s, 96.0).unwrap();
    let p = &d.objects[0][0];
    assert!(p.closed);
    assert_eq!(p.pts.len(), 4);
    assert!((signed_area(&p.pts).abs() - 400.0).abs() < crate::geom::NEAR);
    // A number with no letter repeats the line command after M.
    let s = r#"<svg width="100" height="100" viewBox="0 0 100 100"><path d="M0,0 10,0 10,10"/></svg>"#;
    let d = read(s, 96.0).unwrap();
    assert_eq!(d.objects[0][0].pts.len(), 3);
    assert!(!d.objects[0][0].closed);
}

#[test]
fn curves_pass_through_their_end_points_and_bulge_the_right_way() {
    let s = r#"<svg width="100" height="100" viewBox="0 0 100 100"><path d="M0 50 C0 0 100 0 100 50"/></svg>"#;
    let d = read(s, 96.0).unwrap();
    let (lo, hi) = box_of(&d.objects[0]);
    near(lo[0], 0.0);
    near(hi[0], 100.0);
    near(lo[1], 50.0);
    // Up on the page is up on the job: the middle of this curve is 37.5 above its ends.
    assert!((hi[1] - 87.5).abs() < 0.2, "{}", hi[1]);
    assert!(d.objects[0][0].pts.len() > 8, "smooth, not one straight line");
}

#[test]
fn arc_flags_may_touch_their_neighbours() {
    let s = r#"<svg width="100" height="100" viewBox="0 0 100 100"><path d="M10 50a40 40 0 1150 0"/></svg>"#;
    let d = read(s, 96.0).unwrap();
    let pts = &d.objects[0][0].pts;
    // "1150 0" is two flags, then a move of 50 across.
    let last = pts[pts.len() - 1];
    near(last[0], 60.0);
    near(last[1], 50.0);
    assert!(pts.len() > 8);
    // The long way round: the centre is sqrt(40^2 - 25^2) above the line, the top 40 more.
    let high = pts.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
    let expected = 50.0 + (40.0_f64 * 40.0 - 25.0 * 25.0).sqrt() + 40.0;
    assert!((high - expected).abs() < 0.2, "{high} vs {expected}");
}

#[test]
fn half_circle_arc_has_the_right_radius() {
    let s = r#"<svg width="100" height="100" viewBox="0 0 100 100"><path d="M10 50 A40 40 0 0 1 90 50"/></svg>"#;
    let d = read(s, 96.0).unwrap();
    let (lo, hi) = box_of(&d.objects[0]);
    near(lo[0], 10.0);
    near(hi[0], 90.0);
    // Sweeping clockwise on the page goes over the top, so it rises 40 on the job.
    near(hi[1], 90.0);
    near(lo[1], 50.0);
}

#[test]
fn group_transforms_add_up() {
    let s = r#"<svg width="100" height="100" viewBox="0 0 100 100">
            <g transform="translate(10,0)"><g transform="scale(2)"><rect x="0" y="0" width="10" height="10" transform="translate(5,0)"/></g></g></svg>"#;
    let (lo, hi) = box_of(&read(s, 96.0).unwrap().objects[0]);
    near(lo[0], 20.0);
    near(hi[0], 40.0);
    near(hi[1], 100.0);
}

#[test]
fn rotation_goes_around_the_point_it_names() {
    let s = r#"<svg width="100" height="100" viewBox="0 0 100 100"><rect x="40" y="40" width="20" height="10" transform="rotate(90 50 50)"/></svg>"#;
    let (lo, hi) = box_of(&read(s, 96.0).unwrap().objects[0]);
    near(hi[0] - lo[0], 10.0);
    near(hi[1] - lo[1], 20.0);
}

#[test]
fn letters_with_holes_stay_one_object() {
    let s = r#"<svg width="100" height="100" viewBox="0 0 100 100"><path d="M0 0H50V50H0Z M10 10H40V40H10Z"/></svg>"#;
    let d = read(s, 96.0).unwrap();
    assert_eq!(d.objects.len(), 1);
    assert_eq!(d.objects[0].len(), 2);
}

#[test]
fn lines_polygons_and_rounded_rectangles_are_read() {
    let s = r#"<svg width="100" height="100" viewBox="0 0 100 100">
            <line x1="0" y1="0" x2="10" y2="0"/>
            <polyline points="0,0 10,0 10,10"/>
            <polygon points="0,0 10,0 10,10"/>
            <rect width="40" height="20" rx="5"/></svg>"#;
    let d = read(s, 96.0).unwrap();
    assert_eq!(d.objects.len(), 4);
    assert!(!d.objects[0][0].closed && !d.objects[1][0].closed);
    assert!(d.objects[2][0].closed);
    let area = signed_area(&d.objects[3][0].pts).abs();
    let expected = 40.0 * 20.0 - (4.0 - std::f64::consts::PI) * 25.0;
    assert!((area - expected).abs() < 1.5, "{area} vs {expected}");
}

#[test]
fn hidden_things_and_definitions_are_left_out_and_text_is_counted() {
    let s = r#"<svg width="100" height="100" viewBox="0 0 100 100">
            <defs><rect width="9" height="9"/></defs>
            <rect width="9" height="9" display="none"/>
            <g style="display: none"><rect width="9" height="9"/></g>
            <text x="1" y="1">hello</text>
            <circle r="5"/></svg>"#;
    let d = read(s, 96.0).unwrap();
    assert_eq!(d.objects.len(), 1);
    assert_eq!(d.skipped, 1);
}

#[test]
fn what_a_mask_hides_is_counted_because_it_comes_in_whole() {
    let s = r##"<svg width="100" height="100" viewBox="0 0 100 100">
            <g clip-path="url(#m)"><rect width="500" height="500"/></g>
            <circle r="5" style="clip-path:url(#m)"/>
            <circle r="5"/><flowRoot>words</flowRoot></svg>"##;
    let d = read(s, 96.0).unwrap();
    assert_eq!(d.objects.len(), 3);
    assert_eq!(d.masked, 2);
    assert_eq!(d.skipped, 1);
}

#[test]
fn a_page_with_a_doctype_is_accepted() {
    let s = "<?xml version=\"1.0\"?><!DOCTYPE svg PUBLIC \"-//W3C//DTD SVG 1.1//EN\" \"x.dtd\"><svg width=\"10\" height=\"10\" viewBox=\"0 0 10 10\"><circle r=\"5\"/></svg>";
    assert_eq!(read(s, 1.0).unwrap().objects.len(), 1);
}

#[test]
fn numbers_after_a_close_end_the_path_instead_of_going_round_for_ever() {
    let d = read(r#"<svg xmlns="http://www.w3.org/2000/svg" width="10in" height="10in" viewBox="0 0 10 10"><path d="M1 1 L2 1 L2 7.Z9087 L3 3"/></svg>"#, 1.0).unwrap();
    assert_eq!(d.objects.len(), 1);
}

#[test]
fn pictures_are_found_with_their_place_and_turn() {
    let text = r#"<svg width="2in" height="1in" viewBox="0 0 200 100" xmlns:xlink="http://www.w3.org/1999/xlink">
            <image x="10" y="20" width="40" height="20" xlink:href="data:image/png;base64,Zm9v"/>
            <image width="10" height="10" href="folder/photo.png" transform="rotate(90)"/>
            <image width="10" height="10" href="https://example.com/a.png"/></svg>"#;
    let d = read(text, 1.0).unwrap();
    assert_eq!((d.pictures.len(), d.skipped), (2, 1), "nothing from the web");
    let p = &d.pictures[0];
    assert_eq!(p.source, Source::Inside(b"foo".to_vec()));
    near(p.middle[0], 0.3);
    near(p.middle[1], 0.7);
    near(p.size[0], 0.4);
    near(p.angle, 0.0);
    // Turned clockwise in the file's way of counting.
    assert_eq!(d.pictures[1].source, Source::File("folder/photo.png".into()));
    near(d.pictures[1].angle, -90.0);
}

#[test]
fn bad_files_are_explained_and_a_broken_path_keeps_what_it_read() {
    assert!(read("not xml at all", 1.0).unwrap_err().contains("can't be read"));
    assert!(read("<html></html>", 1.0).unwrap_err().contains("not an SVG"));
    let s = r#"<svg width="10" height="10" viewBox="0 0 10 10"><path d="M0 0 L5 5 L oops"/></svg>"#;
    assert_eq!(read(s, 96.0).unwrap().objects[0][0].pts.len(), 2);
}
