//! Why a model can't be made with the values chosen.

/// Why a model can't be made with the values chosen. Its texts are English, translated where shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MakerProblem {
    /// A slot, a hole or a pocket narrower than the cutter: what it is ("A slot"), and about how
    /// wide it is, in mm.
    NarrowerThanCutter { what: &'static str, width: f64 },
    /// The settings leave no room, said in a sentence ("Too many holes for the plate").
    NoRoom { what: &'static str },
    /// The screw holes are as wide as the board or the narrowest finger, or wider: the widest that fits, in mm.
    ScrewsTooBig { under: f64 },
    /// The bolts are too short to reach past the finger to their nut: how long they must be at least, in mm.
    BoltsTooShort { least: f64 },
    /// The bolts are so long their slots would go past the middle of a piece.
    BoltsTooLong,
    /// The bolts' channel or the nuts' pocket would be narrower than the cutter: the narrower of them, in mm.
    NutSlotsTooNarrow { width: f64, cutter: f64 },
    /// The nuts are wider than two fingers: their pockets would meet.
    NutsTooWide,
    /// The handle doesn't fit the piece, which is named, or isn't taller than the cutter.
    HandlesDontFit { piece: &'static str },
    /// The handle would cross a slot of the piece, which is named.
    HandlesOverSlots { piece: &'static str },
    /// The outline of a piece, which is named, crosses itself: its fingers, slots or handle run into each other.
    OutlineCrosses { piece: &'static str },
    /// A raised handle sticks up above the top of the walls, so a model stacked on this one would rest on it.
    RaisedHandleStacks,
    /// The piece, which is named, is longer than the limit and has no line across it free of holes, pockets, slots
    /// and fingers where it can be cut for dovetails.
    SplitBlocked { piece: &'static str },
    /// The piece, which is named, is too narrow across for even one dovetail the cutter can cut.
    SplitTooNarrow { piece: &'static str },
}
