//! Small SVG files made to fill the memory or to hang: they read quickly, within the allowance,
//! and say what they left out; or they are refused.

use super::*;
use crate::import::{Budget, LeftOut};

/// Groups each holding three copies of the one below, `levels` deep, above `leaf`; the top drawn.
fn copies_of(defs: &str, levels: usize) -> String {
    let mut svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"><defs>{defs}"#);
    for k in 1..=levels {
        svg += &format!(r##"<g id="g{k}"><use href="#g{0}"/><use href="#g{0}"/><use href="#g{0}"/></g>"##, k - 1);
    }
    svg + &format!(r##"</defs><use href="#g{levels}"/></svg>"##)
}

fn points(d: &SvgDrawing) -> usize {
    d.objects.iter().flatten().map(|p| p.pts.len()).sum()
}

/// A path of wide arcs, each a thousand points, copied three to the eleventh times.
#[test]
fn copies_of_a_heavy_path_stop_at_the_allowance() {
    let arcs = "a1 1 0 002 0 ".repeat(10);
    let svg = copies_of(&format!(r#"<path id="g0" transform="scale(1e9)" d="M0 0{arcs}"/>"#), 11);
    assert!(svg.len() < 2000);
    let d = read(&svg, 1.0).unwrap();
    assert!(points(&d) <= 20_000_000, "{}", points(&d));
    assert!(!d.objects.is_empty() && d.left_out.of(LeftOut::TooBig) > 0, "{:?}", d.left_out);
}

/// One path of many wide arcs, no copies: left out whole past the allowance.
#[test]
fn one_path_of_many_wide_arcs_is_left_out_whole() {
    let arcs = "a1 1 0 002 0 ".repeat(1000);
    let svg = format!(r#"<svg width="9" height="9"><path transform="scale(1e9)" d="M0 0{arcs}"/><circle r="1"/></svg>"#);
    let d = read_within(&svg, 1.0, Budget::with(100_000, 1_000_000)).unwrap();
    assert!(d.objects.is_empty());
    assert_eq!(d.left_out.of(LeftOut::TooBig), 2);
}

/// A picture kept aside, copied three to the tenth times.
#[test]
fn copies_of_a_picture_stop_at_the_allowance() {
    let data = "AAAA".repeat(25_000);
    let svg = copies_of(&format!(r#"<image id="g0" width="1" height="1" href="data:image/png;base64,{data}"/>"#), 10);
    let d = read_within(&svg, 1.0, Budget::with(1_000_000, 10_000_000)).unwrap();
    let bytes: usize = d.pictures.iter().map(|p| if let Source::Inside(b) = &p.source { b.len() } else { 0 }).sum();
    assert!(!d.pictures.is_empty() && bytes <= 10_000_000, "{bytes}");
    assert!(d.left_out.of(LeftOut::TooBig) > 0);
}

/// A long text kept aside, copied three to the tenth times.
#[test]
fn copies_of_a_long_text_stop_at_the_allowance() {
    let words = "word ".repeat(20_000);
    let svg = copies_of(&format!(r#"<text id="g0" x="1" y="1">{words}</text>"#), 10);
    let d = read_within(&svg, 1.0, Budget::with(1_000_000, 10_000_000)).unwrap();
    let bytes: usize = d.texts.iter().map(|t| t.words.len()).sum();
    assert!(!d.texts.is_empty() && bytes <= 10_000_000, "{bytes}");
    assert!(d.left_out.of(LeftOut::TooBig) > 0);
}

/// A hidden group of many shapes, copied three to the eleventh times: not gone through again
/// for each copy.
#[test]
fn copies_of_a_hidden_group_do_not_hang() {
    let inside = "<rect/>".repeat(100_000);
    let svg = copies_of(&format!(r#"<g id="g0" style="display:none">{inside}</g>"#), 11);
    let d = read(&svg, 1.0).unwrap();
    assert!(d.objects.is_empty() && d.left_out.of(LeftOut::Hidden) > 0);
}

/// Copies of a group of many empty elements, which draw nothing but are each gone through.
#[test]
fn copies_of_many_empty_elements_do_not_hang() {
    let inside = "<desc/>".repeat(100_000);
    let svg = copies_of(&format!(r#"<g id="g0">{inside}</g>"#), 11);
    let d = read(&svg, 1.0).unwrap();
    assert!(d.left_out.of(LeftOut::TooMany) > 0, "{:?}", d.left_out);
}

/// A style sheet of many selectors sharing many declarations.
#[test]
fn a_style_sheet_of_many_selectors_and_declarations_reads_quickly() {
    let sheet = format!("{}{{{}}}", "a,".repeat(25_000) + "rect", "mask:x;".repeat(7_000));
    let svg = format!(r#"<svg width="9" height="9"><style>{sheet}</style><circle r="1"/></svg>"#);
    let d = read(&svg, 1.0).unwrap();
    assert_eq!(d.objects.len(), 1);
}

/// Entities written out within entities, a few kilobytes asking for gigabytes: the ones made of
/// others or of markup are dropped, and their uses with them. Plain ones that grow too much: refused.
#[test]
fn entities_that_grow_past_a_drawing_are_refused() {
    let a = "<g/>".repeat(1000);
    let b = "&a;".repeat(250);
    let uses = "&b;".repeat(10_000);
    let svg = format!(
        r#"<?xml version="1.0"?><!DOCTYPE svg [<!ENTITY a "{a}"><!ENTITY b "{b}">]><svg width="9" height="9">{uses}<circle r="1"/></svg>"#
    );
    let started = std::time::Instant::now();
    assert_eq!(read(&svg, 1.0).unwrap().objects.len(), 1);
    assert!(started.elapsed().as_secs() < 2, "{:?}", started.elapsed());
    // Plain ones, used a very great many times, are refused too.
    let plain = "x".repeat(10_000);
    let uses = "&p;".repeat(100_000);
    let svg = format!(r#"<!DOCTYPE svg [<!ENTITY p "{plain}">]><svg width="9" height="9"><text>{uses}</text></svg>"#);
    assert!(read(&svg, 1.0).is_err());
}

/// The short names drawing programs declare for their namespaces still read.
#[test]
fn short_entities_of_namespaces_still_read() {
    let svg = r#"<?xml version="1.0"?>
        <!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd" [
            <!ENTITY ns_svg "http://www.w3.org/2000/svg">
            <!ENTITY ns_xlink 'http://www.w3.org/1999/xlink'>
            <!-- a note -->
        ]>
        <svg xmlns="&ns_svg;" xmlns:xlink="&ns_xlink;" width="9" height="9"><circle r="1"/></svg>"#;
    assert_eq!(read(svg, 1.0).unwrap().objects.len(), 1);
}

/// An entity holding a `%`, `&` or `<`, or a parameter entity, is dropped on its own: the rest of the
/// drawing still reads, the other entities with it.
#[test]
fn an_entity_that_is_not_plain_is_dropped_and_the_drawing_still_reads() {
    let svg = r#"<?xml version="1.0"?>
        <!DOCTYPE svg [
            <!ENTITY w "100%">
            <!ENTITY % p "<!ENTITY q 'x'>">
            %p;
            <!ENTITY inner "&w;">
            <!ENTITY mark '<g/>'>
            <!ENTITY ns_svg "http://www.w3.org/2000/svg">
        ]>
        <svg xmlns="&ns_svg;" width="9" height="9"><text>&w;&p;&inner;&mark;</text><circle r="1"/></svg>"#;
    let d = read(svg, 1.0).unwrap();
    assert_eq!(d.objects.len(), 1, "{:?}", d.left_out);
}

/// Many selectors sharing one long value, in a sheet and in an element's own style.
#[test]
fn long_style_values_are_not_copied_for_each_selector() {
    let sheet = format!("{}rect{{font-size:{}}}", "a,".repeat(150_000), "1".repeat(60_000));
    let own = format!("mask:{}", "x".repeat(300_000));
    let svg = copies_of(&format!(r#"<rect id="g0" width="1" height="1" style="{own}"/>"#), 6);
    let svg = svg.replacen("<defs>", &format!("<defs><style>{sheet}</style>"), 1);
    let d = read(&svg, 1.0).unwrap();
    assert_eq!(d.objects.len(), 729);
}

/// A long transform on an element copied three to the tenth times.
#[test]
fn copies_of_a_long_transform_stop_at_the_allowance() {
    let transform = "translate(0 0)".repeat(70_000);
    let d = read(&copies_of(&format!(r#"<rect id="g0" width="1" height="1" transform="{transform}"/>"#), 10), 1.0).unwrap();
    assert!(d.left_out.of(LeftOut::TooBig) > 0, "{:?}", d.left_out);
}

/// A path of commands that draw nothing, copied three to the tenth times.
#[test]
fn copies_of_a_path_that_draws_nothing_stop_at_the_allowance() {
    let d = read(&copies_of(&format!(r#"<path id="g0" d="M0 0{}"/>"#, " Z".repeat(500_000)), 10), 1.0).unwrap();
    assert!(d.objects.is_empty() && d.left_out.of(LeftOut::TooBig) > 0, "{:?}", d.left_out);
}

/// A text of nothing but spaces, copied three to the tenth times: its words are worked out once.
#[test]
fn copies_of_a_blank_text_are_not_gone_through_again() {
    let d = read(&copies_of(&format!(r#"<text id="g0">{}</text>"#, " ".repeat(1_000_000)), 10), 1.0).unwrap();
    assert!(d.texts.is_empty() && d.left_out.sentence().is_none(), "{:?}", d.left_out);
}

/// A choice among many versions, copied three to the eleventh times.
#[test]
fn copies_of_a_switch_of_many_versions_stop_at_the_allowance() {
    let versions = r#"<g requiredExtensions="x"/>"#.repeat(100_000);
    let d = read(&copies_of(&format!(r#"<switch id="g0">{versions}</switch>"#), 11), 1.0).unwrap();
    assert!(d.left_out.of(LeftOut::TooBig) > 0, "{:?}", d.left_out);
}

/// Rules that all have to be tried against every element: past the allowance of tries the reading
/// stops and says so, rather than drawing what the sheet may hide.
#[test]
fn a_sheet_too_long_to_try_is_said_not_passed_over() {
    let rules: String = (0..10_000).map(|k| format!(".a.b{k}{{display:none}}")).collect();
    let shapes = r#"<rect class="a" width="1" height="1"/>"#.repeat(10_000);
    let d = read(&format!(r#"<svg width="9" height="9"><style>{rules}</style>{shapes}</svg>"#), 1.0).unwrap();
    assert!(d.left_out.of(LeftOut::TooBig) > 0, "{:?}", d.left_out);
}

/// Many DOCTYPEs that never end.
#[test]
fn many_unended_doctypes_are_gone_through_once() {
    let svg = format!("{}<svg/>", "<!DOCTYPE ".repeat(200_000));
    assert!(read(&svg, 1.0).is_err());
}

/// A large ordinary drawing: two hundred thousand shapes styled by three thousand rules. Nothing
/// is left out.
#[test]
fn a_large_ordinary_drawing_is_read_whole() {
    let rules: String = (0..3000).map(|k| format!(".st{k}{{visibility:visible}}")).collect();
    let shapes: String = (0..200_000).map(|k| format!(r#"<rect class="st{}" x="{}" width="1" height="1"/>"#, k % 3000, k % 500)).collect();
    let d = read(&format!(r#"<svg width="500" height="9"><style>{rules}</style><g>{shapes}</g></svg>"#), 1.0).unwrap();
    assert_eq!(d.objects.len(), 200_000);
    assert_eq!(d.left_out.sentence(), None);
}
