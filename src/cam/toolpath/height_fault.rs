//! What can be wrong with the heights the fast moves travel at.

/// What is wrong with the heights the fast moves travel at. Heights count from the top of the
/// material, wherever the machine file's Z zero is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeightFault {
    /// A number that is no height at all: not a number, or without end.
    Impossible,
    /// The clearance height is not above the top of the material.
    ClearanceInMaterial,
    /// The home position is below the clearance height.
    HomeBelowClearance,
}

impl HeightFault {
    /// What to tell the person.
    pub fn text(self) -> &'static str {
        crate::base::i18n::tr(match self {
            HeightFault::Impossible => "The clearance height or the home position has an impossible number: the file may be damaged.",
            HeightFault::ClearanceInMaterial => "The clearance height is at or below the top of the material.",
            HeightFault::HomeBelowClearance => {
                "The home position is lower than the clearance height: going there could drag across the material."
            }
        })
    }
}
