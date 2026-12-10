//! The small types of a profile.

/// What a profile's cut is doing, when a separate last pass splits it in two.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Stage {
    Whole,
    /// Stays at depth at the end if the finish follows without a lift.
    Rough {
        stay_down: bool,
    },
    /// Linked: comes straight across from the rough loop at depth.
    Finish {
        linked: bool,
    },
}
