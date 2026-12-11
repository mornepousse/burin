//! Tests of the fonts.

/// Clicking between letters moves the letter after the gap by 0.05 of its advance (0.2 with
/// Ctrl), closer or apart; between lines by 0.05 of the height, never closer than one height.
#[test]
fn clicks_between_letters_and_lines() {
    let mut style = TextStyle::default();
    let text = "WAV\nWAV";
    let before = letter_carets(text, 1.0, [0.0, 0.0], &style);
    let a = before.iter().find(|c| c.index == 1).copied().unwrap();
    assert!(adjust_gap(text, 1.0, [0.0, 0.0], &mut style, TextGap::Letter(1), false, false));
    let after = letter_carets(text, 1.0, [0.0, 0.0], &style);
    let moved = after.iter().find(|c| c.index == 1).unwrap().x - a.x;
    assert!((moved + a.advance * KERN_STEP).abs() < SAME, "{moved}");
    let v = after.iter().find(|c| c.index == 2).unwrap().x - before.iter().find(|c| c.index == 2).unwrap().x;
    assert!((v - moved).abs() < SAME, "the rest of the line follows");
    assert_eq!(after.iter().find(|c| c.index == 5).unwrap().x, before.iter().find(|c| c.index == 5).unwrap().x, "the other line doesn't");
    // Apart with Shift puts it back; Ctrl moves by 0.2.
    adjust_gap(text, 1.0, [0.0, 0.0], &mut style, TextGap::Letter(1), true, false);
    assert!(style.letter_gaps.is_empty());
    adjust_gap(text, 1.0, [0.0, 0.0], &mut style, TextGap::Letter(1), true, true);
    assert!((style.letter_gaps[1] * 1.0 - a.advance * KERN_STEP_COARSE).abs() < SAME);
    // However many clicks, a letter keeps 10% of its advance, then goes back to -0.1 of it.
    for _ in 0..40 {
        adjust_gap(text, 1.0, [0.0, 0.0], &mut style, TextGap::Letter(1), false, true);
    }
    let total = a.kern + style.letter_gaps[1];
    assert!(total + a.advance >= a.advance * LEAST_ADVANCE_SHARE - SAME, "{total}");
    // Lines: closer by 0.05 of the height, never under one height apart.
    let base1 = letter_carets(text, 1.0, [0.0, 0.0], &style).iter().find(|c| c.row == 1).unwrap().base;
    adjust_gap(text, 1.0, [0.0, 0.0], &mut style, TextGap::Line(1), false, false);
    let base2 = letter_carets(text, 1.0, [0.0, 0.0], &style).iter().find(|c| c.row == 1).unwrap().base;
    assert!((base2 - base1 - KERN_STEP).abs() < SAME, "the second line comes up");
    for _ in 0..40 {
        adjust_gap(text, 1.0, [0.0, 0.0], &mut style, TextGap::Line(1), false, true);
    }
    let base3 = letter_carets(text, 1.0, [0.0, 0.0], &style).iter().find(|c| c.row == 1).unwrap().base;
    assert!((base3 + 1.0).abs() < SAME, "one height apart at the closest: {base3}");
    assert!(!adjust_gap(text, 1.0, [0.0, 0.0], &mut style, TextGap::Line(0), false, false), "the first line doesn't move");
}

/// Upright writing puts the letters one under another, each standing up, and a font whose
/// name starts with @ does it too.
#[test]
fn upright_text_goes_down_the_page() {
    let flat = text_paths("AB", 1.0, [0.0, 0.0], &TextStyle::default());
    let up = text_paths("AB", 1.0, [0.0, 0.0], &TextStyle { vertical: true, ..Default::default() });
    let (a, b) = crate::geometry::geom::bbox(&flat).unwrap();
    let (c, d) = crate::geometry::geom::bbox(&up).unwrap();
    assert!(b[0] - a[0] > d[0] - c[0], "narrower: one letter wide");
    assert!(d[1] - c[1] > (b[1] - a[1]) * 1.8, "taller: two letters high");
    assert!(d[1] <= 1.05 && c[1] < -1.0, "the second letter goes below the first");
    let at = text_paths("AB", 1.0, [0.0, 0.0], &TextStyle { font: "@".into(), ..Default::default() });
    assert_eq!(crate::geometry::geom::bbox(&at), crate::geometry::geom::bbox(&up));
    // Two lines are two columns, the second to the left.
    let two = text_paths("A\nB", 1.0, [0.0, 0.0], &TextStyle { vertical: true, ..Default::default() });
    let (e, _) = crate::geometry::geom::bbox(&two).unwrap();
    assert!(e[0] < c[0] - 1.0);
}

