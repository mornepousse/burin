//! What separates the columns of the plates' data.

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Separator {
    Comma,
    Tab,
    Semicolon,
    Space,
}

impl Separator {
    pub(super) fn split(self, line: &str) -> Vec<String> {
        let parts: Vec<&str> = match self {
            Separator::Comma => line.split(',').collect(),
            Separator::Tab => line.split('\t').collect(),
            Separator::Semicolon => line.split(';').collect(),
            Separator::Space => line.split_whitespace().collect(),
        };
        parts.iter().map(|p| p.trim().trim_matches('"').to_string()).collect()
    }
}
