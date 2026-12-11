//! The languages of the interface. To add one: its file in lang/, and a line here (see lang/README.md).

/// Every language: its short name, its own name for itself, and its file. English first: the code
/// is written in it.
#[rustfmt::skip]
pub(super) const LANGUAGES: &[(&str, &str, &str)] = &[
    ("en", "English", ""),
    ("fr", "Français", include_str!("../../../../lang/fr.po")),
];
