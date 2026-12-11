//! Tests of the codes of the post.

use super::super::drawing::RowHeight;
use super::*;

fn readable(kind: CodeKind, text: &str) -> Result<String, CodeError> {
    encoded(kind, text).map(|(_, readable)| readable)
}

#[test]
fn parcels_get_their_check_digit() {
    for (kind, text, whole) in [
        // The example of the Universal Postal Union's standard.
        (CodeKind::ParcelNumber, "EE 876543216 CH", "EE876543216CH"),
        (CodeKind::ParcelNumber, "ee87654321ch", "EE876543216CH"),
        (CodeKind::Leitcode, "21348.075.016.40", "21348075016401"),
        (CodeKind::Identcode, "56.310 243.031", "563102430313"),
    ] {
        assert_eq!(readable(kind, text).unwrap(), whole);
        assert_eq!(readable(kind, whole).unwrap(), whole);
    }
    assert_eq!(readable(CodeKind::Identcode, "563102430314"), Err(CodeError::CheckDigit { right: '3', found: '4' }));
    for text in ["E1876543216CH", "EE87654321", "ÉE87654321CH", "EE8765432166CH"] {
        assert_eq!(readable(CodeKind::ParcelNumber, text), Err(CodeError::Form(CodeKind::ParcelNumber)), "{text}");
    }
}

#[test]
fn bars_reach_up_and_down() {
    for (kind, text, rows) in [(CodeKind::RoyalMail, "BX11LT1A", 3), (CodeKind::Postnet, "12345", 2), (CodeKind::JapanPost, "263-0023", 3)]
    {
        let (drawing, _) = encoded(kind, text).unwrap();
        let super::super::drawing::Drawing::Rows(cells, heights) = drawing else { panic!("{kind:?}") };
        assert_eq!((cells.rows(), heights.len()), (rows, rows));
        let whole: f64 = heights.iter().map(|h| if let RowHeight::Share(s) = h { *s } else { 0.0 }).sum();
        assert_eq!(whole, 1.0);
        for c in 0..cells.columns() {
            // Each bar has the part they all have, with a gap after it.
            let all_have = if rows == 2 { 1 } else { rows / 2 };
            assert_eq!(cells.is_dark(c, all_have), c % 2 == 0, "{kind:?} {c}");
        }
    }
}

#[test]
fn the_post_says_what_it_takes() {
    for (kind, text) in [
        (CodeKind::Postnet, "1234"),
        (CodeKind::Planet, "12345"),
        (CodeKind::IntelligentMail, "01234567094987654321-1"),
        (CodeKind::AustraliaPost, "1234567"),
        (CodeKind::RoyalMail, "É"),
    ] {
        assert_eq!(readable(kind, text), Err(CodeError::Form(kind)), "{kind:?}");
    }
}
