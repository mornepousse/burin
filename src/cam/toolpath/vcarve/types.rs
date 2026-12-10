//! The small types a carving's passes hand to one another.

use super::*;

/// One outline's walk along the middle line: its pieces, or the one plunge of a round hole.
pub(super) type Walk = (Vec<Vec<P>>, Option<P>);

/// The depths a carving's rings are cut at: every whole pass depth (the first `passes` of
/// them, their rings a `clearing` step apart), then the full depth when the carving is `capped`
/// there (its rings a `usual` step apart).
pub(super) struct RingPasses {
    pub(super) depths: Vec<f64>,
    pub(super) passes: usize,
    pub(super) capped: bool,
    pub(super) clearing: f64,
    pub(super) usual: f64,
}

/// One depth's rings: their height, the step between them, the level of the first, and whether
/// this is the full depth of a carving capped there.
pub(super) struct RingPass {
    pub(super) z: f64,
    pub(super) step: f64,
    pub(super) first: f64,
    pub(super) capped_full: bool,
}
