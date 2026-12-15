//! The values of the open Butterfly Keys window.

use crate::cam::toolpath::OpKind;
use crate::geom::P;
use crate::keys::Butterfly;
use crate::project::{Doc, Units};

/// A key's length, width and waist to start with, in millimetres.
const FIRST_KEY_MM: [f64; 3] = [60.0, 30.0, 14.0];
/// The play to start with between a key and its pocket, in millimetres.
const FIRST_PLAY_MM: f64 = 0.1;

#[derive(Clone, Debug)]
pub(crate) struct KeyForm {
    pub key: Butterfly,
    /// How many keys along the joint.
    pub count: usize,
    /// How deep the pockets go.
    pub depth: f64,
    /// The line where the two boards meet: its two ends.
    pub joint: [P; 2],
    pub problem: Option<String>,
}

impl KeyForm {
    /// Keys across the joint `joint`, half as deep as the board, with the cutter a new pocket would take.
    pub(super) fn new(doc: &Doc, joint: [P; 2]) -> Self {
        let metric = doc.job.units == Units::Mm;
        let units = doc.job.units;
        let cutter = doc.toolpaths.new_op(OpKind::Pocket, &doc.tools, &doc.job).tool.in_units(metric).dia;
        let [length, width, waist] = FIRST_KEY_MM.map(|v| units.default_length(v));
        let key = Butterfly { length, width, waist, play: units.default_length(FIRST_PLAY_MM), cutter };
        let along = ((joint[1][0] - joint[0][0]).powi(2) + (joint[1][1] - joint[0][1]).powi(2)).sqrt();
        // About one key every four key lengths, and at least one.
        let count = ((along / (4.0 * length)).round() as usize).max(1);
        KeyForm { key, count, depth: doc.job.thickness() / 2.0, joint, problem: None }
    }
}
