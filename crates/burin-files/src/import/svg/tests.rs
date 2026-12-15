//! Tests of the SVG reader.

use super::*;
use crate::import::LeftOut;
use burin_geometry::geom::{bbox, signed_area, Path, P};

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
    assert!((signed_area(&p.pts).abs() - 400.0).abs() < burin_geometry::geom::NEAR);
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
fn hidden_things_and_definitions_are_left_out_and_text_comes_in() {
    let s = r#"<svg width="100" height="100" viewBox="0 0 100 100">
            <defs><rect width="9" height="9"/></defs>
            <rect width="9" height="9" display="none"/>
            <g style="display: none"><rect width="9" height="9"/><text>gone</text></g>
            <text x="1" y="1">hello</text><text x="5" y="5">  </text>
            <circle r="5"/></svg>"#;
    let d = read(s, 96.0).unwrap();
    assert_eq!(d.objects.len(), 1);
    assert_eq!(d.texts.len(), 1);
    assert_eq!(d.left_out.of(LeftOut::Text), 0);
    assert_eq!(d.left_out.of(LeftOut::Hidden), 3);
}

/// Groups of the top marked as layers give their names; a hidden one is left out and counted.
/// Texts come in where they are written, as tall as their capitals, turned as the drawing turns
/// them, one line for each part set on a line of its own.
#[test]
fn layers_and_texts_of_a_drawing_program_come_in() {
    let s = r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape"
            xmlns:sodipodi="http://sodipodi.sourceforge.net/DTD/sodipodi-0.dtd" width="100mm" height="100mm" viewBox="0 0 100 100">
            <style>.big { font-size: 10px }</style>
            <g inkscape:groupmode="layer" inkscape:label="Cut" id="layer1"><rect x="0" y="0" width="10" height="10"/>
              <g><circle cx="50" cy="50" r="5"/></g></g>
            <g inkscape:groupmode="layer" id="layer2" style="text-anchor:middle">
              <text class="big" x="20" y="90" transform="rotate(-90 20 90)">Name<tspan sodipodi:role="line" x="20" y="102">Second</tspan></text></g>
            <g inkscape:groupmode="layer" inkscape:label="Notes" style="display:none"><rect width="5" height="5"/><text>x</text></g>
            <rect x="80" y="80" width="5" height="5"/></svg>"#;
    let d = read(s, 25.4).unwrap();
    assert_eq!(d.objects.len(), 3);
    assert_eq!(d.layers, ["Cut", "Cut", ""]);
    assert_eq!(d.left_out.of(LeftOut::Hidden), 2);
    assert_eq!(d.texts.len(), 1);
    let text = &d.texts[0];
    assert_eq!((text.words.as_str(), text.layer.as_str()), ("Name\nSecond", "layer2"));
    assert_eq!(text.align, burin_geometry::fonts::TextAlign::Centre);
    // 90 down from the top of 100 is 10 up; turned a quarter back in the page, which counts downwards.
    near(text.at[0], 20.0);
    near(text.at[1], 10.0);
    near(text.angle, 90.0);
    near(text.height, 7.0);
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
    assert_eq!(d.left_out.of(LeftOut::Text), 1);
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
    assert_eq!((d.pictures.len(), d.left_out.of(LeftOut::Picture)), (2, 1), "nothing from the web");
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

/// The box of everything a drawing holds, in millimetres.
fn read_box(svg: &str) -> (P, P) {
    let d = read(svg, 25.4).unwrap();
    bbox(d.objects.iter().flatten()).unwrap()
}

#[test]
fn a_page_that_gives_only_its_height_comes_in_at_its_size() {
    let (lo, hi) = read_box(r#"<svg height="50mm" viewBox="0 0 200 100"><rect width="200" height="100"/></svg>"#);
    near(hi[0] - lo[0], 100.0);
    near(hi[1] - lo[1], 50.0);
}

#[test]
fn a_page_of_another_shape_than_its_box_fits_or_stretches_as_it_says() {
    let svg = |how: &str| format!(r#"<svg width="100mm" height="100mm" viewBox="0 0 20 10" {how}><rect width="20" height="10"/></svg>"#);
    // Kept in shape, in the middle of the page.
    assert_eq!(read_box(&svg("")).0.map(f64::round), [0.0, 25.0]);
    near(read_box(&svg(r#"preserveAspectRatio="xMidYMax meet""#)).0[1], 0.0);
    let (lo, hi) = read_box(&svg(r#"preserveAspectRatio="none""#));
    near(hi[1] - lo[1], 100.0);
    let (lo, hi) = read_box(&svg(r#"preserveAspectRatio="xMinYMin slice""#));
    near(hi[0] - lo[0], 200.0);
}

#[test]
fn each_program_has_its_own_dots_to_the_inch() {
    let wide = |svg: &str| {
        let d = read(svg, 1.0).unwrap();
        assert!(d.size_doubt.is_some(), "the size is a guess");
        let (lo, hi) = bbox(d.objects.iter().flatten()).unwrap();
        hi[0] - lo[0]
    };
    let body = r#"width="72px" height="90px" viewBox="0 0 72 90"><rect width="72" height="90"/></svg>"#;
    near(wide(&format!("<svg {body}")), 0.75);
    near(wide(&format!("<!-- Generator: Adobe Illustrator 24.0, SVG Export Plug-In --><svg {body}")), 1.0);
    let ink =
        |version: &str| format!(r#"<svg xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" inkscape:version="{version}" {body}"#);
    near(wide(&ink("0.91 r13725")), 0.8);
    near(wide(&ink("0.92.4")), 0.75);
    near(wide(&ink("1.2")), 0.75);
    let real = read(r#"<svg width="10mm" viewBox="0 0 9 9"><rect width="9" height="9"/></svg>"#, 1.0).unwrap();
    assert_eq!(real.size_doubt, None);
}

#[test]
fn shapes_may_give_their_sizes_with_units_and_percentages() {
    let (lo, hi) = read_box(r#"<svg width="100mm" height="100mm"><rect x="1cm" y="10%" width="20mm" height="50%"/></svg>"#);
    near(lo[0], 10.0);
    near(hi[0], 30.0);
    near(hi[1], 90.0);
    near(lo[1], 40.0);
}

#[test]
fn drawings_within_the_drawing_have_a_place_and_a_scale_of_their_own() {
    let (lo, hi) = read_box(
        r#"<svg width="100mm" height="100mm" viewBox="0 0 100 100"><svg x="10" y="20" width="40" height="40" viewBox="0 0 4 4"><rect width="4" height="4"/></svg></svg>"#,
    );
    near(lo[0], 10.0);
    near(hi[0], 50.0);
    near(hi[1], 80.0);
    near(lo[1], 40.0);
}

#[test]
fn copies_of_shapes_come_in_where_they_are_put() {
    let d = read(
        r##"<svg width="100mm" height="100mm" viewBox="0 0 100 100" xmlns:xlink="http://www.w3.org/1999/xlink">
            <defs><g id="a"><rect width="10" height="10"/></g></defs>
            <symbol id="s" viewBox="0 0 2 2"><circle cx="1" cy="1" r="1"/></symbol>
            <use xlink:href="#a" x="20" y="30"/><use href="#a" transform="translate(50 0) scale(2)"/>
            <use href="#s" x="60" y="60" width="20" height="20"/>
            <use href="#gone"/></svg>"##,
        25.4,
    )
    .unwrap();
    assert_eq!((d.objects.len(), d.left_out.of(LeftOut::Missing)), (3, 1));
    let corner = |k: usize| box_of(&d.objects[k]);
    near(corner(0).0[0], 20.0);
    near(corner(0).1[1], 70.0);
    near(corner(1).1[0], 70.0);
    near(corner(2).0[0], 60.0);
    near(corner(2).1[0], 80.0);
}

#[test]
fn copies_of_copies_without_end_are_refused_not_followed() {
    let mut svg = String::from(r#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"><g id="k0"><path d="M0 0h1"/></g>"#);
    for k in 1..30 {
        svg += &format!(r##"<g id="k{k}"><use href="#k{}"/><use href="#k{}"/><use href="#k{k}"/></g>"##, k - 1, k - 1);
    }
    let d = read(&(svg + "</svg>"), 1.0).unwrap();
    assert!(d.left_out.of(LeftOut::TooMany) > 0);
}

#[test]
fn style_sheets_say_what_is_hidden() {
    let d = read(
        r#"<svg width="9" height="9"><style>/* a */ .off, #b { display : none } g.ghost{visibility:hidden} path{stroke:red}</style>
            <rect class="cut off" width="1" height="1"/><rect id="b" width="1" height="1"/><rect class="off" style="display:inline" width="1" height="1"/>
            <g class="ghost"><circle r="1"/><circle r="1" visibility="visible"/></g></svg>"#,
        1.0,
    )
    .unwrap();
    assert_eq!((d.objects.len(), d.left_out.of(LeftOut::Hidden)), (2, 3));
}

#[test]
fn of_several_versions_of_a_drawing_one_is_drawn() {
    let d = read(
        r#"<svg width="9" height="9"><switch><foreignObject requiredExtensions="x"/><g systemLanguage="fr"><circle r="1"/></g><g><circle r="1"/></g></switch></svg>"#,
        1.0,
    )
    .unwrap();
    assert_eq!(d.objects.len(), 1);
}

#[test]
fn a_packed_drawing_and_one_in_wide_letters_are_read() {
    let svg = r#"<svg width="9" height="9"><circle r="1"/></svg>"#;
    let mut packed = vec![0x1F, 0x8B, 8, 8, 0, 0, 0, 0, 0, 0];
    packed.extend(b"a.svg\0");
    packed.extend(miniz_oxide::deflate::compress_to_vec(svg.as_bytes(), 6));
    packed.extend([0; 8]);
    assert_eq!(read_file(&packed, 1.0).unwrap().objects.len(), 1);
    assert!(read_file(&packed[..30], 1.0).is_err());
    let wide: Vec<u8> = [0xFF, 0xFE].into_iter().chain(svg.encode_utf16().flat_map(u16::to_le_bytes)).collect();
    assert_eq!(read_file(&wide, 1.0).unwrap().objects.len(), 1);
}

#[test]
fn a_wide_curve_is_followed_as_closely_as_a_small_one() {
    let d =
        read(r#"<svg width="2000mm" height="2000mm" viewBox="0 0 2000 2000"><circle cx="1000" cy="1000" r="900"/></svg>"#, 25.4).unwrap();
    let pts = &d.objects[0][0].pts;
    let off = pts.windows(2).map(|w| 900.0 - ((w[0][0] + w[1][0]) / 2.0 - 1000.0).hypot((w[0][1] + w[1][1]) / 2.0 - 1000.0));
    assert!(off.fold(0.0, f64::max) < 0.02);
}
