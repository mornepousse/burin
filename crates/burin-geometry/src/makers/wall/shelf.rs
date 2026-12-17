//! A shelf: a board lying level, out of the back board, held by a tab through a slot in the back.

use crate::geom::P;
use crate::makers::storage::slot::slots_at_levels;
use crate::makers::storage::tabbed::{Side, Tabbed};
use crate::makers::Common;

/// How much of a shelf's width its tab takes.
const TAB_SHARE: f64 = 1.0 / 3.0;

/// How long a tab is on a shelf this wide.
fn tab_length(width: f64) -> f64 {
    width * TAB_SHARE
}

/// A shelf `width` across and `depth` from its front to the back board, drawn with its front at the
/// bottom, and the tab in the middle of its back edge going a board through the back.
pub(super) fn blank(width: f64, depth: f64, common: &Common) -> Tabbed {
    let tab = tab_length(width);
    Tabbed::new(width, depth).tab(Side::Top, (width - tab) / 2.0, (width + tab) / 2.0, common.thickness())
}

/// The slots in the back for the shelves of that width, the underside of each at one of `levels` up the back.
pub(super) fn slots(width: f64, levels: &[f64], common: &Common) -> Vec<Vec<P>> {
    slots_at_levels(width / 2.0, tab_length(width), levels, common)
}
