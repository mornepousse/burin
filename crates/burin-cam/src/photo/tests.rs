//! Tests of photo V-carving.

use super::*;

/// A picture dark on its left half, white on its right.
fn half_dark() -> Shades {
    let (w, h) = (40, 20);
    Shades { w, h, dark: (0..w * h).map(|i| if i % w < w / 2 { 1.0 } else { 0.0 }).collect(), faces: Vec::new() }
}

fn src(light_deep: bool) -> PhotoSource {
    PhotoSource { file: String::new(), at: [1.0, 2.0], size: [4.0, 2.0], light_deep, ..PhotoSource::default() }
}

#[test]
fn dark_parts_are_carved_and_white_ones_left() {
    let lines = grooves(&src(false), &half_dark(), 0.1, 0.2, 0.0, &|_| true);
    assert_eq!(lines.len(), 10, "2 high, a line every 0.2");
    for runs in &lines {
        assert_eq!(runs.len(), 1);
        for (p, d) in &runs[0] {
            assert!(p[0] < 1.0 + 2.0 + 0.2, "only the dark left half: {p:?}");
            assert!(*d <= 0.1 + 1e-9);
        }
        assert!(runs[0].iter().any(|(_, d)| (*d - 0.1).abs() < 1e-6), "full depth in the black");
    }
}

#[test]
fn light_deep_carves_the_other_half() {
    let lines = grooves(&src(true), &half_dark(), 0.1, 0.2, 0.0, &|_| true);
    assert!(lines.iter().flatten().flatten().all(|(p, _)| p[0] > 1.0 + 2.0 - 0.2));
}

#[test]
fn lines_go_one_way_then_the_other() {
    let lines = grooves(&src(false), &half_dark(), 0.1, 0.2, 0.0, &|_| true);
    let goes_right = |r: &Run| r.last().unwrap().0[0] > r[0].0[0];
    assert!(goes_right(&lines[0][0]));
    assert!(!goes_right(&lines[1][0]));
}

#[test]
fn grooves_stay_inside_the_chosen_shapes_and_the_picture() {
    let lines = grooves(&src(false), &half_dark(), 0.1, 0.2, 30.0, &|p| p[1] < 3.0);
    assert!(!lines.is_empty());
    for (p, _) in lines.iter().flatten().flatten() {
        assert!(p[1] < 3.0 + 1e-9 && p[1] >= 2.0 - 1e-9 && p[0] >= 1.0 - 1e-9 && p[0] <= 5.0 + 1e-9, "{p:?}");
    }
}

#[test]
fn even_darkness_needs_only_the_ends_of_a_run() {
    let run: Run = (0..50).map(|i| ([i as f64 * 0.1, 0.0], 0.05)).collect();
    assert_eq!(thinned(run, 0.001).len(), 2);
}

#[test]
fn the_spacing_lets_the_deepest_grooves_meet() {
    assert!((spacing_for(0.1, 90.0) - 0.2).abs() < 1e-9);
    assert!((spacing_for(0.1, 60.0) - 0.2 * (30f64).to_radians().tan()).abs() < 1e-9);
}

/// A project names the picture: one on another computer is not asked for (on Windows, asking
/// hands the person's password check to that computer).
#[test]
fn a_picture_on_the_network_is_not_asked_for() {
    let why = shades(r"\\server\share\p.png").unwrap_err();
    assert!(why.contains("network"), "{why}");
}

/// A small PNG file saying it is `w` by `h` grey pixels, with only the start of their data.
fn png_header(w: u32, h: u32) -> Vec<u8> {
    let crc = |bytes: &[u8]| {
        let mut c = 0xffff_ffffu32;
        for b in bytes {
            c ^= u32::from(*b);
            for _ in 0..8 {
                c = if c & 1 == 1 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
            }
        }
        !c
    };
    let mut ihdr = b"IHDR".to_vec();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 0, 0, 0, 0]);
    let idat = b"IDAT\x78\x9c\x03\x00".to_vec();
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    out.extend_from_slice(&13u32.to_be_bytes());
    out.extend_from_slice(&ihdr);
    out.extend_from_slice(&crc(&ihdr).to_be_bytes());
    out.extend_from_slice(&4u32.to_be_bytes());
    out.extend_from_slice(&idat);
    out.extend_from_slice(&crc(&idat).to_be_bytes());
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(b"IEND");
    out.extend_from_slice(&crc(b"IEND").to_be_bytes());
    out
}

/// A small file can say its picture is huge: it is refused from what it says, before the memory is taken.
#[test]
fn a_picture_saying_it_is_huge_is_refused_before_it_is_decoded() {
    for (w, h) in [(100_000, 100_000), (20_000, 8_000), (40_000, 10)] {
        let why = Shades::decode(&png_header(w, h)).unwrap_err();
        assert!(why.contains("too large"), "{w} by {h}: {why}");
    }
    // An ordinary size is not refused for its size (this one has no pixels, so it can't be read).
    let why = Shades::decode(&png_header(4000, 3000)).unwrap_err();
    assert!(!why.contains("too large"), "{why}");
}
