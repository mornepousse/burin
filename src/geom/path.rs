//! A line through points, open or closed: what every shape is drawn as.

use super::P;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Path {
    pub pts: Vec<P>,
    pub closed: bool,
}

impl Path {
    pub fn closed(pts: Vec<P>) -> Self {
        Self { pts, closed: true }
    }
    pub fn open(pts: Vec<P>) -> Self {
        Self { pts, closed: false }
    }
    /// Segments, including the closing one for closed paths.
    pub fn segments(&self) -> impl Iterator<Item = (P, P)> + '_ {
        let n = self.pts.len();
        let count = if self.closed { n } else { n.saturating_sub(1) };
        (0..count).map(move |i| (self.pts[i], self.pts[(i + 1) % n]))
    }
}
