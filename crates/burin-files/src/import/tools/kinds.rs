//! The kind of a tool from the words a file names it with, in English or in French.

use super::fields::normalized;
use burin_model3d::relief::ToolKind;

/// Words of the tools Burin doesn't cut with: they are left out rather than taken for an end mill.
const OTHER_TOOLS: [&str; 17] = [
    "thread", "filet", "filetage", "tap", "taraud", "dovetail", "aronde", "lollipop", "form", "probe", "palpeur", "holder", "porte",
    "reamer", "alesoir", "saw", "scie",
];

/// Words of end mills, flat or with rounded corners, once the other kinds are ruled out.
const END_MILLS: [&str; 21] = [
    "end",
    "endmill",
    "flat",
    "bull",
    "torus",
    "radius",
    "square",
    "droite",
    "plate",
    "fraise",
    "mill",
    "cutter",
    "slot",
    "rainurer",
    "compression",
    "spiral",
    "upcut",
    "downcut",
    "face",
    "surfacage",
    "em",
];

/// The kind named, if Burin has it. A bull nose (end mill with rounded corners) is an end mill.
pub(super) fn kind_named(text: &str) -> Option<ToolKind> {
    let n = normalized(text);
    let words: Vec<&str> = n.split(' ').collect();
    let has = |w: &str| n.contains(w);
    let word = |w: &str| words.contains(&w);
    if has("ball") || has("boule") || has("hemispher") || has("spheri") {
        Some(ToolKind::BallNose)
    } else if has("drill") || has("foret") || has("percage") || has("percer") {
        Some(ToolKind::Drill)
    } else if has("engrav") || has("gravure") || has("graver") || has("graveur") {
        Some(ToolKind::Engraving)
    } else if has("vbit") || has("chamfer") || has("chanfrein") || has("vcarve") || word("v") || word("vee") {
        Some(ToolKind::VBit)
    } else if OTHER_TOOLS.iter().any(|w| word(w)) {
        None
    } else if END_MILLS.iter().any(|w| word(w)) {
        Some(ToolKind::EndMill)
    } else {
        None
    }
}
