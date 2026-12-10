//! The small types a pocket's passes hand to one another.

use super::*;

/// When a pocket's next ring may go on from the one before without lifting.
#[derive(Clone, Copy, Debug)]
pub(super) enum Link {
    No,
    /// Only when its start is within 1.001 stepovers. Rings of one level aren't linked,
    /// but exact offsets don't split where a ring merely pinches, as Burin's grid can: a start that
    /// close is that pinch, not another branch.
    Near,
    /// Within 1.001 stepovers, or further when the straight way crosses no ring.
    Clear,
}

/// One depth of a pocket's rings: the height they are cut at, and the height the tool starts
/// down from (the depth before, or the same height when it is already there).
#[derive(Clone, Copy)]
pub(super) struct Pass {
    pub(super) z: f64,
    pub(super) from: f64,
}

/// A pocket's rings, level by level from the walls in.
pub(super) type RingLevels = Vec<Vec<Vec<P>>>;

/// For each ring of each level, some rings of the level inside it, by their places there.
pub(super) type RingKin = Vec<Vec<Vec<usize>>>;

/// The pieces one level's rings leave uncut, as `leftover_pieces` gives them.
pub(super) type LeftPieces = Vec<(Vec<P>, Vec<P>)>;

/// A pocket's rings at every level with how they hang together: per ring, the rings of the next
/// level it is the parent of (`children`), the strokes along the middle cut after it (`after`),
/// and where it starts when it is the first of its branch (`starts`).
pub(super) struct Tree {
    pub(super) rings: RingLevels,
    pub(super) children: RingKin,
    pub(super) after: RingKin,
    pub(super) starts: Vec<Vec<P>>,
}

/// What an adaptive step may take: its length, the most cells it may bite, the fewest worth
/// taking, and the side the material is kept on (-1 for climb cutting, 1 for conventional).
pub(super) struct Bites {
    pub(super) step: f64,
    pub(super) target: f64,
    pub(super) floor: usize,
    pub(super) side: f64,
}
