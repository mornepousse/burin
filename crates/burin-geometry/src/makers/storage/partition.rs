//! A board standing across a tray, between two walls: held by tabs through slots in them, or by ears in
//! grooves, crossed by other boards at half-laps, its top following the tray's.

use super::tabbed::{Side, Tabbed};
use super::trimmed::below;
use crate::boxes::outline::finished;
use crate::geom::{circle, P};
use crate::makers::{Common, Piece};

/// How far from the top of a divider the top of its grip hole is, in mm.
const GRIP_MARGIN: f64 = 8.0;

/// A tab at an end of a board: how far up it goes, from and to, and how far it stands out.
#[derive(Clone, Copy, Debug)]
struct Ear {
    range: [f64; 2],
    depth: f64,
}

/// A board standing across a tray, drawn in the tray's own measures: along it as the walls it meets are,
/// from one outside face to the other, and up from the top of the floor.
#[derive(Clone, Debug)]
pub(super) struct Partition {
    name: &'static str,
    length: f64,
    top: Vec<P>,
    ear: Option<Ear>,
    front_open: bool,
    feet: Vec<(f64, f64, f64)>,
    notches_above: Vec<(f64, f64)>,
    notches_below: Vec<(f64, f64)>,
    grip: f64,
}

impl Partition {
    /// A board `length` long outside, its top following `top`: (along, height) points from end to end.
    pub(super) fn new(name: &'static str, length: f64, top: Vec<P>) -> Partition {
        Partition {
            name,
            length,
            top,
            ear: None,
            front_open: false,
            feet: Vec::new(),
            notches_above: Vec::new(),
            notches_below: Vec::new(),
            grip: 0.0,
        }
    }

    /// With a tab at each end, going up from `range[0]` to `range[1]` and standing `depth` out.
    pub(super) fn with_ears(mut self, range: [f64; 2], depth: f64) -> Partition {
        self.ear = Some(Ear { range, depth });
        self
    }

    /// With no tab, and no wall, at its start.
    pub(super) fn with_open_front(mut self) -> Partition {
        self.front_open = true;
        self
    }

    /// With a foot under it, from `from` to `to` along it, going `depth` into the floor.
    pub(super) fn with_foot(mut self, from: f64, to: f64, depth: f64) -> Partition {
        self.feet.push((from, to, depth));
        self
    }

    /// With a notch down from its top, centred at `at` along it, as wide as a board and the play, going
    /// `depth` down.
    pub(super) fn with_notch_above(mut self, at: f64, depth: f64) -> Partition {
        self.notches_above.push((at, depth));
        self
    }

    /// With a notch up from its bottom, centred at `at` along it, going `depth` up.
    pub(super) fn with_notch_below(mut self, at: f64, depth: f64) -> Partition {
        self.notches_below.push((at, depth));
        self
    }

    /// With a round hole to take it out by, of this diameter; none when it is 0 or won't fit.
    pub(super) fn with_grip(mut self, diameter: f64) -> Partition {
        self.grip = diameter;
        self
    }

    /// The piece: its outline and what is cut in it. A notch is as wide as a board with the play.
    pub(super) fn piece(&self, common: &Common) -> Piece {
        let t = common.thickness();
        let slot = t + common.play();
        let ear_depth = self.ear.map_or(0.0, |e| e.depth);
        let start = if self.front_open { 0.0 } else { ear_depth };
        let height = self.top.iter().map(|p| p[1]).fold(0.0, f64::max);
        let mut tabbed = Tabbed::new(self.length - start - ear_depth, height);
        if let Some(ear) = self.ear {
            tabbed = tabbed.tab(Side::Right, ear.range[0], ear.range[1], ear.depth);
            if !self.front_open {
                tabbed = tabbed.tab(Side::Left, ear.range[0], ear.range[1], ear.depth);
            }
        }
        for (from, to, depth) in &self.feet {
            tabbed = tabbed.tab(Side::Bottom, from - start, to - start, *depth);
        }
        for (at, depth) in &self.notches_above {
            tabbed = tabbed.notch(Side::Top, at - slot / 2.0 - start, at + slot / 2.0 - start, *depth);
        }
        for (at, depth) in &self.notches_below {
            tabbed = tabbed.notch(Side::Bottom, at - slot / 2.0 - start, at + slot / 2.0 - start, *depth);
        }
        let rise = tabbed.origin()[1];
        let raised: Vec<P> = self.top.iter().map(|p| [p[0], p[1] + rise]).collect();
        let outline =
            if self.is_level() { tabbed.outline(common.relief()) } else { finished(&below(&tabbed.corners(), &raised), common.relief()) };
        self.with_grip_hole(Piece::new(self.name, outline), rise)
    }

    /// Whether its top is level.
    fn is_level(&self) -> bool {
        let first = self.top.first().map_or(0.0, |p| p[1]);
        self.top.iter().all(|p| (p[1] - first).abs() < 1e-9)
    }

    /// The piece with its grip hole, if it has room for one.
    fn with_grip_hole(&self, piece: Piece, rise: f64) -> Piece {
        let lowest = self.top.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
        let centre = [self.length / 2.0, rise + lowest - GRIP_MARGIN - self.grip / 2.0];
        if self.grip > 0.0 && centre[1] - self.grip / 2.0 > rise {
            piece.with_cut(circle(centre, self.grip / 2.0))
        } else {
            piece
        }
    }
}
