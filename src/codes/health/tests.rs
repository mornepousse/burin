//! Tests of the numbers of medicines and hospital supplies.

use super::*;

fn readable(kind: CodeKind, text: &str) -> Result<String, CodeError> {
    encoded(kind, text, &CodeOptions::default()).map(|(_, readable)| readable)
}

#[test]
fn medicines_get_their_check_digit() {
    for (kind, text, whole) in [
        // The example of the Italian standard.
        (CodeKind::Code32, "02608901", "A026089019"),
        (CodeKind::Code32, "A026089019", "A026089019"),
        (CodeKind::Pzn, "2758089", "PZN - 27580899"),
        (CodeKind::Pzn, "27580899", "PZN - 27580899"),
    ] {
        assert_eq!(readable(kind, text).unwrap(), whole);
    }
    assert_eq!(readable(CodeKind::Pzn, "27580898"), Err(CodeError::CheckDigit { right: '9', found: '8' }));
    assert_eq!(readable(CodeKind::Code32, "123"), Err(CodeError::DigitCount { kind: CodeKind::Code32, with_check: 9, found: 3 }));
}

#[test]
fn a_pharmacode_is_a_number() {
    for (kind, least, most) in [(CodeKind::Pharmacode, 3, 131_070), (CodeKind::Pharmacode2, 4, 64_570_080)] {
        for number in [0, least - 1, most + 1, u32::MAX] {
            assert_eq!(readable(kind, &number.to_string()), Err(CodeError::Range { kind, least, most }));
        }
        assert!(readable(kind, &least.to_string()).is_ok() && readable(kind, &most.to_string()).is_ok());
        assert_eq!(readable(kind, "x"), Err(CodeError::Form(kind)));
        assert_eq!(readable(kind, "99999999999999"), Err(CodeError::Range { kind, least, most }));
    }
}

/// The example of the HIBC standard.
#[test]
fn hospital_supplies_get_their_check_character() {
    assert_eq!(readable(CodeKind::Hibc39, "+A123BJC5D6E71").unwrap(), "*+A123BJC5D6E71G*");
    assert_eq!(readable(CodeKind::HibcQr, "a123bjc5d6e71").unwrap(), "*+A123BJC5D6E71G*");
    for text in ["1ABC", "+", "Aé", "A*"] {
        assert_eq!(readable(CodeKind::Hibc128, text), Err(CodeError::Form(CodeKind::Hibc128)), "{text}");
    }
}
