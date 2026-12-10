//! Tests of QR codes and Data Matrix: each is read back from the picture of its outlines.

use super::*;

fn read_back(text: &str, options: &CodeOptions, look: &CodeLook) -> Option<String> {
    let shapes = Symbol::new(CodeKind::Qr, text, options).unwrap().shapes(look).unwrap();
    let picture = Picture::of_outlines(&shapes);
    // Cut dark material shows light where it is cut.
    if look.inverted { picture.inverted() } else { picture }.read_qr()
}

#[test]
fn a_qr_code_reads_back() {
    let long = "All the words of a label, again and again. ".repeat(20);
    for text in
        ["1", "0123456789012345", "A-0007", "HTTPS://EXAMPLE.ORG/A", "https://example.org/é?x=1", "Été à Noël, 木 🪵", "a\nb", &long]
    {
        for correction in Correction::ALL {
            let options = CodeOptions { correction, ..Default::default() };
            assert_eq!(read_back(text, &options, &QUIET).as_deref(), Some(text), "{correction:?}");
        }
        assert_eq!(read_back(text, &CodeOptions::default(), &INVERTED).as_deref(), Some(text), "inverted");
    }
}

#[test]
fn a_qr_code_is_as_small_as_its_text_allows() {
    let across = |text: &str, correction: Correction| {
        Symbol::new(CodeKind::Qr, text, &CodeOptions { correction, ..Default::default() }).unwrap().columns()
    };
    // The capacities of the smallest version: digits, capitals and bytes.
    for (correction, digits, capitals, bytes) in
        [(Correction::Low, 41, 25, 17), (Correction::Medium, 34, 20, 14), (Correction::Quartile, 27, 16, 11), (Correction::High, 17, 10, 7)]
    {
        for (sign, most) in [("7", digits), ("A", capitals), ("a", bytes)] {
            assert_eq!(across(&sign.repeat(most), correction), 21, "{correction:?} {sign}");
            assert_eq!(across(&sign.repeat(most + 1), correction), 25, "{correction:?} {sign}");
        }
    }
}

#[test]
fn a_text_too_long_for_the_largest_version_is_refused() {
    let options = CodeOptions { largest_version: 2, ..Default::default() };
    assert!(Symbol::new(CodeKind::Qr, &"a".repeat(26), &options).is_ok());
    assert_eq!(Symbol::new(CodeKind::Qr, &"a".repeat(27), &options), Err(CodeError::TooLong));
    for kind in [CodeKind::Qr, CodeKind::DataMatrix] {
        assert_eq!(refused(kind, &"a".repeat(5000)), CodeError::TooLong);
        assert_eq!(refused(kind, &"a".repeat(1_000_000)), CodeError::TooLong);
        assert_eq!(refused(kind, " "), CodeError::Empty);
    }
}

/// The codes of a series are all as large as the one of the longest text.
#[test]
fn a_code_is_made_as_large_as_asked() {
    for kind in CodeKind::ALL.into_iter().filter(|k| k.size_is_a_choice()) {
        let small = symbol(kind, kind.sample()).columns();
        for wanted in [0, small, small + 1, small + 9, 1000] {
            let options = CodeOptions { smallest_columns: wanted, ..Default::default() };
            let columns = Symbol::new(kind, kind.sample(), &options).unwrap().columns();
            assert!(columns >= small && (columns >= wanted || wanted == 1000), "{kind:?}: {columns} for {wanted}");
            assert!(columns == small || wanted > small, "{kind:?}: {columns} for {wanted}");
        }
    }
    let options = CodeOptions { smallest_columns: 33, ..Default::default() };
    assert_eq!(read_back("A-0007", &options, &QUIET).as_deref(), Some("A-0007"));
}

#[test]
fn a_data_matrix_reads_back() {
    for text in ["A-0007", "0123456789", "https://example.org/a?b=c", &"long text, ".repeat(40)] {
        let shapes = symbol(CodeKind::DataMatrix, text).shapes(&PLAIN).unwrap();
        assert_eq!(shapes.width, shapes.height, "square");
        let rows = Picture::of_outlines(&shapes).squares(shapes.module);
        let dots: Vec<bool> = rows.concat();
        let read = datamatrix::DataMatrix::decode(&dots, rows[0].len()).unwrap();
        assert_eq!(String::from_utf8(read).unwrap(), text);
        assert!(rows.iter().all(|r| r[0]) && rows.last().unwrap().iter().all(|d| *d), "solid on the left and below");
    }
}

/// The example of the standard (ISO/IEC 16022): 123456, its three signs and its five that check them.
#[test]
fn the_standards_data_matrix_has_the_signs_published() {
    let code = datamatrix::DataMatrix::encode_str("123456", datamatrix::SymbolList::default().enforce_square()).unwrap();
    assert_eq!(code.codewords(), [142, 164, 186, 114, 25, 5, 88, 102]);
    assert_eq!(symbol(CodeKind::DataMatrix, "123456").columns(), 10);
}
