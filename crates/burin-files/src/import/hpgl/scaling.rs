//! A plotter file's own units (IP and SC): numbers it gives in units of its choosing, turned into
//! the plotter's.

use burin_geometry::geom::P;

/// Where the paper's two corners are taken to be when a file scales without saying them, in
/// plotter units.
const UNSAID_CORNERS: [P; 2] = [[0.0, 0.0], [10000.0, 10000.0]];

/// How the file's numbers become plotter units: each is multiplied, then moved.
#[derive(Clone, Debug)]
pub(super) struct Scaling {
    /// The two corners the file's units are spread between (IP), when it said them.
    corners: Option<[P; 2]>,
    /// How much a unit of the file is worth in plotter units, on each axis.
    times: P,
    /// Where the file's zero is, in plotter units.
    zero: P,
}

impl Default for Scaling {
    fn default() -> Self {
        Scaling { corners: None, times: [1.0, 1.0], zero: [0.0, 0.0] }
    }
}

impl Scaling {
    /// A point the file gives, in plotter units.
    pub(super) fn place(&self, p: P) -> P {
        [self.zero[0] + p[0] * self.times[0], self.zero[1] + p[1] * self.times[1]]
    }

    /// A move the file gives, in plotter units.
    pub(super) fn size(&self, d: P) -> P {
        [d[0] * self.times[0], d[1] * self.times[1]]
    }

    /// A length along the file's first axis, in plotter units.
    pub(super) fn length(&self, r: f64) -> f64 {
        r * self.times[0].abs()
    }

    /// IP: the paper's corners, or the plotter's own when none are given.
    pub(super) fn set_corners(&mut self, n: &[f64]) {
        self.corners = match *n {
            [x1, y1, x2, y2, ..] => Some([[x1, y1], [x2, y2]]),
            [x1, y1] => {
                let [a, b] = self.corners.unwrap_or(UNSAID_CORNERS);
                Some([[x1, y1], [x1 + b[0] - a[0], y1 + b[1] - a[1]]])
            }
            _ => None,
        };
    }

    /// SC: the file's units spread over the corners (the first and last of each axis; the same
    /// size on both axes when its fifth number is 1; a unit's worth when it is 2), or the
    /// plotter's units again when there are none. Says whether the corners had to be guessed.
    pub(super) fn set(&mut self, n: &[f64]) -> bool {
        let [xa, xb, ya, yb] = match *n {
            [a, b, c, d, ..] => [a, b, c, d],
            _ => {
                *self = Scaling { corners: self.corners, ..Default::default() };
                return false;
            }
        };
        let [p1, p2] = self.corners.unwrap_or(UNSAID_CORNERS);
        let kind = n.get(4).copied().unwrap_or(0.0);
        let times = if kind == 2.0 { [xb, yb] } else { [(p2[0] - p1[0]) / (xb - xa), (p2[1] - p1[1]) / (yb - ya)] };
        if !times.iter().all(|t| t.is_finite() && *t != 0.0) {
            return false;
        }
        let times = if kind == 1.0 { same_both_ways(times) } else { times };
        let mut zero = [p1[0] - xa * times[0], p1[1] - ya * times[1]];
        if kind == 1.0 {
            // The drawing is put in the middle of the room it leaves on the longer side.
            let left = n.get(5).copied().unwrap_or(50.0) / 100.0;
            let bottom = n.get(6).copied().unwrap_or(50.0) / 100.0;
            zero[0] += (p2[0] - p1[0] - (xb - xa) * times[0]) * left;
            zero[1] += (p2[1] - p1[1] - (yb - ya) * times[1]) * bottom;
        }
        *self = Scaling { corners: self.corners, times, zero };
        self.corners.is_none()
    }
}

/// The smaller of two scales on both axes, each keeping its direction.
fn same_both_ways(times: P) -> P {
    let least = times[0].abs().min(times[1].abs());
    [least.copysign(times[0]), least.copysign(times[1])]
}
