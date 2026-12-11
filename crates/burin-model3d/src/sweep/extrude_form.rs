//! The choices of the Extrude and Weave form.

// ----- Extrude and Weave -----

/// What the Weave form starts with for the strand going under at a crossing: its height times this.
const WEAVE_UNDER: f64 = 0.7;
/// What the Weave form starts with for the strand going over at a crossing: its height times this.
pub(super) const WEAVE_OVER: f64 = 1.3;

#[derive(Clone, Debug, PartialEq)]
pub struct ExtrudeForm {
    pub rails: Vec<u64>,
    pub sections: Vec<u64>,
    pub sharp_corners: bool,
    pub weave: bool,
    pub under: f64,
    pub over: f64,
    pub exact_height: bool,
    pub height: f64,
    /// With a component as the cross section: copies of it along the rail, as
    /// many whole copies as fit exactly, every other one mirrored,
    /// overlapping by this distance.
    pub tile: bool,
    pub tile_exactly: bool,
    pub tile_mirror: bool,
    pub overlap: f64,
}

impl Default for ExtrudeForm {
    fn default() -> Self {
        ExtrudeForm {
            rails: Vec::new(),
            sections: Vec::new(),
            sharp_corners: true,
            weave: false,
            under: WEAVE_UNDER,
            over: WEAVE_OVER,
            exact_height: false,
            height: 1.0,
            tile: true,
            tile_exactly: true,
            tile_mirror: false,
            overlap: 0.0,
        }
    }
}
