//! Tests of the numbers of goods.

use super::gs1_data::Gs1Data;
use super::*;

fn readable(kind: CodeKind, text: &str) -> Result<String, CodeError> {
    encoded(kind, text, &CodeOptions::default()).map(|(_, readable)| readable)
}

#[test]
fn data_for_goods_is_joined_as_the_standard_says() {
    let joined = |text: &str| Gs1Data::read(text).map(|d| String::from_utf8(d.joined()).unwrap());
    // After data of several lengths comes a separator, except at the end.
    assert_eq!(joined("(10)ABC123(21)12345").unwrap(), "10ABC123\u{1d}2112345");
    assert_eq!(joined("(01)09501101530003(17)260101(10)ABC").unwrap(), "01095011015300031726010110ABC");
    assert_eq!(joined(" (01)09501101530003 (10)A(B)C ").unwrap(), "010950110153000310A(B)C", "brackets that aren't a number");
    assert_eq!(joined("(3103)001750(90)x").unwrap(), "310300175090x");
    assert_eq!(joined("(420)12345(99)x").unwrap(), "42012345\u{1d}99x");
}

#[test]
fn data_for_goods_is_seen_to() {
    let why = |text: &str| Gs1Data::read(text).err().unwrap();
    for text in ["", "ABC", "01)095", "(1)2", "x(10)ABC", "()", "(01"] {
        assert_eq!(why(text), CodeError::Gs1Form, "{text}");
    }
    for number in ["05", "14", "23", "3106", "3999", "718", "8999"] {
        assert_eq!(why(&format!("({number})123456")), CodeError::Gs1Unknown(number.into()));
    }
    for (text, number) in [
        ("(01)0950110153000", "01"),
        ("(01)0950110153000x", "01"),
        ("(10)", "10"),
        ("(10)123456789012345678901", "10"),
        ("(10)a b", "10"),
        ("(10)é", "10"),
        ("(17)261301", "17"),
        ("(3103)00175", "3103"),
        ("(7007)2601012", "7007"),
        ("(01)é9501101530003", "01"),
    ] {
        assert_eq!(why(text), CodeError::Gs1Value(number.into()), "{text}");
    }
    assert_eq!(why("(01)09501101530004"), CodeError::CheckDigit { right: '3', found: '4' });
}

#[test]
fn a_book_goes_by_its_number() {
    for text in ["978-0-306-40615-7", "0-306-40615-2", "9780306406157", "978030640615"] {
        assert_eq!(readable(CodeKind::Isbn, text).unwrap(), "9780306406157", "{text}");
    }
    assert_eq!(readable(CodeKind::Isbn, "0-8044-2957-X").unwrap(), "9780804429573");
    assert_eq!(readable(CodeKind::Isbn, "9780306406157+54321").unwrap(), "9780306406157 54321");
    assert_eq!(readable(CodeKind::Issn, "2049-3630").unwrap(), "9772049363002");
    assert_eq!(readable(CodeKind::Issn, "2434-561X").unwrap().len(), 13);
    assert_eq!(readable(CodeKind::Ismn, "M-2306-7118-7").unwrap(), "9790230671187");
    assert_eq!(readable(CodeKind::Isbn, "0-306-40615-3"), Err(CodeError::CheckDigit { right: '2', found: '3' }));
    assert_eq!(readable(CodeKind::Isbn, "4006381333931"), Err(CodeError::Form(CodeKind::Isbn)), "not a book");
    assert_eq!(readable(CodeKind::Issn, "12345678901"), Err(CodeError::Form(CodeKind::Issn)));
}

#[test]
fn numbers_of_goods_get_their_check_digit() {
    for (kind, text, whole) in [
        (CodeKind::Sscc, "34012345123456789", "(00)340123451234567895"),
        (CodeKind::Itf14, "1540014128876", "15400141288763"),
        (CodeKind::DataBar, "0950110153000", "(01)09501101530003"),
        (CodeKind::UpcE, "123456", "01234565"),
        (CodeKind::UpcE, "0123456", "01234565"),
        (CodeKind::UpcE, "01234565", "01234565"),
    ] {
        assert_eq!(readable(kind, text).unwrap(), whole, "{kind:?}");
    }
    assert_eq!(readable(CodeKind::UpcE, "01234566"), Err(CodeError::CheckDigit { right: '5', found: '6' }));
    assert_eq!(readable(CodeKind::UpcE, "2123456"), Err(CodeError::Form(CodeKind::UpcE)));
    assert_eq!(readable(CodeKind::DataBarLimited, "2950110153000"), Err(CodeError::Form(CodeKind::DataBarLimited)));
}

#[test]
fn the_small_code_goes_beside_the_other() {
    assert_eq!(readable(CodeKind::Ean13, "4006381333931+12").unwrap(), "4006381333931 12");
    assert_eq!(readable(CodeKind::UpcA, "03600029145+54321").unwrap(), "036000291452 54321");
    assert_eq!(readable(CodeKind::Ean13, "4006381333931+123"), Err(CodeError::Form(CodeKind::Ean5)));
    assert_eq!(readable(CodeKind::Ean13, "4006381333931+"), Err(CodeError::Empty));
    assert_eq!(readable(CodeKind::Ean8, "1234567+12"), Err(CodeError::Character(CodeKind::Ean8, '+')), "the standard has none");
}
