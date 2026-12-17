//! Whether the cutter goes into a notch the outline leaves.

use crate::makers::{Common, MakerProblem};
use std::f64::consts::FRAC_1_SQRT_2;

/// How much bigger than the tool its hole is at least, across and along, in mm.
const TOOL_ROOM: f64 = 1.0;
/// How far, as a share of the cutter's radius, a square corner must stand in from both sides of a hole to clear the
/// round fillet the cutter leaves in the hole's corner: the corner is then on the fillet's circle.
const FILLET_SHARE: f64 = 1.0 - FRAC_1_SQRT_2;

/// Refuses a notch or a slot in an outline that is narrower than the cutter.
pub(super) fn cutter_fits(what: &'static str, width: f64, common: &Common) -> Result<(), MakerProblem> {
    if width < common.cutter() {
        return Err(MakerProblem::NarrowerThanCutter { what, width });
    }
    Ok(())
}

/// The size of the hole, as the cutter leaves it, a square-cornered tool of this width and thickness goes into: the
/// tool and its room, and more where the round cutter's fillet in each corner would take more than that.
pub(super) fn hole_for_tool(tool: [f64; 2], common: &Common) -> [f64; 2] {
    let each_side = (TOOL_ROOM / 2.0).max(FILLET_SHARE * common.cutter() / 2.0);
    [tool[0] + 2.0 * each_side, tool[1] + 2.0 * each_side]
}
