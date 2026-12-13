//! The values of the open box maker.

use crate::boxes::{BoxSpec, Lid, Measured};
use crate::project::{Doc, Units};

/// A box's sizes to start with, in millimetres: width, depth and height.
const FIRST_SIZE_MM: [f64; 3] = [200.0, 150.0, 100.0];
/// The cutter to start with when the project has no flat cutter, in millimetres.
const FIRST_CUTTER_MM: f64 = 6.0;
/// The play to start with, in millimetres: what a router usually needs for a snug fit.
const FIRST_PLAY_MM: f64 = 0.1;
/// The finger width to start with, in board thicknesses.
const FINGER_IN_THICKNESSES: f64 = 3.0;

#[derive(Clone, Debug)]
pub(crate) struct BoxForm {
    pub spec: BoxSpec,
    pub problem: Option<String>,
}

impl BoxForm {
    /// A box to start from: the board as thick as the material, and the project's first flat cutter.
    pub(super) fn new(doc: &Doc) -> Self {
        let metric = doc.job.units == Units::Mm;
        let per_mm = if metric { 1.0 } else { 1.0 / 25.4 };
        let thickness = doc.job.thickness();
        let cutter = doc
            .tools
            .iter()
            .find(|t| t.kind == crate::model3d::relief::ToolKind::EndMill)
            .map_or(FIRST_CUTTER_MM * per_mm, |t| t.in_units(metric).dia);
        let finger = (thickness * FINGER_IN_THICKNESSES).max(cutter * 2.0);
        let spec = BoxSpec {
            size: FIRST_SIZE_MM.map(|v| v * per_mm),
            measured: Measured::Outside,
            lid: Lid::Closed,
            thickness,
            finger,
            play: FIRST_PLAY_MM * per_mm,
            cutter,
        };
        BoxForm { spec, problem: None }
    }
}
