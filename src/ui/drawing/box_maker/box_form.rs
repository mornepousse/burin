//! The values of the open box maker.

use crate::boxes::{BoxSpec, Lid, Measured};
use crate::cam::toolpath::OpKind;
use crate::project::{Doc, Units};

/// A box's sizes to start with, in millimetres: width, depth and height.
const FIRST_SIZE_MM: [f64; 3] = [200.0, 150.0, 100.0];
/// The play to start with, in millimetres: what a router usually needs for a snug fit.
const FIRST_PLAY_MM: f64 = 0.1;
/// The play to start with between a set-on lid's plug and the box, in millimetres: loose enough to lift.
const FIRST_LID_PLAY_MM: f64 = 0.5;
/// How tall a slip-on lid is to start with, in millimetres.
const FIRST_LID_HEIGHT_MM: f64 = 30.0;
/// The finger width to start with, in board thicknesses.
const FINGER_IN_THICKNESSES: f64 = 3.0;

#[derive(Clone, Debug)]
pub(crate) struct BoxForm {
    pub spec: BoxSpec,
    /// Open a profile toolpath that cuts the panels out, once they are made.
    pub profile: bool,
    /// Write each panel's name in its middle, and make a piece of the two called by that name.
    pub labels: bool,
    pub problem: Option<String>,
}

impl BoxForm {
    /// A box to start from: the board as thick as the material, and the cutter a new profile
    /// toolpath would take.
    pub(super) fn new(doc: &Doc) -> Self {
        let metric = doc.job.units == Units::Mm;
        let per_mm = if metric { 1.0 } else { 1.0 / 25.4 };
        let thickness = doc.job.thickness();
        let cutter = doc.toolpaths.new_op(OpKind::Profile, &doc.tools, &doc.job).tool.in_units(metric).dia;
        let finger = (thickness * FINGER_IN_THICKNESSES).max(cutter * 2.0);
        let spec = BoxSpec {
            size: FIRST_SIZE_MM.map(|v| v * per_mm),
            measured: Measured::Outside,
            lid: Lid::Closed,
            thickness,
            finger,
            play: FIRST_PLAY_MM * per_mm,
            lid_play: FIRST_LID_PLAY_MM * per_mm,
            lid_height: FIRST_LID_HEIGHT_MM * per_mm,
            dividers: [0, 0],
            cutter,
        };
        BoxForm { spec, profile: true, labels: true, problem: None }
    }
}
