//! The values of the open box maker.

use crate::boxes::{BoxSpec, Lid, Measured, Nut};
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
/// A hand hole's width and height to start with, in millimetres: room for four fingers.
const FIRST_HANDLE_MM: [f64; 2] = [90.0, 28.0];
/// Metric bolts, in millimetres: name, clearance hole, nut across its flats, nut thickness.
pub(in crate::ui) const BOLTS_MM: [(&str, f64, f64, f64); 5] =
    [("M3", 3.4, 5.5, 2.4), ("M4", 4.5, 7.0, 3.2), ("M5", 5.5, 8.0, 4.0), ("M6", 6.6, 10.0, 5.0), ("M8", 9.0, 13.0, 6.5)];
/// A bolt's length to start with, in millimetres.
const FIRST_BOLT_LENGTH_MM: f64 = 25.0;
/// The screw holes' diameter to start with, in millimetres: a 3.5 mm wood screw's clearance hole.
const FIRST_SCREW_MM: f64 = 3.5;

#[derive(Clone, Debug)]
pub(crate) struct BoxForm {
    pub spec: BoxSpec,
    /// Open a profile toolpath that cuts the panels out, once they are made.
    pub profile: bool,
    /// Write each panel's name in its middle, and make a piece of the two called by that name.
    pub labels: bool,
    pub problem: Option<String>,
    /// The screw holes' diameter, kept while there are none.
    pub screw: f64,
    /// The hand holes' width and height, kept while there are none.
    pub handle: [f64; 2],
    /// The bolt's length, kept while there are wood screws.
    pub bolt_length: f64,
    /// How far the bottom and the top reach past the walls with through tenons, kept while there are none.
    pub overhang: f64,
}

impl BoxForm {
    /// A box to start from: the board as thick as the material, and the cutter a new profile
    /// toolpath would take.
    pub(super) fn new(doc: &Doc) -> Self {
        let metric = doc.job.units == Units::Mm;
        let units = doc.job.units;
        let thickness = doc.job.thickness();
        let cutter = doc.toolpaths.new_op(OpKind::Profile, &doc.tools, &doc.job).tool.in_units(metric).dia;
        let mut spec = BoxSpec {
            size: FIRST_SIZE_MM.map(|v| units.default_length(v)),
            measured: Measured::Outside,
            lid: Lid::Closed,
            thickness,
            fingers: [3; 3],
            play: units.default_length(FIRST_PLAY_MM),
            lid_play: units.default_length(FIRST_LID_PLAY_MM),
            lid_height: units.default_length(FIRST_LID_HEIGHT_MM),
            dividers: [0, 0],
            cutter,
            screws: None,
            handles: None,
            nuts: None,
            tenons: None,
            mitred: false,
        };
        spec.fingers = BoxForm::fingers_wanted(&spec);
        BoxForm {
            spec,
            profile: true,
            labels: true,
            problem: None,
            screw: units.default_length(FIRST_SCREW_MM),
            handle: FIRST_HANDLE_MM.map(|v| units.default_length(v)),
            bolt_length: units.default_length(FIRST_BOLT_LENGTH_MM),
            overhang: thickness,
        }
    }

    /// Bolts and nuts of the metric size `BOLTS_MM[k]`, in a job `per_mm` units to the millimetre.
    pub(in crate::ui) fn take_bolts(&mut self, k: usize, per_mm: f64) {
        let Some((_, hole, width, thickness)) = BOLTS_MM.get(k) else { return };
        self.screw = hole * per_mm;
        self.spec.screws = Some(self.screw);
        self.spec.nuts = Some(Nut { width: width * per_mm, thickness: thickness * per_mm, length: self.bolt_length });
    }

    /// Finger counts for fingers about three boards wide, and at least two cutters.
    pub(super) fn fingers_wanted(spec: &BoxSpec) -> [usize; 3] {
        spec.fingers_for((spec.thickness * FINGER_IN_THICKNESSES).max(spec.cutter * 2.0))
    }
}
