//! What a fit made of a shape.

use super::circle::Circle;
use super::lines::distance_to_segment;
use super::run::{Cubic, Made};
use crate::geometry::bezier::Anchor;
use crate::geometry::geom::{Path, P};

/// What a fit made of a shape: a curve of anchors with handles, and the simple shape it turned out
/// to be, if it is one.
#[derive(Clone, Debug, PartialEq)]
pub struct Fitted {
    pub anchors: Vec<Anchor>,
    pub closed: bool,
    pub whole: Option<Whole>,
}

/// A shape that is one circle, or one arc of a circle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Whole {
    Circle(Circle),
    /// From which angle, and how far round anticlockwise, in degrees.
    Arc {
        circle: Circle,
        start: f64,
        sweep: f64,
    },
}

impl Fitted {
    /// A shape kept as its points, every one a corner.
    pub(super) fn corners(pts: &[P], closed: bool) -> Fitted {
        Fitted { anchors: pts.iter().map(|p| Anchor::corner(*p)).collect(), closed, whole: None }
    }

    /// The runs of a shape end to end.
    pub(super) fn joined(runs: Vec<Made>, closed: bool) -> Fitted {
        let smooth_start = runs.first().is_some_and(|r| r.smooth_start);
        let (mut cubics, mut smooth): (Vec<Cubic>, Vec<bool>) = (Vec::new(), Vec::new());
        for run in runs {
            cubics.extend(run.cubics);
            smooth.extend(run.smooth);
        }
        let count = cubics.len();
        let anchors = (0..if closed { count } else { count + 1 })
            .map(|k| {
                let before = if k > 0 { Some(k - 1) } else { closed.then(|| count - 1) };
                let at = if k < count { cubics[k][0] } else { cubics[count - 1][3] };
                Anchor {
                    at,
                    back: before.map_or(at, |b| cubics[b][2]),
                    on: if k < count { cubics[k][1] } else { at },
                    smooth: match before {
                        Some(b) if k < count => smooth[b] && (k > 0 || smooth_start),
                        _ => false,
                    },
                    smart: false,
                }
            })
            .collect();
        Fitted { anchors, closed, whole: None }
    }

    /// Its line, as it is drawn and cut.
    pub fn path(&self) -> Path {
        match self.whole {
            Some(Whole::Circle(c)) => Path::closed(crate::geometry::geom::circle(c.c, c.r)),
            Some(Whole::Arc { circle, start, sweep }) => Path::open(crate::geometry::geom::arc(circle.c, circle.r, start, sweep)),
            None => Path { pts: crate::geometry::bezier::sample(&self.anchors, self.closed), closed: self.closed },
        }
    }

    /// How many points one has to move by hand to change it.
    pub fn count(&self) -> usize {
        match self.whole {
            Some(Whole::Circle(_)) => 1,
            Some(Whole::Arc { .. }) => 2,
            None => self.anchors.len(),
        }
    }
}

/// The most two lines stray from each other, either way.
pub fn gap(a: &Path, b: &Path) -> f64 {
    let one = |from: &Path, to: &Path| {
        let sides: Vec<(P, P)> = to.segments().collect();
        from.pts.iter().map(|p| sides.iter().map(|s| distance_to_segment(*p, s.0, s.1)).fold(f64::MAX, f64::min)).fold(0.0, f64::max)
    };
    one(a, b).max(one(b, a))
}
