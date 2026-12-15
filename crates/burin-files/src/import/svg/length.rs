//! Lengths as SVG writes them, with their unit, and what a dot is worth in the program that wrote them.

use crate::import::{SizeDoubt, Weight};

/// Dots in an inch by the standard.
const STANDARD_DOTS: f64 = 96.0;
/// How far in the file a comment may name the program that wrote it, in bytes.
const HEAD: usize = 2000;
/// What the attributes of that program are named under.
pub(super) const INKSCAPE: &str = "http://www.inkscape.org/namespaces/inkscape";

/// How many dots (the unit of a number with none) the program that wrote the file counts in an
/// inch. The standard says 96; Adobe Illustrator counts 72, and Inkscape counted 90 before its
/// version 0.92.
pub(super) fn dots_per_inch(text: &str, root: roxmltree::Node) -> f64 {
    let head = &text.as_bytes()[..text.len().min(HEAD)];
    let says = |words: &[u8]| head.windows(words.len()).any(|w| w == words);
    if says(b"Generator: Adobe Illustrator") {
        return 72.0;
    }
    let version = root.attribute((INKSCAPE, "version")).and_then(|v| {
        let mut parts = v.split(|c: char| !c.is_ascii_digit());
        Some((parts.next()?.parse::<u32>().ok()?, parts.next()?.parse::<u32>().ok()?))
    });
    match version {
        Some(v) if v < (0, 92) => 90.0,
        _ => STANDARD_DOTS,
    }
}

/// A length in dots; a share of `whole` when it is a percentage.
pub(super) fn length(text: &str, whole: f64, per_inch: f64) -> Option<f64> {
    let text = text.trim();
    let split = text.find(|c: char| c.is_ascii_alphabetic() && !matches!(c, 'e' | 'E') || c == '%').unwrap_or(text.len());
    // An `e` is of the number (1e3) or begins `em` and `ex`.
    let split = if text[..split].ends_with(['e', 'E']) { split - 1 } else { split };
    let value: f64 = text[..split].trim().parse().ok()?;
    Some(
        value
            * match text[split..].trim() {
                "" | "px" => 1.0,
                "mm" => per_inch / 25.4,
                "cm" => per_inch / 2.54,
                "Q" | "q" => per_inch / 101.6,
                "in" => per_inch,
                "pt" => per_inch / 72.0,
                "pc" => per_inch / 6.0,
                "em" | "rem" => 16.0,
                "ex" => 8.0,
                "%" => whole / 100.0,
                _ => return None,
            },
    )
}

/// Whether a length says a real size: it is in millimetres or the like.
pub(super) fn is_real(text: &str) -> bool {
    ["mm", "cm", "in", "pt", "pc"].iter().any(|unit| text.trim().ends_with(unit))
}

/// What to say of a drawing that gives no real size, read at `dots` to the inch.
pub(super) fn doubt(dots: f64, units_per_inch: f64) -> SizeDoubt {
    let said = tf!("The file doesn't say its real size: it was counted at {} dots to the inch.", dots);
    let mut choices: Vec<(String, f64)> =
        [96.0, 90.0, 72.0].into_iter().map(|d| (tf!("{} dots to the inch", d), units_per_inch / d)).collect();
    choices.push((burin_base::i18n::tr("1 dot = 1 mm").to_string(), units_per_inch / 25.4));
    // Another count than the standard's is a thing to look at.
    let weight = if dots == STANDARD_DOTS { Weight::Slight } else { Weight::Real };
    SizeDoubt::new(said, weight, choices, units_per_inch / dots)
}
