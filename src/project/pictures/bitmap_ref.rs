//! `BitmapRef`: a picture placed on the job.

use super::own_bytes;
use crate::cam::photo::turned;
use crate::geometry::geom::P;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// A picture placed on the job. The pixels stay in the file it came from.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BitmapRef {
    pub name: String,
    pub file: String,
    /// Bottom left corner, in job units.
    pub at: P,
    pub width: f64,
    /// 0 shows the picture fully, 1 hides it.
    pub fade: f32,
    pub visible: bool,
    /// Turned anticlockwise about its middle, in degrees.
    #[serde(default, skip_serializing_if = "crate::geometry::geom::is_nought")]
    pub angle: f64,
    /// The picture itself, when it's in the project rather than in a file of its own.
    #[serde(default, skip_serializing_if = "Option::is_none", with = "own_bytes")]
    pub data: Option<Arc<Vec<u8>>>,
}

impl BitmapRef {
    /// Its middle, when it's this tall.
    pub fn middle(&self, tall: f64) -> P {
        [self.at[0] + self.width / 2.0, self.at[1] + tall / 2.0]
    }

    /// Its corners on the job, from the bottom left one, anticlockwise.
    pub fn corners(&self, tall: f64) -> [P; 4] {
        let (x, y, w) = (self.at[0], self.at[1], self.width);
        [[x, y], [x + w, y], [x + w, y + tall], [x, y + tall]].map(|p| turned(p, self.middle(tall), self.angle))
    }
}
