//! A row of dovetails across a piece, to join two parts of it edge to edge: tails on the part before the line,
//! sockets in the part after it. In the plane only: a straight cutter cutting flat can't undercut a board.
//!
//! The tails are as wide at their narrow end as two of the narrowest finger the cutter can cut, a tail's sides lean
//! about ten degrees from its length, and its length is half its narrow width. The sockets are the tails' shape
//! grown by half the joint play all round, and start that far from the line. Every inside corner of both is cleared
//! for the cutter.

use super::common::Common;
use super::corners::relieved;
use super::joints::narrowest_finger;
use crate::geom::P;

/// How far a tail's sides lean from its length, in degrees.
const LEAN_DEGREES: f64 = 10.0;

/// The shape of the dovetails for a board, a cutter and a play, in mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Dovetail {
    /// A tail's width where it joins its part, and at its far end.
    narrow: f64,
    wide: f64,
    /// A tail's length.
    depth: f64,
    /// The leaning of a side, as a slope.
    slope: f64,
    /// How far a socket's side is from the tail's, measured across the piece, and the play in the other way.
    shift: f64,
    play: f64,
    /// The narrowest a pin of wood between two sockets may be.
    pin: f64,
    relief: f64,
}

/// A row of dovetails laid out across a stretch of a piece: where the line is, and the middle of each tail.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Row {
    shape: Dovetail,
    range: [f64; 2],
    at: f64,
    centres: Vec<f64>,
}

impl Dovetail {
    /// The dovetails for this board, cutter and play.
    pub(super) fn new(common: &Common) -> Dovetail {
        let slope = LEAN_DEGREES.to_radians().tan();
        let narrowest = narrowest_finger(common);
        let narrow = (2.0 * narrowest).max(common.thickness());
        let depth = narrow / 2.0;
        let play = common.play().max(0.0);
        let shift = play / 2.0 * (slope + (1.0 + slope * slope).sqrt());
        Dovetail { narrow, wide: narrow + 2.0 * depth * slope, depth, slope, shift, play, pin: narrowest, relief: common.relief() }
    }

    /// How far past the line the tails go.
    pub(super) fn depth(&self) -> f64 {
        self.depth
    }

    /// How far past the line the sockets go.
    pub(super) fn reach(&self) -> f64 {
        self.depth + self.play / 2.0
    }

    /// The row on the line `at` across a piece whose width there goes from `range[0]` to `range[1]`: as many tails as fit
    /// with a pin of wood between sockets and at the ends, spaced evenly. None when not even one fits.
    pub(super) fn row(&self, range: [f64; 2], at: f64) -> Option<Row> {
        let socket = self.wide + 2.0 * self.shift;
        let room = range[1] - range[0];
        let count = ((room - self.pin) / (socket + self.pin)).floor();
        if count.is_nan() || count < 1.0 {
            return None;
        }
        let count = count as usize;
        let pin = (room - count as f64 * socket) / (count + 1) as f64;
        let centres = (0..count).map(|k| range[0] + pin + socket / 2.0 + k as f64 * (pin + socket)).collect();
        Some(Row { shape: *self, range, at, centres })
    }
}

impl Row {
    /// The line's boundary going up it as the part before it has it: tails standing out to the right, from the
    /// line's foot to its head, inside corners cleared.
    pub(super) fn tails(&self) -> Vec<P> {
        let (d, at) = (&self.shape, self.at);
        let mut line = vec![[at, self.range[0]]];
        for v in &self.centres {
            let (base, tip) = (d.narrow / 2.0, d.wide / 2.0);
            line.extend([[at, v - base], [at + d.depth, v - tip], [at + d.depth, v + tip], [at, v + base]]);
        }
        line.push([at, self.range[1]]);
        relieved(&line, d.relief)
    }

    /// The line's boundary going down it as the part after it has it: sockets for the tails, from its head to its
    /// foot, inside corners cleared.
    pub(super) fn sockets(&self) -> Vec<P> {
        let (d, near) = (&self.shape, self.at + self.shape.play / 2.0);
        let far = near + d.depth;
        let (mouth, deep) = (d.narrow / 2.0 + d.shift, d.wide / 2.0 + d.shift);
        let mut line = vec![[near, self.range[1]]];
        for v in self.centres.iter().rev() {
            line.extend([[near, v + mouth], [far, v + deep], [far, v - deep], [near, v - mouth]]);
        }
        line.push([near, self.range[0]]);
        relieved(&line, d.relief)
    }
}

/// What the tests look at.
#[cfg(test)]
impl Row {
    /// How many tails.
    pub(super) fn count(&self) -> usize {
        self.centres.len()
    }

    /// Each tail as its four corners, from its foot at the bottom round to its foot at the top, before any clearing.
    pub(super) fn tail_shapes(&self) -> Vec<[P; 4]> {
        let (d, at) = (&self.shape, self.at);
        let (base, tip) = (d.narrow / 2.0, d.wide / 2.0);
        self.centres.iter().map(|v| [[at, v - base], [at + d.depth, v - tip], [at + d.depth, v + tip], [at, v + base]]).collect()
    }

    /// The narrowest a pin of wood between two sockets is, at its far end, and at the ends of the line.
    pub(super) fn pins(&self) -> f64 {
        let d = &self.shape;
        let socket = d.wide + 2.0 * d.shift;
        let count = self.centres.len() as f64;
        (self.range[1] - self.range[0] - count * socket) / (count + 1.0)
    }
}