use super::gaps::{KERN_STEP, KERN_STEP_COARSE, LEAST_ADVANCE_SHARE};
use super::installed::find_families;
use super::text_style::LINE_GAP;
use super::*;
use crate::geometry::geom::{NEAR, SAME};
use ab_glyph::Font;

fn bounds(paths: &[Path]) -> ([f64; 2], [f64; 2]) {
    crate::geometry::geom::bbox(paths.iter()).unwrap()
}

#[test]
fn a_single_line_font_draws_open_strokes_at_the_height_asked() {
    let style = TextStyle { font: "Single Line Sans".into(), ..Default::default() };
    let paths = text_paths("HI", 10.0, [0.0, 0.0], &style);
    assert!(!paths.is_empty() && paths.iter().all(|p| !p.closed), "lines for the tool to follow");
    let (lo, hi) = bounds(&paths);
    assert!((hi[1] - lo[1] - 10.0).abs() < SAME && lo[1].abs() < SAME, "a capital is 10 high on the baseline: {lo:?} {hi:?}");
}

#[test]
fn text_lines_up_on_its_point_as_aligned() {
    let left = text_paths("Wood", 1.0, [5.0, 0.0], &TextStyle::default());
    let centre = text_paths("Wood", 1.0, [5.0, 0.0], &TextStyle { align: TextAlign::Centre, ..Default::default() });
    let right = text_paths("Wood", 1.0, [5.0, 0.0], &TextStyle { align: TextAlign::Right, ..Default::default() });
    assert!(bounds(&left).0[0] >= 5.0 - 0.1);
    let (lo, hi) = bounds(&centre);
    assert!(((lo[0] + hi[0]) / 2.0 - 5.0).abs() < 0.1, "centred: {lo:?} {hi:?}");
    assert!(bounds(&right).1[0] <= 5.0 + SAME);
}

#[test]
fn italic_leans_the_letters() {
    let upright = text_paths("I", 1.0, [0.0, 0.0], &TextStyle { font: "Single Line Sans".into(), ..Default::default() });
    let leaning = text_paths("I", 1.0, [0.0, 0.0], &TextStyle { font: "Single Line Sans".into(), italic: true, ..Default::default() });
    let top = |p: &[Path]| p.iter().flat_map(|p| p.pts.iter()).max_by(|a, b| a[1].total_cmp(&b[1])).copied().unwrap();
    assert!((top(&leaning)[0] - top(&upright)[0] - SLANT).abs() < SAME);
}

#[test]
fn text_fitted_to_a_box_fills_it_one_way_and_sits_in_the_middle() {
    let style = TextStyle::default();
    let (at, height) = fit_in_box("Wood", &style, [0.0, 0.0], [10.0, 4.0], 100.0).unwrap();
    let (lo, hi) = bounds(&text_paths("Wood", height, at, &style));
    assert!((hi[0] - lo[0] - 10.0).abs() < NEAR || (hi[1] - lo[1] - 4.0).abs() < NEAR, "fills the box one way: {lo:?} {hi:?}");
    assert!(lo[0] >= -NEAR && hi[0] <= 10.0 + NEAR && lo[1] >= -NEAR && hi[1] <= 4.0 + NEAR, "and stays inside");
    assert!(((lo[0] + hi[0]) / 2.0 - 5.0).abs() < NEAR && ((lo[1] + hi[1]) / 2.0 - 2.0).abs() < NEAR, "centred");
    let (_, half) = fit_in_box("Wood", &style, [0.0, 0.0], [10.0, 4.0], 50.0).unwrap();
    assert!((half - height / 2.0).abs() < SAME);
    assert!(fit_in_box("", &style, [0.0, 0.0], [10.0, 4.0], 100.0).is_none());
}

