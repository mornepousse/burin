//! The single-line fonts Burin has: their names, their looks and their drawings.

use super::stroke_font::{Drawing, StrokeFont};

/// The start of every single-line font's name as a text's style keeps it, so that none is taken for
/// a font of the computer.
const PREFIX: &str = "Single Line ";

/// What a single-line font looks like, to sort the list of fonts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SingleLineKind {
    Plain,
    Technical,
    Serif,
    Handwriting,
    Script,
    Gothic,
    Decorative,
}

impl SingleLineKind {
    pub const ALL: [SingleLineKind; 7] = [
        SingleLineKind::Plain,
        SingleLineKind::Technical,
        SingleLineKind::Serif,
        SingleLineKind::Handwriting,
        SingleLineKind::Script,
        SingleLineKind::Gothic,
        SingleLineKind::Decorative,
    ];

    /// The kind's name in the list of fonts.
    pub fn title(self) -> &'static str {
        burin_base::i18n::tr(match self {
            SingleLineKind::Plain => "Plain",
            SingleLineKind::Technical => "Technical",
            SingleLineKind::Serif => "With serifs",
            SingleLineKind::Handwriting => "Handwriting",
            SingleLineKind::Script => "Script",
            SingleLineKind::Gothic => "Gothic",
            SingleLineKind::Decorative => "Decorative",
        })
    }
}

/// A single-line font: its name in a text's style, its look, and its drawings upright, bold, italic
/// and bold italic.
pub struct SingleLineFont {
    pub name: &'static str,
    pub kind: SingleLineKind,
    upright: Drawing,
    bold: Option<Drawing>,
    italic: Option<Drawing>,
    bold_italic: Option<Drawing>,
}

impl SingleLineFont {
    const fn new(name: &'static str, kind: SingleLineKind, upright: Drawing) -> SingleLineFont {
        SingleLineFont { name, kind, upright, bold: None, italic: None, bold_italic: None }
    }

    const fn bold(self, bold: Drawing) -> SingleLineFont {
        SingleLineFont { bold: Some(bold), ..self }
    }

    const fn italic(self, italic: Drawing) -> SingleLineFont {
        SingleLineFont { italic: Some(italic), ..self }
    }

    const fn bold_italic(self, bold_italic: Drawing) -> SingleLineFont {
        SingleLineFont { bold_italic: Some(bold_italic), ..self }
    }

    /// The name people see.
    pub fn label(&self) -> &'static str {
        self.name.strip_prefix(PREFIX).unwrap_or(self.name)
    }

    /// Whether it has a bold of its own: lines have no thickness to add to, so a font without one
    /// stays as it is.
    pub fn has_bold(&self) -> bool {
        self.bold.is_some()
    }

    /// The letters to write with, read the first time they are asked for, and whether they are to be
    /// leaned: an italic the font doesn't have is its upright leaned.
    pub(super) fn strokes(&self, bold: bool, italic: bool) -> (&'static StrokeFont, bool) {
        let upright = if bold { self.bold.as_ref().unwrap_or(&self.upright) } else { &self.upright };
        let own_italic = if bold && self.has_bold() { &self.bold_italic } else { &self.italic };
        match own_italic {
            Some(drawing) if italic => (drawing.read(), false),
            _ => (upright.read(), italic),
        }
    }
}

/// A font's packed strokes, from its file's name in assets/fonts/single-line/.
macro_rules! packed {
    ($file:literal) => {
        Drawing::Packed(include_bytes!(concat!("../../../../../assets/fonts/single-line/", $file, ".strokes")))
    };
}

/// The drawing of every plain letter of the alphabets Burin's own fonts don't have, such as Greek.
pub(super) const OTHER_LETTERS: Drawing = packed!("newstroke");

