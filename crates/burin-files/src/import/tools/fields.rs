//! The names a column or a key may have, in English and in French, and what each holds.

use super::types::Field;

/// Each name, written as `normalized` gives it, and what it holds. A column is known by its
/// whole name, or by one of these followed by more words ("diameter mm"), the longest first.
const NAMES: &[(&str, Field)] = &[
    ("name", Field::Name),
    ("nom", Field::Name),
    ("tool name", Field::Name),
    ("nom de l outil", Field::Name),
    ("nom outil", Field::Name),
    ("description", Field::Name),
    ("designation", Field::Name),
    ("libelle", Field::Name),
    ("type", Field::Kind),
    ("kind", Field::Kind),
    ("tool type", Field::Kind),
    ("type d outil", Field::Kind),
    ("type outil", Field::Kind),
    ("categorie", Field::Kind),
    ("diameter", Field::Diameter),
    ("diametre", Field::Diameter),
    ("dia", Field::Diameter),
    ("d", Field::Diameter),
    ("dc", Field::Diameter),
    ("tool diameter", Field::Diameter),
    ("cutting diameter", Field::Diameter),
    ("diametre de coupe", Field::Diameter),
    ("tip diameter", Field::TipDiameter),
    ("flat diameter", Field::TipDiameter),
    ("diametre de pointe", Field::TipDiameter),
    ("diametre pointe", Field::TipDiameter),
    ("angle", Field::Angle),
    ("included angle", Field::Angle),
    ("angle inclus", Field::Angle),
    ("v angle", Field::Angle),
    ("angle v", Field::Angle),
    ("angle du v", Field::Angle),
    ("taper angle", Field::HalfAngle),
    ("half angle", Field::HalfAngle),
    ("ta", Field::HalfAngle),
    ("demi angle", Field::HalfAngle),
    ("flutes", Field::Flutes),
    ("number of flutes", Field::Flutes),
    ("flute count", Field::Flutes),
    ("nof", Field::Flutes),
    ("dents", Field::Flutes),
    ("nombre de dents", Field::Flutes),
    ("nb dents", Field::Flutes),
    ("levres", Field::Flutes),
    ("nombre de levres", Field::Flutes),
    ("z", Field::Flutes),
    ("flute length", Field::FluteLength),
    ("cutting length", Field::FluteLength),
    ("length of cut", Field::FluteLength),
    ("lcf", Field::FluteLength),
    ("length", Field::FluteLength),
    ("longueur", Field::FluteLength),
    ("longueur de coupe", Field::FluteLength),
    ("longueur utile", Field::FluteLength),
    ("overall length", Field::Ignored),
    ("longueur totale", Field::Ignored),
    ("oal", Field::Ignored),
    ("diameter offset", Field::Ignored),
    ("length offset", Field::Ignored),
    ("corner radius", Field::CornerRadius),
    ("re", Field::CornerRadius),
    ("rayon", Field::CornerRadius),
    ("rayon de coin", Field::CornerRadius),
    ("rayon d angle", Field::CornerRadius),
    ("stepdown", Field::Stepdown),
    ("step down", Field::Stepdown),
    ("pass depth", Field::Stepdown),
    ("depth per pass", Field::Stepdown),
    ("passe", Field::Stepdown),
    ("profondeur de passe", Field::Stepdown),
    ("ap", Field::Stepdown),
    ("stepover", Field::Stepover),
    ("step over", Field::Stepover),
    ("pas", Field::Stepover),
    ("pas lateral", Field::Stepover),
    ("ae", Field::Stepover),
    ("feed", Field::Feed),
    ("feed rate", Field::Feed),
    ("feedrate", Field::Feed),
    ("avance", Field::Feed),
    ("vitesse d avance", Field::Feed),
    ("vf", Field::Feed),
    ("v f", Field::Feed),
    ("f", Field::Feed),
    ("feed per tooth", Field::Ignored),
    ("feed per revolution", Field::Ignored),
    ("avance par dent", Field::Ignored),
    ("fz", Field::Ignored),
    ("f z", Field::Ignored),
    ("f n", Field::Ignored),
    ("plunge", Field::Plunge),
    ("plunge rate", Field::Plunge),
    ("plunge feed", Field::Plunge),
    ("plongee", Field::Plunge),
    ("vitesse de plongee", Field::Plunge),
    ("avance plongee", Field::Plunge),
    ("avance de plongee", Field::Plunge),
    ("v f plunge", Field::Plunge),
    ("spindle", Field::Spindle),
    ("spindle speed", Field::Spindle),
    ("rpm", Field::Spindle),
    ("speed", Field::Spindle),
    ("vitesse de broche", Field::Spindle),
    ("vitesse broche", Field::Spindle),
    ("vitesse de rotation", Field::Spindle),
    ("tr min", Field::Spindle),
    ("n", Field::Spindle),
    ("s", Field::Spindle),
    ("number", Field::Number),
    ("tool number", Field::Number),
    ("numero", Field::Number),
    ("numero d outil", Field::Number),
    ("num", Field::Number),
    ("no", Field::Number),
    ("t", Field::Number),
    ("units", Field::Units),
    ("unit", Field::Units),
    ("unite", Field::Units),
    ("unites", Field::Units),
    ("notes", Field::Notes),
    ("note", Field::Notes),
    ("comment", Field::Notes),
    ("comments", Field::Notes),
    ("commentaire", Field::Notes),
    ("commentaires", Field::Notes),
    ("remarque", Field::Notes),
];

/// What a column or key named so holds, if Burin knows it.
pub(super) fn field_of(name: &str) -> Option<Field> {
    let name = normalized(name);
    if name.is_empty() {
        return None;
    }
    if let Some((_, f)) = NAMES.iter().find(|(n, _)| *n == name) {
        return Some(*f);
    }
    NAMES
        .iter()
        .filter(|(n, _)| name.strip_prefix(n).is_some_and(|rest| rest.starts_with(' ')))
        .max_by_key(|(n, _)| n.len())
        .map(|(_, f)| *f)
}

/// The unit a column's name says its numbers are in: Some(true) for millimetres, Some(false)
/// for inches.
pub(super) fn unit_in_name(name: &str) -> Option<bool> {
    let name = normalized(name);
    let words: Vec<&str> = name.split(' ').skip(1).collect();
    if words.iter().any(|w| matches!(*w, "mm" | "millimetres" | "millimeters" | "mmpm")) {
        Some(true)
    } else if words.iter().any(|w| matches!(*w, "in" | "inch" | "inches" | "pouce" | "pouces" | "ipm")) {
        Some(false)
    } else {
        None
    }
}

/// A name in small letters without accents, words split where a capital starts one
/// ("fluteLength") and only letters, digits and single spaces left.
pub(super) fn normalized(name: &str) -> String {
    let name = name.replace("n°", "numero ").replace("N°", "numero ").replace("nº", "numero ").replace('#', " numero ");
    let mut out = String::new();
    let mut last_small = false;
    for c in name.chars() {
        if c.is_uppercase() && last_small {
            out.push(' ');
        }
        last_small = c.is_lowercase();
        for small in c.to_lowercase() {
            let plain = without_accent(small);
            out.push(if plain.is_alphanumeric() { plain } else { ' ' });
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A letter without its accent.
fn without_accent(c: char) -> char {
    match c {
        'à' | 'â' | 'ä' | 'á' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' | 'í' => 'i',
        'ô' | 'ö' | 'ó' => 'o',
        'ù' | 'û' | 'ü' | 'ú' => 'u',
        'ç' => 'c',
        other => other,
    }
}
