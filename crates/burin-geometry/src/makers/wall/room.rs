//! Whether the cutter goes into a notch the outline leaves.

use crate::makers::{Common, MakerProblem};

/// Refuses a notch or a slot in an outline that is narrower than the cutter.
pub(super) fn cutter_fits(what: &'static str, width: f64, common: &Common) -> Result<(), MakerProblem> {
    if width < common.cutter() {
        return Err(MakerProblem::NarrowerThanCutter { what, width });
    }
    Ok(())
}