#[test]
fn a_text_laid_out_in_a_box_keeps_its_margin_and_can_spread_its_letters() {
    let style = TextStyle::default();
    let layout = |margin, spread| BoxLayout { percent: 100.0, margin, spread_letters: spread, centre_across: false };
    // A wide box: the height decides. A normal margin is a tenth of the width each side.
    let (at, height, spacing) = lay_out_in_box("Wood", &style, [0.0, 0.0], [20.0, 4.0], &layout(Margin::Normal, false)).unwrap();
    let (lo, hi) = bounds(&text_paths("Wood", height, at, &style));
    assert!((lo[0] - 2.0).abs() < NEAR, "starts at the margin: {lo:?}");
    assert!((hi[1] - lo[1] - 4.0 * 0.8).abs() < NEAR, "fills the room left up and down: {lo:?} {hi:?}");
    assert!(((lo[1] + hi[1]) / 2.0 - 2.0).abs() < NEAR, "centred up and down");
    assert_eq!(spacing, 1.0);
    // Spread: the same height, the letters further apart until the word reaches the right margin.
    let (at2, height2, spacing2) = lay_out_in_box("Wood", &style, [0.0, 0.0], [20.0, 4.0], &layout(Margin::Normal, true)).unwrap();
    assert!((height2 - height).abs() < SAME && spacing2 > 1.0);
    let spread = TextStyle { spacing: spacing2, ..style.clone() };
    let (lo, hi) = bounds(&text_paths("Wood", height2, at2, &spread));
    assert!((lo[0] - 2.0).abs() < NEAR && (hi[0] - 18.0).abs() < 1e-3, "{lo:?} {hi:?}");
    // Right aligned: it ends at the right margin. A wide margin is a fifth.
    let right = TextStyle { align: TextAlign::Right, ..style.clone() };
    let (at3, height3, _) = lay_out_in_box("Wood", &right, [0.0, 0.0], [20.0, 4.0], &layout(Margin::Wide, false)).unwrap();
    let (_, hi) = bounds(&text_paths("Wood", height3, at3, &right));
    assert!((hi[0] - 16.0).abs() < NEAR, "{hi:?}");
}

#[test]
fn letters_and_lines_spread_as_asked() {
    let plain = TextStyle { font: "Single Line Sans".into(), ..Default::default() };
    let wide = TextStyle { spacing: 1.5, ..plain.clone() };
    let w = |style: &TextStyle| {
        let (lo, hi) = bounds(&text_paths("HHHH", 1.0, [0.0, 0.0], style));
        hi[0] - lo[0]
    };
    assert!(w(&wide) > w(&plain) * 1.2, "{} {}", w(&wide), w(&plain));
    let two = |style: &TextStyle| {
        let (lo, hi) = bounds(&text_paths("H\nH", 1.0, [0.0, 0.0], style));
        hi[1] - lo[1]
    };
    assert!((two(&plain) - (1.0 + LINE_GAP)).abs() < SAME);
    assert!((two(&TextStyle { line_spacing: 2.0, ..plain.clone() }) - 3.0).abs() < SAME);
    // Left as they are, they aren't written in the file.
    let text = serde_json::to_string(&TextStyle::default()).unwrap();
    assert!(!text.contains("spacing"), "{text}");
    let back: TextStyle = serde_json::from_str("{}").unwrap();
    assert_eq!(back, TextStyle::default());
}

#[test]
fn the_fonts_kerning_brings_pairs_together() {
    let font = FontRef::try_from_slice(epaint_default_fonts::UBUNTU_LIGHT).unwrap();
    let kern = font.kern_unscaled(font.glyph_id('A'), font.glyph_id('V'));
    let together = |a: &str| {
        let (lo, hi) = bounds(&text_paths(a, 1.0, [0.0, 0.0], &TextStyle::default()));
        hi[0] - lo[0]
    };
    // Only fonts with kerning pairs move: the built-in one's are taken as it has them.
    if kern < 0.0 {
        assert!(together("AV") < together("AA") + SAME);
    }
    assert!(together("AV") > 0.0);
}

