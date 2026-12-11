//! The plain data nesting takes and gives back: the sheet, the parts, and where each went.

use super::placer::Laid;
use crate::geometry::geom::{Path, P};

/// The sheet being filled: its size, and the outlines on it to keep clear of.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    pub w: f64,
    pub h: f64,
    pub there: Vec<Path>,
}

/// A part nested by its true shape.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    /// Its closed outlines, holes among them.
    pub outlines: Vec<Path>,
    /// It may be turned and mirrored.
    pub may_turn: bool,
    /// Copies of it fill the room left.
    pub fills: bool,
}

/// One place of a part nested by shape: the part is mirrored if `flip` and turned by `turn`
/// degrees about its middle (see `turned`), then moved by `shift`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapePlace {
    /// 0 for the sheet being filled, the others new ones after it.
    pub sheet: usize,
    pub turn: f64,
    pub flip: bool,
    pub shift: P,
}

/// Where a part nested by shape went: the first place is its own, the others are for copies of it.
#[derive(Clone, Debug, PartialEq)]
pub struct ShapeLaid {
    /// Which of the parts given.
    pub part: usize,
    /// The middle it turns about.
    pub centre: P,
    pub places: Vec<ShapePlace>,
}

/// What nesting by shape found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ByShape {
    /// The parts that found room, in the order they were placed.
    pub laid: Vec<ShapeLaid>,
    /// How many found none.
    pub left_out: usize,
    /// How many sheets are used.
    pub sheets: usize,
}

/// A part nested by the box around it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BoxPart {
    pub lo: P,
    pub hi: P,
    /// Copies of it fill the room left.
    pub fills: bool,
}

/// A copy that fills the room left in the rows: of which part, its bottom left corner, its sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowCopy {
    pub part: usize,
    pub to: P,
    pub sheet: usize,
}

/// What nesting in rows found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InRows {
    /// Where each part goes, in the order given.
    pub laid: Vec<Laid>,
    /// The copies that fill the room left, in the order they are made.
    pub copies: Vec<RowCopy>,
    /// The rows run past the sheet's far side.
    pub over: bool,
}

/// A part that went into a hole of another: which of the parts given, its host as a place in
/// `Hosting::order`, and its bottom left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guest {
    pub part: usize,
    pub host: usize,
    pub at: P,
}

/// What part in part found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hosting {
    /// The parts left to lay out, tallest first.
    pub order: Vec<usize>,
    /// The parts in holes, in the order they went in.
    pub guests: Vec<Guest>,
}
