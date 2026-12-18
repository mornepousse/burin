//! Small SVG files made to fill the memory or to hang: they read quickly, within the allowance,
//! and say what they left out; or they are refused.

use super::*;
use crate::import::{Budget, LeftOut};
use std::time::{Duration, Instant};

/// The longest a hostile file may take to read.
const QUICK: Duration = Duration::from_secs(30);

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

fn timed<T>(read: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let out = read();
    assert!(start.elapsed() < QUICK, "{:?}", start.elapsed());
    out
}

/// A path of wide arcs, each a thousand points, copied three to the eleventh times.
#[test]
fn copies_of_a_heavy_path_stop_at_the_allowance() {
    let arcs = "a1 1 0 002 0 ".repeat(10);
    let svg = copies_of(&format!(r#"<path id="g0" transform="scale(1e9)" d="M0 0{arcs}"/>"#), 11);
    assert!(svg.len() < 2000);
    let d = timed(|| read(&svg, 1.0).unwrap());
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
    let d = timed(|| read_within(&svg, 1.0, Budget::with(1_000_000, 10_000_000)).unwrap());
    let bytes: usize = d.pictures.iter().map(|p| if let Source::Inside(b) = &p.source { b.len() } else { 0 }).sum();
    assert!(!d.pictures.is_empty() && bytes <= 10_000_000, "{bytes}");
    assert!(d.left_out.of(LeftOut::TooBig) > 0);
}

/// A long text kept aside, copied three to the tenth times.
#[test]
fn copies_of_a_long_text_stop_at_the_allowance() {
    let words = "word ".repeat(20_000);
    let svg = copies_of(&format!(r#"<text id="g0" x="1" y="1">{words}</text>"#), 10);
    let d = timed(|| read_within(&svg, 1.0, Budget::with(1_000_000, 10_000_000)).unwrap());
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
    let d = timed(|| read(&svg, 1.0).unwrap());
    assert!(d.objects.is_empty() && d.left_out.of(LeftOut::Hidden) > 0);
}

/// Copies of a group of many empty elements, which draw nothing but are each gone through.
#[test]
fn copies_of_many_empty_elements_do_not_hang() {
    let inside = "<desc/>".repeat(100_000);
    let svg = copies_of(&format!(r#"<g id="g0">{inside}</g>"#), 11);
    let d = timed(|| read(&svg, 1.0).unwrap());
    assert!(d.left_out.of(LeftOut::TooMany) > 0, "{:?}", d.left_out);
}

/// A style sheet of many selectors sharing many declarations.
#[test]
fn a_style_sheet_of_many_selectors_and_declarations_reads_quickly() {
    let sheet = format!("{}{{{}}}", "a,".repeat(25_000) + "rect", "mask:x;".repeat(7_000));
    let svg = format!(r#"<svg width="9" height="9"><style>{sheet}</style><circle r="1"/></svg>"#);
    let d = timed(|| read(&svg, 1.0).unwrap());
    assert_eq!(d.objects.len(), 1);
}

/// Entities written out within entities, a few kilobytes asking for gigabytes: refused.
#[test]
fn entities_that_grow_past_a_drawing_are_refused() {
    let a = "<g/>".repeat(1000);
    let b = "&a;".repeat(250);
    let uses = "&b;".repeat(10_000);
    let svg = format!(r#"<?xml version="1.0"?><!DOCTYPE svg [<!ENTITY a "{a}"><!ENTITY b "{b}">]><svg width="9" height="9">{uses}</svg>"#);
    assert!(timed(|| read(&svg, 1.0)).is_err());
    // Plain ones, used a very great many times, are refused too.
    let plain = "x".repeat(10_000);
    let uses = "&p;".repeat(100_000);
    let svg = format!(r#"<!DOCTYPE svg [<!ENTITY p "{plain}">]><svg width="9" height="9"><text>{uses}</text></svg>"#);
    assert!(timed(|| read(&svg, 1.0)).is_err());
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
