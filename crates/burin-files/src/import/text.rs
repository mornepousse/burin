//! A text file's letters, whichever way the program that wrote it keeps them.

/// The letters of the bytes 0x80 to 0x9F in the old Western character set (Windows 1252).
const WESTERN: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–',
    '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
];

/// A file's text: UTF-8, UTF-16 when the file starts with its mark, else the old Western set.
/// Line ends of old Macintosh files become ordinary ones.
pub(super) fn decoded(bytes: &[u8]) -> String {
    let text = match bytes {
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, u16::from_be_bytes),
        _ => std::str::from_utf8(bytes).map_or_else(|_| bytes.iter().map(|b| western(*b)).collect(), str::to_string),
    };
    if text.contains('\r') && !text.contains('\n') {
        text.replace('\r', "\n")
    } else {
        text
    }
}

fn utf16(bytes: &[u8], word: fn([u8; 2]) -> u16) -> String {
    let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|b| word(*b)).collect();
    String::from_utf16_lossy(&units)
}

fn western(byte: u8) -> char {
    match byte {
        0x80..=0x9F => WESTERN[byte as usize - 0x80],
        _ => byte as char,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_come_out_right_however_they_are_kept() {
        let wide: Vec<u8> = "été".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(decoded(&[&[0xFF, 0xFE][..], &wide].concat()), "été");
        assert_eq!(decoded("été".as_bytes()), "été");
        assert_eq!(decoded(b"\xE9t\xE9 \x80"), "été €");
        assert_eq!(decoded(b"\xEF\xBB\xBFa\rb"), "a\nb");
    }
}
