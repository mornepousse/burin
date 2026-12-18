//! The painter: follows a page's drawing commands and keeps the paths they paint.

use super::postscript::ShortNames;
use crate::import::Budget;
use crate::import::{LeftOut, LeftOuts};
use burin_geometry::geom::{Path, P};
pub(super) use document::{Document, Found, NoDocument};
use std::rc::Rc;
use types::Pen;

mod document;
mod drawing_commands;
mod path;
mod types;

/// The bytes read again to draw forms, each time counted, and to look through resources, once
/// for each: a long form drawn many times would otherwise take hours.
#[cfg(not(test))]
const WORK_BYTES_BUDGET: usize = 2_000_000_000;
/// Smaller in tests, so a hostile file reaches it quickly.
#[cfg(test)]
const WORK_BYTES_BUDGET: usize = 20_000_000;

/// Follows a page's drawing commands, with the transforms in force.
pub(super) struct Painter {
    /// How far a step drawn for a curve may stray from it, in the job's unit.
    sag: f64,
    ctm: [f64; 6],
    saved: Vec<([f64; 6], Option<Pen>)>,
    pen: Pen,
    pub(super) objects: Vec<Vec<Path>>,
    pub(super) left_out: LeftOuts,
    pub(super) resources: Rc<[u8]>,
    depth: usize,
    forms_drawn: usize,
    /// The marked parts open, each with whether it is on a hidden layer.
    marked: Vec<bool>,
    short_names: ShortNames,
    /// Text that doesn't show: the words under a scanned page.
    unseen_text: bool,
    /// The block of text in hand has been counted.
    text_counted: bool,
    /// The points that may still be made, copies of the path kept by `gsave` counted.
    budget: Budget,
    /// The bytes that may still be read again for forms and look-ups.
    work: Budget,
}

impl Painter {
    pub(super) fn new(ctm: [f64; 6], sag: f64) -> Painter {
        Painter {
            sag,
            ctm,
            saved: Vec::new(),
            pen: Pen::default(),
            objects: Vec::new(),
            left_out: LeftOuts::default(),
            resources: Rc::from([]),
            depth: 0,
            forms_drawn: 0,
            marked: Vec::new(),
            short_names: ShortNames::default(),
            unseen_text: false,
            text_counted: false,
            budget: Budget::points_of_one_file(),
            work: Budget::of_work(WORK_BYTES_BUDGET),
        }
    }

    /// Takes room for `n` more points of the path; false, the path then left out, when there
    /// is none.
    fn room(&mut self, n: usize) -> bool {
        if self.budget.take_points(n) {
            self.pen.points += n;
            return true;
        }
        self.pen.cut = true;
        false
    }

    /// Counts something left out, or hidden.
    fn leave_out(&mut self, kind: LeftOut) {
        let hidden = self.marked.contains(&true);
        self.left_out.add(if hidden { LeftOut::Hidden } else { kind });
    }

    fn place(&self, x: f64, y: f64) -> P {
        let m = self.ctm;
        [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]]
    }
}