#[test]
fn a_symbol_fonts_letters_are_looked_for_where_windows_keeps_them() {
    assert_eq!(symbol_text("Ab"), "\u{F041}\u{F062}");
    assert_eq!(symbol_text("é"), "é", "only plain letters move");
}

#[test]
fn a_font_in_several_weights_is_written_in_the_one_asked() {
    let dir = std::env::temp_dir().join(format!("burin-weights-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // The same font said to be thin, plain and black.
    let ubuntu = epaint_default_fonts::UBUNTU_LIGHT;
    let table = ubuntu.windows(4).position(|w| w == b"OS/2").unwrap();
    let os2 = u32::from_be_bytes(ubuntu[table + 8..table + 12].try_into().unwrap()) as usize;
    let said = |weights: &[u16]| {
        for weight in weights {
            let mut font = ubuntu.to_vec();
            font[os2 + 4..os2 + 6].copy_from_slice(&weight.to_be_bytes());
            std::fs::write(dir.join(format!("{weight}.ttf")), font).unwrap();
        }
        find_families(std::slice::from_ref(&dir))
    };
    let two = said(&[400, 700]);
    assert!(!two[0].has_weights(), "bold or not says it all");
    let four = said(&[100, 900]);
    assert_eq!(four[0].weights(), [100, 400, 700, 900]);
    assert!(four[0].has_weights());
    for (asked, given) in [(100, "100.ttf"), (NORMAL, "400.ttf"), (500, "400.ttf"), (BOLD, "700.ttf"), (950, "900.ttf")] {
        let (face, leans) = face_of_weight(&four[0], asked, true).unwrap();
        assert!(face.path.ends_with(given) && leans, "{asked}: {face:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Burin's own font has its kerning in the newer table, which only texts that ask for it look at.
#[test]
fn kerning_brings_the_pairs_the_font_says_closer() {
    let wide = |text: &str, kerning: bool| {
        let style = TextStyle { kerning, ..Default::default() };
        let carets = letter_carets(text, 10.0, [0.0, 0.0], &style);
        carets[1].x - carets[0].x
    };
    assert!(wide("AV", true) < wide("AV", false) - 0.1, "{} {}", wide("AV", true), wide("AV", false));
    assert_eq!(wide("HH", true), wide("HH", false), "a pair it says nothing of");
    // A text saved before keeps its letters where they were, and says nothing more in its file.
    let old: TextStyle = serde_json::from_str("{}").unwrap();
    assert!(!old.kerning && !serde_json::to_string(&old).unwrap().contains("kerning"));
}

#[test]
fn letters_that_touch_can_be_one_outline() {
    let style = TextStyle { spacing: 0.7, ..Default::default() };
    let joined = TextStyle { joined: true, ..style.clone() };
    let drawn = |style: &TextStyle, height, at| text_paths("noon", height, at, style);
    let (apart, one) = (drawn(&style, 1.0, [0.0, 0.0]), drawn(&joined, 1.0, [0.0, 0.0]));
    assert!(one.len() < apart.len() && one.iter().all(|p| p.closed), "{} from {}", one.len(), apart.len());
    let ((lo, hi), (lo2, hi2)) = (bounds(&apart), bounds(&one));
    assert!((0..2).all(|k| (lo[k] - lo2[k]).abs() < NEAR && (hi[k] - hi2[k]).abs() < NEAR), "as big as before");
    // The same points wherever it is and whatever its size, so that it is known again.
    let there: Vec<Path> =
        one.iter().map(|p| Path { pts: p.pts.iter().map(|q| [3.0 + q[0] * 25.4, q[1] * 25.4 - 7.0]).collect(), ..p.clone() }).collect();
    assert!(crate::geometry::geom::same_points(&drawn(&joined, 25.4, [3.0, -7.0]), &there, SAME));
    // Lines for the tool to follow have no outlines to join.
    let lines = |joined| text_paths("noon", 1.0, [0.0, 0.0], &TextStyle { joined, font: "Single Line Sans".into(), ..style.clone() });
    assert_eq!(lines(true), lines(false));
}

#[test]
fn the_letters_a_font_lacks_are_said() {
    let missing = |text: &str, font: &str| letters_missing(text, &TextStyle { font: font.into(), ..Default::default() });
    assert_eq!(missing("Cœur à 25 €", ""), "");
    assert_eq!(missing("漢 a 漢字", ""), "漢字", "each once");
    assert_eq!(missing("漢", "Single Line Sans"), "", "written with a question mark or another's");
}

#[test]
fn a_font_added_from_its_file_can_be_written_with() {
    let dir = std::env::temp_dir().join(format!("burin-added-fonts-{}", std::process::id()));
    keep_added_fonts_in(dir.clone());
    let ubuntu = epaint_default_fonts::UBUNTU_LIGHT;
    assert!(add_font("notes.ttf", b"not a font".to_vec()).is_err());
    assert!(add_font("page.woff2", b"wOF2....".to_vec()).unwrap_err().contains("WOFF2"));
    assert!(add_font("cut.ttf", ubuntu[..ubuntu.len() / 3].to_vec()).is_err(), "a damaged file");
    assert!(!dir.exists(), "nothing of those is kept");
    let family = add_font("A font.woff", packed_for_web(ubuntu)).expect("a font");
    assert!(has_font(&family) && dir.join("A font.ttf").exists(), "{family}");
    // Burin's own letters are that font's.
    let written = |font: &str| text_paths("Bois", 1.0, [0.0, 0.0], &TextStyle { font: font.into(), ..Default::default() });
    assert_eq!(written(&family), written(""));
    assert_eq!(std::fs::read(dir.join("A font.ttf")).map(|b| b.len()).ok(), Some(ubuntu.len()));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A font's file packed as web pages have them.
fn packed_for_web(font: &[u8]) -> Vec<u8> {
    let be32 = |at: usize| u32::from_be_bytes(font[at..at + 4].try_into().unwrap()) as usize;
    let count = usize::from(u16::from_be_bytes([font[4], font[5]]));
    let mut out = [b"wOFF", &font[..4], &[0; 4], &font[4..6]].concat();
    out.resize(44, 0);
    let (mut entries, mut tables) = (Vec::new(), Vec::new());
    for i in 0..count {
        let at = 12 + i * 16;
        let table = &font[be32(at + 8)..][..be32(at + 12)];
        let packed = miniz_oxide::deflate::compress_to_vec_zlib(table, 6);
        let data = if packed.len() < table.len() { &packed[..] } else { table };
        entries.extend(&font[at..at + 4]);
        for value in [44 + count * 20 + tables.len(), data.len(), table.len()] {
            entries.extend((value as u32).to_be_bytes());
        }
        entries.extend(&font[at + 4..at + 8]);
        tables.extend(data);
        tables.resize(tables.len().next_multiple_of(4), 0);
    }
    [out, entries, tables].concat()
}

#[test]
fn a_font_files_family_and_style_are_read_from_its_tables() {
    let dir = std::env::temp_dir().join(format!("burin-fonts-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("ubuntu.ttf"), epaint_default_fonts::UBUNTU_LIGHT).unwrap();
    std::fs::write(dir.join("notes.txt"), "not a font").unwrap();
    let found = find_families(std::slice::from_ref(&dir));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].name.starts_with("Ubuntu"), "{}", found[0].name);
    assert!(!found[0].faces[0].italic);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn text_makes_letter_outlines_with_the_asked_height() {
    let t = text_paths("H", 1.0, [0.0, 0.0], &TextStyle::default());
    assert_eq!(t.len(), 1);
    let (lo, hi) = crate::geometry::geom::bbox(&t).unwrap();
    assert!((hi[1] - lo[1] - 1.0).abs() < 0.01, "height {}", hi[1] - lo[1]);
    assert!(lo[1].abs() < 0.01, "sits on the baseline, bottom {}", lo[1]);
    // The letter O has an outer outline and a hole.
    assert_eq!(text_paths("O", 1.0, [0.0, 0.0], &TextStyle::default()).len(), 2);
}
