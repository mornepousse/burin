//! The picture a photo toolpath carves: its file, its place on the job and how it is carved.

use crate::geometry::geom::P;
use serde::{Deserialize, Serialize};

/// The picture a photo toolpath carves, and where it sits on the job.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PhotoSource {
    /// The picture's file, as the job's placed picture names it.
    pub file: String,
    /// Bottom left corner, in job units.
    pub at: P,
    /// Width and height on the job.
    pub size: [f64; 2],
    /// Turned anticlockwise about its middle, in degrees.
    #[serde(default, skip_serializing_if = "crate::geometry::geom::is_nought")]
    pub angle: f64,
    /// Light parts are carved deep rather than dark ones: for a light carving on a dark wood.
    #[serde(default)]
    pub light_deep: bool,
    /// Contrast: above 1 keeps the light greys shallower, below 1 deepens them.
    #[serde(default = "one")]
    pub contrast: f64,
    /// The 3D model, seen from above, rather than a picture.
    #[serde(default)]
    pub from_model: bool,
    /// Carved like a pencil drawing (crate::cam::sketch) rather than as parallel grooves.
    #[serde(default)]
    pub sketch: bool,
    /// Sketch: how fine the outlines drawn are, from 0 (the main ones) to 1 (all of them).
    #[serde(default = "half")]
    pub detail: f64,
    /// Sketch: the dark parts are hatched.
    #[serde(default = "yes")]
    pub hatching: bool,
}

impl PhotoSource {
    /// Takes how another picture was carved, for this one.
    pub fn keep_look_of(&mut self, other: &PhotoSource) {
        let (file, at, size, angle, from_model) = (std::mem::take(&mut self.file), self.at, self.size, self.angle, self.from_model);
        *self = PhotoSource { file, at, size, angle, from_model, ..other.clone() };
    }
}

impl Default for PhotoSource {
    fn default() -> Self {
        PhotoSource {
            file: String::new(),
            at: [0.0, 0.0],
            size: [0.0, 0.0],
            angle: 0.0,
            light_deep: false,
            contrast: 1.0,
            from_model: false,
            sketch: false,
            detail: 0.5,
            hatching: true,
        }
    }
}

fn half() -> f64 {
    0.5
}

fn yes() -> bool {
    true
}

fn one() -> f64 {
    1.0
}
