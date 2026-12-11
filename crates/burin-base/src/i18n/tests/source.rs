//! Reads the program's own code, for the texts in it.

use std::path::{Path, PathBuf};

/// A piece of Rust code. Comments aren't kept.
#[derive(Debug, PartialEq, Clone)]
pub(super) enum Token {
    Word(String),
    Text(String),
    Sign(char),
}

/// One file of code.
pub(super) struct Source {
    /// Where it is, from src/ for the program, from crates/ and without its src/ for another crate:
    /// `ui/help.rs`, `burin-base/formula/mod.rs`.
    pub(super) path: String,
    pub(super) tokens: Vec<Token>,
}

/// Every file of the program and its crates, without the tests and the languages themselves.
pub(super) fn sources() -> Vec<Source> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let program = crates.parent().unwrap().join("src");
    let mut files = code_in(&program, "");
    for entry in std::fs::read_dir(crates).unwrap() {
        let folder = entry.unwrap();
        files.extend(code_in(&folder.path().join("src"), &format!("{}/", folder.file_name().to_string_lossy())));
    }
    files
        .into_iter()
        .filter(|(path, _)| !path.starts_with("burin-base/i18n/") && !path.contains("tests") && !path.contains("monkey"))
        .map(|(path, file)| Source { path, tokens: without_tests(tokens(&std::fs::read_to_string(file).unwrap())) })
        .collect()
}

/// The code of one crate: each file, and its name from the crate's src/ after `before`.
fn code_in(root: &Path, before: &str) -> Vec<(String, PathBuf)> {
    let mut files = Vec::new();
    code_files(root, &mut files);
    assert!(!files.is_empty(), "no code in {}", root.display());
    let name = |file: &Path| format!("{before}{}", file.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"));
    files.into_iter().map(|file| (name(&file), file)).collect()
}

fn code_files(folder: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            code_files(&path, files);
        } else if path.extension().is_some_and(|e| e == "rs") {
            files.push(path);
        }
    }
}

/// The code up to its tests, which come last.
fn without_tests(mut tokens: Vec<Token>) -> Vec<Token> {
    let tests = self::tokens("#[cfg(test)] mod tests {");
    if let Some(at) = tokens.windows(tests.len()).position(|w| w == tests) {
        tokens.truncate(at);
    }
    tokens
}

/// The place after the bracket that closes the one opened at `open`.
pub(super) fn closing(tokens: &[Token], open: usize) -> usize {
    let mut depth = 0;
    for (i, token) in tokens.iter().enumerate().skip(open) {
        match token {
            Token::Sign('(' | '[' | '{') => depth += 1,
            Token::Sign(')' | ']' | '}') => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return i + 1;
        }
    }
    tokens.len()
}

fn tokens(code: &str) -> Vec<Token> {
    let letters: Vec<char> = code.chars().collect();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < letters.len() {
        let next = letters.get(i + 1).copied().unwrap_or(' ');
        match letters[i] {
            c if c.is_whitespace() => i += 1,
            '/' if next == '/' => i = end_of_line(&letters, i),
            '/' if next == '*' => i = end_of_comment(&letters, i),
            '"' => i = text(&letters, i, &mut out),
            'r' if next == '"' || (next == '#' && matches!(letters.get(i + 2), Some('"' | '#'))) => i = raw_text(&letters, i, &mut out),
            '\'' => i = letter(&letters, i),
            c if c.is_alphanumeric() || c == '_' => {
                let end = (i..letters.len()).find(|k| !(letters[*k].is_alphanumeric() || letters[*k] == '_')).unwrap_or(letters.len());
                out.push(Token::Word(letters[i..end].iter().collect()));
                // A text of bytes is no text for the person.
                let bytes = matches!(&letters[i..end], ['b'] | ['b', 'r']) && letters.get(end) == Some(&'"');
                i = if bytes { text(&letters, end, &mut Vec::new()) } else { end };
            }
            c => {
                out.push(Token::Sign(c));
                i += 1;
            }
        }
    }
    out
}

fn end_of_line(letters: &[char], from: usize) -> usize {
    (from..letters.len()).find(|k| letters[*k] == '\n').unwrap_or(letters.len())
}

fn end_of_comment(letters: &[char], from: usize) -> usize {
    (from + 2..letters.len()).find(|k| letters[*k] == '/' && letters[*k - 1] == '*').map_or(letters.len(), |k| k + 1)
}

/// A text between quotes that starts at `from`; the place after it.
fn text(letters: &[char], from: usize, out: &mut Vec<Token>) -> usize {
    let (mut said, mut i) = (String::new(), from + 1);
    while i < letters.len() && letters[i] != '"' {
        if letters[i] != '\\' {
            said.push(letters[i]);
            i += 1;
            continue;
        }
        match letters.get(i + 1) {
            Some('n') => said.push('\n'),
            Some('t') => said.push('\t'),
            Some('u') => {
                let end = (i..letters.len()).find(|k| letters[*k] == '}').unwrap_or(i + 1);
                let number: String = letters[i + 3..end].iter().collect();
                said.extend(u32::from_str_radix(&number, 16).ok().and_then(char::from_u32));
                i = end + 1;
                continue;
            }
            // The text goes on at the first letter of the next line.
            Some('\n') => {
                i = (i + 1..letters.len()).find(|k| !letters[*k].is_whitespace()).unwrap_or(letters.len());
                continue;
            }
            Some(other) => said.push(*other),
            None => {}
        }
        i += 2;
    }
    out.push(Token::Text(said));
    i + 1
}

/// A text as `r#"..."#`.
fn raw_text(letters: &[char], from: usize, out: &mut Vec<Token>) -> usize {
    let hashes = letters[from + 1..].iter().take_while(|c| **c == '#').count();
    let start = from + 2 + hashes;
    let closes = |k: &usize| letters[*k] == '"' && letters[*k + 1..].iter().take_while(|c| **c == '#').count() >= hashes;
    let end = (start..letters.len()).find(closes).unwrap_or(letters.len());
    out.push(Token::Text(letters[start.min(end)..end].iter().collect()));
    end + 1 + hashes
}

/// A letter in quotes, or the name of a lifetime; the place after it.
fn letter(letters: &[char], from: usize) -> usize {
    match letters.get(from + 1) {
        Some('\\') => (from + 3..letters.len()).find(|k| letters[*k] == '\'').map_or(letters.len(), |k| k + 1),
        _ if letters.get(from + 2) == Some(&'\'') => from + 3,
        _ => from + 1,
    }
}

#[test]
fn code_is_read_for_its_texts() {
    let code = r##"fn a<'a>(x: &'a str) { // "no"
        /* "no" */ tr("one \"two\" \
           three"); let c = ['"', '\'', '\u{41}']; r#"raw "x""#; b"bytes"; "é\u{e9}\n" }"##;
    let texts: Vec<Token> = tokens(code).into_iter().filter(|t| matches!(t, Token::Text(_))).collect();
    assert_eq!(texts, ["one \"two\" three", "raw \"x\"", "éé\n"].map(|t| Token::Text(t.into())));
}
