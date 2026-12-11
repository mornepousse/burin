//! Tests of reading text blocks.

use super::local_job;
use crate::files::import::crv3d::bytes::u32_at;
use crate::files::import::crv3d::read;
use crate::files::import::crv3d::text_blocks::{text_block_starts, text_blocks};
use crate::geometry::geom::Path;
use std::collections::HashSet;

/// The person's flat V-Carve test: the word "test" typed in Times New Roman, kept as a text
/// block. Its letters land where the saved moves reach: from 71.051 to 344.405 across and
/// up to 275.273 (the file stays out of the repository; without it the test says it was skipped).
#[test]
fn a_text_block_is_read_as_its_letters_where_the_file_puts_them() {
    let Some(file) = local_job("vcarve-plat.crv3d") else { return };
    let bytes = std::fs::read(file).unwrap();
    let p = read(&bytes).unwrap();
    assert_eq!(p.texts.len(), 1);
    // t, e (outside and its hole), s, t.
    assert_eq!(p.shapes.len(), 5);
    assert!(p.shapes.iter().all(|(_, s)| s.closed));
    let paths: Vec<Path> = p.shapes.iter().map(|(_, s)| s.clone()).collect();
    let (lo, hi) = crate::geometry::geom::bbox(&paths).unwrap();
    assert!((lo[0] - 71.051).abs() < 0.01 && (hi[0] - 344.405).abs() < 0.01 && (hi[1] - 275.273).abs() < 0.01, "{lo:?} {hi:?}");
    // The tool is an inch one: 1.25 inch.
    let tool = p.toolpaths.iter().find_map(|t| t.tool.clone()).unwrap();
    assert!((tool.dia - 31.75).abs() < crate::geometry::geom::SAME, "{}", tool.dia);
}

/// A text block of 18 lines (an 18-line text job of the person's, a single-line font): the lines go
/// down from the first, 1.5 font sizes apart, each starting at the box's left margin.
#[test]
fn a_text_block_of_several_lines_is_read_line_under_line() {
    let Some(file) = local_job("texte-18-lignes.crv3d") else { return };
    let bytes = std::fs::read(file).unwrap();
    let p = read(&bytes).unwrap();
    // The 18-line block, and eight small labels the job also has (brought in by the class's
    // number: they were missing before, the job's preview shows them all).
    assert_eq!(p.texts.len(), 9);
    let first = text_blocks(&bytes)[0].0;
    let paths: Vec<Path> = p.shapes.iter().zip(&p.marks).filter(|(_, m)| **m == first).map(|((_, s), _)| s.clone()).collect();
    assert_eq!(paths.len(), 260);
    let (lo, hi) = crate::geometry::geom::bbox(&paths).unwrap();
    // The left margin (40 of the 400 box, through the block's ×0.3311 and +134.05), and 18
    // lines: 17 pitches of 1.5 × 12.066 plus a digit's height, through the same scale.
    assert!((lo[0] - (134.0501 + 40.0 * 0.33113)).abs() < 0.05, "{lo:?}");
    let tall = (17.0 * 1.5 * 12.066365 + 12.066365) * 0.33113;
    assert!(((hi[1] - lo[1]) - tall).abs() < 1.0, "{} against {tall}", hi[1] - lo[1]);
}

/// A job with four texts: the archive names the text block's class (and its base line's)
/// only for the first; the other three come by the class's number. All four are read, each
/// on its own, with its letters.
#[test]
fn every_text_block_is_read_not_only_the_first() {
    let Some(file) = local_job("quatre-textes.crv3d") else { return };
    let bytes = std::fs::read(file).unwrap();
    assert_eq!(text_block_starts(&bytes).len(), 4);
    let blocks = text_blocks(&bytes);
    assert_eq!(blocks.len(), 4, "every text");
    let marks: HashSet<[u8; 16]> = blocks.iter().map(|b| b.0).collect();
    assert_eq!(marks.len(), 4, "each its own");
    for (_, _, paths, _) in &blocks {
        assert!(paths.len() >= 4, "letters: {}", paths.len());
        let (lo, hi) = crate::geometry::geom::bbox(paths).unwrap();
        assert!(hi[0] - lo[0] > 10.0 && hi[0] - lo[0] < 300.0 && hi[1] - lo[1] < 100.0, "a line of text: {lo:?} {hi:?}");
    }
    let p = read(&bytes).unwrap();
    assert_eq!(p.texts.len(), 4);
}

/// A big job with 25 texts and 65 dimensions, whose numbers are text blocks too: every block is
/// read as a line of letters, and only the texts are kept as shapes.
#[test]
fn texts_are_read_and_dimensions_are_not_taken_for_texts() {
    let Some(file) = local_job("textes-et-cotes.crv3d") else { return };
    let bytes = std::fs::read(file).unwrap();
    let blocks = text_blocks(&bytes);
    let sizes: Vec<(usize, [f64; 2])> = blocks
        .iter()
        .map(|b| (b.2.len(), crate::geometry::geom::bbox(&b.2).map_or([0.0; 2], |(lo, hi)| [hi[0] - lo[0], hi[1] - lo[1]])))
        .collect();
    assert_eq!(blocks.len(), 90, "{sizes:?}");
    assert!(sizes.iter().all(|(n, [w, h])| *n >= 3 && *w > 10.0 && *h > 10.0), "each a line of letters: {sizes:?}");
    // The dimensions' numbers have no layer of their own: they go on their dimension's
    // ("Dimensions"), the 25 texts on theirs.
    let p = read(&bytes).unwrap();
    assert_eq!(p.texts.len(), 90);
    let dims = p.layers.iter().position(|l| l.name == "Dimensions").unwrap();
    let on_dims = p.texts.iter().filter(|m| p.shapes.iter().zip(&p.marks).any(|((l, _), k)| k == *m && *l == dims)).count();
    assert_eq!(on_dims, 65);
    // The texts' settings (`_txtblkIsOnCurve`...) look like layer records but aren't: only
    // the job's own layers hold shapes.
    let names: Vec<&str> = p.layers.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["Couche 1", "Dimensions", "decoupe", "contenu"]);
}

/// The same job with its text set to the right (1), then centred (2): each line sits against
/// the base line's end (40 to 360 of the box), then in its middle.
#[test]
fn lines_of_text_are_aligned_as_the_block_says() {
    let Some(file) = local_job("texte-18-lignes.crv3d") else { return };
    let mut bytes = std::fs::read(file).unwrap();
    let name: Vec<u8> = "_txtAL_text_justify".encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let at = bytes.windows(name.len()).position(|w| w == name.as_slice()).unwrap() + name.len();
    assert_eq!(u32_at(&bytes, at), Some(1));
    let (scale, shift) = (0.331133, 134.0501);
    for (value, check) in [(2u32, "centre"), (1, "right")] {
        bytes[at + 4..at + 8].copy_from_slice(&value.to_le_bytes());
        let p = read(&bytes).unwrap();
        let first = text_blocks(&bytes)[0].0;
        let paths: Vec<Path> = p.shapes.iter().zip(&p.marks).filter(|(_, m)| **m == first).map(|((_, s), _)| s.clone()).collect();
        assert_eq!(paths.len(), 260);
        let (lo, hi) = crate::geometry::geom::bbox(&paths).unwrap();
        match check {
            "centre" => assert!(((lo[0] + hi[0]) / 2.0 - (shift + 200.0 * scale)).abs() < 0.3, "{lo:?} {hi:?}"),
            _ => assert!((hi[0] - (shift + 360.0 * scale)).abs() < 0.3, "{lo:?} {hi:?}"),
        }
    }
}