/// Every single-line font, in the list's order. Saved projects keep the names.
pub const SINGLE_LINE: &[SingleLineFont] = {
    use SingleLineKind::*;
    &[
        SingleLineFont::new("Single Line Sans", Plain, Drawing::Jhf(include_str!("../../../../../assets/fonts/futural.jhf")))
            .bold(Drawing::Jhf(include_str!("../../../../../assets/fonts/futuram.jhf"))),
        SingleLineFont::new("Single Line Relief", Plain, packed!("relief")),
        SingleLineFont::new("Single Line Twin Sans", Plain, packed!("twin-sans")),
        SingleLineFont::new("Single Line Readability", Plain, packed!("readability")).italic(packed!("readability-italic")),
        SingleLineFont::new("Single Line Delight", Plain, packed!("delight")),
        SingleLineFont::new("Single Line Herculean", Plain, packed!("herculean")),
        SingleLineFont::new("Single Line Drafting", Technical, packed!("drafting")),
        SingleLineFont::new("Single Line Drafting Narrow", Technical, packed!("drafting-narrow")),
        SingleLineFont::new("Single Line Drafting Wide", Technical, packed!("drafting-wide")),
        SingleLineFont::new("Single Line Gost", Technical, packed!("gost")),
        SingleLineFont::new("Single Line Gost Narrow", Technical, packed!("gost-narrow")),
        SingleLineFont::new("Single Line NewStroke", Technical, packed!("newstroke")),
        SingleLineFont::new("Single Line Osmotron", Technical, packed!("osmotron")),
        SingleLineFont::new("Single Line Tech", Technical, packed!("tech")),
        SingleLineFont::new("Single Line Roman", Serif, packed!("roman"))
            .bold(packed!("roman-bold"))
            .italic(packed!("roman-italic"))
            .bold_italic(packed!("roman-bold-italic")),
        SingleLineFont::new("Single Line Nixish", Serif, packed!("nixish")).italic(packed!("nixish-italic")),
        SingleLineFont::new("Single Line Bird", Handwriting, packed!("bird")),
        SingleLineFont::new("Single Line Casual Hand", Handwriting, packed!("casual-hand")),
        SingleLineFont::new("Single Line Elfin", Handwriting, packed!("elfin")),
        SingleLineFont::new("Single Line Felix", Handwriting, packed!("felix")),
        SingleLineFont::new("Single Line Little Princess", Handwriting, packed!("little-princess")),
        SingleLineFont::new("Single Line Neato", Handwriting, packed!("neato")),
        SingleLineFont::new("Single Line Pancakes", Handwriting, packed!("pancakes")),
        SingleLineFont::new("Single Line Pepita", Handwriting, packed!("pepita")),
        SingleLineFont::new("Single Line Script", Script, Drawing::Jhf(include_str!("../../../../../assets/fonts/scripts.jhf"))),
        SingleLineFont::new("Single Line Double Script", Script, packed!("double-script")),
        SingleLineFont::new("Single Line Cursive", Script, packed!("cursive")),
        SingleLineFont::new("Single Line Allure", Script, packed!("allure")),
        SingleLineFont::new("Single Line Capitol", Script, packed!("capitol")),
        SingleLineFont::new("Single Line Decorous Script", Script, packed!("decorous-script")),
        SingleLineFont::new("Single Line Invite", Script, packed!("invite")),
        SingleLineFont::new("Single Line Qwandry", Script, packed!("qwandry")),
        SingleLineFont::new("Single Line Swiss", Script, packed!("swiss")),
        SingleLineFont::new("Single Line Gothic English", Gothic, packed!("gothic-english")),
        SingleLineFont::new("Single Line Gothic German", Gothic, packed!("gothic-german")),
        SingleLineFont::new("Single Line Gothic Italian", Gothic, packed!("gothic-italian")),
        SingleLineFont::new("Single Line Misty Night", Decorative, packed!("misty-night")),
        SingleLineFont::new("Single Line Stencil", Decorative, packed!("stencil")),
    ]
};
