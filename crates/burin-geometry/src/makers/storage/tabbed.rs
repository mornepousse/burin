//! A flat rectangle with tabs standing out of its sides and notches cut into them: the plates that
//! slide into slots in other pieces, or cross each other by half-laps.

use crate::boxes::outline::finished;
use crate::geom::P;

/// A side of a rectangle, in the order its outline goes round it, anticlockwise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::makers) enum Side {
    Bottom,
    Right,
    Top,
    Left,
}

/// The four sides, in the order the outline goes round.
const SIDES: [Side; 4] = [Side::Bottom, Side::Right, Side::Top, Side::Left];

/// One tab or notch along a side: from and to, along the side as drawn from the origin, and how far
/// it stands out (positive) or goes in (negative).
type Feature = (f64, f64, f64);

/// A rectangle, its body, with tabs and notches along its sides.
#[derive(Clone, Debug)]
pub(in crate::makers) struct Tabbed {
    size: [f64; 2],
    features: [Vec<Feature>; 4],
}

impl Tabbed {
    /// A plain body this wide and tall.
    pub(in crate::makers) fn new(width: f64, height: f64) -> Tabbed {
        Tabbed { size: [width, height], features: [Vec::new(), Vec::new(), Vec::new(), Vec::new()] }
    }

    /// With a tab on `side`, from `from` to `to` along it and standing `depth` out.
    pub(in crate::makers) fn tab(mut self, side: Side, from: f64, to: f64, depth: f64) -> Tabbed {
        self.features[side as usize].push((from.min(to), from.max(to), depth));
        self
    }

    /// With a notch in `side`, from `from` to `to` along it and going `depth` in.
    pub(in crate::makers) fn notch(mut self, side: Side, from: f64, to: f64, depth: f64) -> Tabbed {
        self.features[side as usize].push((from.min(to), from.max(to), -depth));
        self
    }

    /// How far the body is from the left and from the bottom of the whole piece: the deepest tabs there.
    pub(in crate::makers) fn origin(&self) -> P {
        let deepest = |side: Side| self.features[side as usize].iter().map(|f| f.2).fold(0.0, f64::max);
        [deepest(Side::Left), deepest(Side::Bottom)]
    }

    /// The closed anticlockwise outline, from the bottom left of the whole piece, every inside corner
    /// cleared by a relief of radius `relief`.
    pub(in crate::makers) fn outline(&self, relief: f64) -> Vec<P> {
        finished(&self.corners(), relief)
    }

    /// The closed anticlockwise outline with its inside corners not yet cleared.
    pub(in crate::makers) fn corners(&self) -> Vec<P> {
        let mut pts = Vec::new();
        for side in SIDES {
            pts.push(self.at(side, 0.0, 0.0, true));
            let mut features = self.features[side as usize].clone();
            features.sort_by(|a, b| a.0.total_cmp(&b.0));
            let forward = matches!(side, Side::Bottom | Side::Right);
            if !forward {
                features.reverse();
            }
            for (from, to, depth) in features {
                let (first, last) = if forward { (from, to) } else { (to, from) };
                pts.extend([self.at(side, first, 0.0, false), self.at(side, first, depth, false)]);
                pts.extend([self.at(side, last, depth, false), self.at(side, last, 0.0, false)]);
            }
        }
        pts
    }

    /// The point `along` a side, as drawn from the origin, and `out` from it; at the side's start corner
    /// when `corner`. Moved so the whole piece starts at the origin.
    fn at(&self, side: Side, along: f64, out: f64, corner: bool) -> P {
        let [w, h] = self.size;
        let [ml, mb] = self.origin();
        let p = match (side, corner) {
            (Side::Bottom, true) => [0.0, 0.0],
            (Side::Right, true) => [w, 0.0],
            (Side::Top, true) => [w, h],
            (Side::Left, true) => [0.0, h],
            (Side::Bottom, false) => [along, -out],
            (Side::Right, false) => [w + out, along],
            (Side::Top, false) => [along, h + out],
            (Side::Left, false) => [-out, along],
        };
        [p[0] + ml, p[1] + mb]
    }
}
