//! Changing a project's unit, converting every stored length.

use super::Doc;
use crate::Units;

use burin_cam::arcs::Step;

use burin_cam::toolpath::{Machine, Move};

use burin_geometry::geom::Path;

use std::collections::HashMap;

/// A new job's height to travel at and to slow down from, in millimetres: high enough for clamps,
/// and lowered by the person to suit, rather than raised after a crash.
const FIRST_TRAVEL_MM: f64 = 15.0;
/// A new job's height to start and end at, in millimetres.
const FIRST_HOME_MM: f64 = 25.0;

impl Doc {
    /// Changes the unit of the job, converting every stored length.
    pub fn set_units(&mut self, units: Units) {
        if units == self.job.units {
            return;
        }
        let k = if units == Units::Mm { 25.4 } else { 1.0 / 25.4 };
        let in_step = toolpaths_in_step(self);
        convert_jobs(self, units, k);
        convert_guides_and_pictures(self, k);
        convert_shapes(self, k);
        convert_model(self, k);
        convert_toolpaths(self, k, units == Units::Mm);
        convert_machine(self, units, k);
        keep_in_step(self, &in_step);
    }
}

/// Which toolpaths were worked out on their shapes as they are now.
fn toolpaths_in_step(doc: &Doc) -> Vec<bool> {
    let shapes = doc.vectors.current_paths();
    doc.toolpaths.iter().map(|t| t.op.paths == outlines_of(&t.op.source, &shapes)).collect()
}

/// Gives these toolpaths their shapes' lines in the new unit. A shape drawn afresh there
/// rounds a little differently, which would otherwise pass for a shape that was changed.
fn keep_in_step(doc: &mut Doc, in_step: &[bool]) {
    let shapes = doc.vectors.current_paths();
    for (tp, _) in doc.toolpaths.iter_mut().zip(in_step).filter(|(t, same)| **same && !t.op.source.is_empty()) {
        let paths = outlines_of(&tp.op.source, &shapes);
        tp.op.tab_spots = burin_cam::toolpath::carry_tabs(&tp.op.paths, &paths, &tp.op.tab_spots);
        tp.op.paths = paths;
    }
}

/// Every sheet's material: its unit, sizes, origin and picture.
fn convert_jobs(doc: &mut Doc, units: Units, k: f64) {
    for j in std::iter::once(&mut doc.job).chain(doc.sheet_jobs.iter_mut()) {
        j.change_units(units, k);
    }
}

fn convert_guides_and_pictures(doc: &mut Doc, k: f64) {
    for g in &mut doc.guides {
        g.at *= k;
        g.pivot *= k;
    }
    for b in &mut doc.bitmaps {
        b.at = [b.at[0] * k, b.at[1] * k];
        b.width *= k;
    }
}

/// The shapes, each staying what it was drawn as.
fn convert_shapes(doc: &mut Doc, k: f64) {
    for v in &mut doc.vectors {
        v.place(&|p| [p[0] * k, p[1] * k]);
    }
}

/// The 3D model's components and the outlines its levels are clipped to.
fn convert_model(doc: &mut Doc, k: f64) {
    for c in &mut doc.components {
        scale_paths(&mut c.paths, k);
        c.height *= k;
        c.base *= k;
        if let Some(limit) = c.shaping.as_mut().and_then(|s| s.limit.as_mut()) {
            *limit *= k;
        }
        if let Some(map) = &mut c.surface {
            map.at = [map.at[0] * k, map.at[1] * k];
            map.width *= k;
        }
    }
    for clip in doc.levels.iter_mut().filter_map(|l| l.clip.as_mut()) {
        scale_paths(&mut clip.paths, k);
    }
}

/// The toolpaths' settings and their moves, kept ones included.
fn convert_toolpaths(doc: &mut Doc, k: f64, metric: bool) {
    for tp in &mut doc.toolpaths {
        tp.op.change_units(k, metric);
        tp.change_moves(|m| scaled_move(m, k), |s| scaled_step(s, k));
    }
}

/// A new job's heights in this unit, each a plain number in inches too.
pub(super) fn first_machine(units: Units) -> Machine {
    let travel = units.default_length(FIRST_TRAVEL_MM);
    Machine::new(travel, [0.0, 0.0, units.default_length(FIRST_HOME_MM)], travel)
}

/// Whether these heights are still a new job's own, in this unit.
fn first_heights(m: &Machine, units: Units) -> bool {
    let first = first_machine(units);
    m.safe_z() == first.safe_z()
        && m.plunge_gap() == first.plunge_gap()
        && m.home() == first.home()
        && m.gap_above() == 0.0
        && m.gap_below().is_none()
}

/// The heights fast moves travel at and the home position. Heights still a new job's own become
/// the new unit's own (15 mm and 0.6 inch, not 15.24 mm), the others are converted.
fn convert_machine(doc: &mut Doc, units: Units, k: f64) {
    let before = if units == Units::Mm { Units::Inches } else { Units::Mm };
    if first_heights(&doc.machine, before) {
        doc.machine = first_machine(units);
        return;
    }
    let (m, home) = (doc.machine, doc.machine.home());
    doc.machine = m
        .with_safe_z(m.safe_z() * k)
        .with_plunge_gap(m.plunge_gap() * k)
        .with_gap_above(m.gap_above() * k)
        .with_gap_below(m.gap_below().map(|g| g * k))
        .with_home([home[0] * k, home[1] * k, home[2] * k]);
}

/// The lines of these shapes, in this order.
fn outlines_of(ids: &[u64], shapes: &HashMap<u64, Vec<Path>>) -> Vec<Path> {
    ids.iter().filter_map(|id| shapes.get(id)).flatten().cloned().collect()
}

fn scale_paths(paths: &mut [Path], k: f64) {
    for p in paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
        p[0] *= k;
        p[1] *= k;
    }
}

fn scaled_move(m: &Move, k: f64) -> Move {
    Move { p: [m.p[0] * k, m.p[1] * k, m.p[2] * k], rapid: m.rapid, join: m.join }
}

fn scaled_step(s: &Step, k: f64) -> Step {
    match s {
        Step::Straight(m) => Step::Straight(scaled_move(m, k)),
        Step::Arc { end, centre, counter_clockwise } => Step::Arc {
            end: [end[0] * k, end[1] * k, end[2] * k],
            centre: [centre[0] * k, centre[1] * k],
            counter_clockwise: *counter_clockwise,
        },
    }
}
