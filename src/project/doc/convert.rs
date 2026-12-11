//! Changing a project's unit, converting every stored length.

use super::Doc;
use crate::project::Units;

use crate::cam::arcs::Step;

use crate::cam::toolpath::Move;

use crate::geometry::geom::Path;

use std::collections::HashMap;
use std::sync::Arc;

impl Doc {
    /// Changes the unit of the job, converting every stored length.
    pub fn set_units(&mut self, units: Units) {
        if units == self.job.units {
            return;
        }
        let k = if units == Units::Mm { 25.4 } else { 1.0 / 25.4 };
        let in_step = self.toolpaths_in_step();
        self.convert_jobs(units, k);
        self.convert_guides_and_pictures(k);
        self.convert_shapes(k);
        self.convert_model(k);
        self.convert_toolpaths(k, units == Units::Mm);
        self.convert_machine(k);
        self.keep_in_step(&in_step);
    }

    /// Which toolpaths were worked out on their shapes as they are now.
    fn toolpaths_in_step(&self) -> Vec<bool> {
        let shapes = self.current_paths();
        self.toolpaths.iter().map(|t| t.op.paths == outlines_of(&t.op.source, &shapes)).collect()
    }

    /// Gives these toolpaths their shapes' lines in the new unit. A shape drawn afresh there
    /// rounds a little differently, which would otherwise pass for a shape that was changed.
    fn keep_in_step(&mut self, in_step: &[bool]) {
        let shapes = self.current_paths();
        for (tp, _) in self.toolpaths.iter_mut().zip(in_step).filter(|(t, same)| **same && !t.op.source.is_empty()) {
            let paths = outlines_of(&tp.op.source, &shapes);
            tp.op.tab_spots = crate::cam::toolpath::carry_tabs(&tp.op.paths, &paths, &tp.op.tab_spots);
            tp.op.paths = paths;
        }
    }

    /// Every sheet's material: its unit, sizes, origin and picture.
    fn convert_jobs(&mut self, units: Units, k: f64) {
        for j in std::iter::once(&mut self.job).chain(self.sheet_jobs.iter_mut()) {
            j.units = units;
            j.width *= k;
            j.height *= k;
            j.thickness *= k;
            j.spoil_board *= k;
            j.offset = [j.offset[0] * k, j.offset[1] * k];
            if let Some(p) = &mut j.picture {
                p.wide *= k;
            }
        }
    }

    fn convert_guides_and_pictures(&mut self, k: f64) {
        for g in &mut self.guides {
            g.at *= k;
            g.pivot *= k;
        }
        for b in &mut self.bitmaps {
            b.at = [b.at[0] * k, b.at[1] * k];
            b.width *= k;
        }
    }

    /// The shapes, each staying what it was drawn as.
    fn convert_shapes(&mut self, k: f64) {
        for v in &mut self.vectors {
            v.place(&|p| [p[0] * k, p[1] * k]);
        }
    }

    /// The 3D model's components and the outlines its levels are clipped to.
    fn convert_model(&mut self, k: f64) {
        for c in &mut self.components {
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
        for clip in self.levels.iter_mut().filter_map(|l| l.clip.as_mut()) {
            scale_paths(&mut clip.paths, k);
        }
    }

    /// The toolpaths' settings and their moves, kept ones included.
    fn convert_toolpaths(&mut self, k: f64, metric: bool) {
        for tp in &mut self.toolpaths {
            tp.op.change_units(k, metric);
            tp.moves = Arc::new(tp.moves.iter().map(|m| scaled_move(m, k)).collect());
            if tp.kept_moves.is_some() {
                tp.kept_moves = Some(tp.moves.clone());
            }
            if let Some(steps) = &tp.kept_steps {
                tp.kept_steps = Some(Arc::new(steps.iter().map(|s| scaled_step(s, k)).collect()));
            }
        }
    }

    /// The heights fast moves travel at and the home position.
    fn convert_machine(&mut self, k: f64) {
        let (m, home) = (self.machine, self.machine.home());
        self.machine = m
            .with_safe_z(m.safe_z() * k)
            .with_plunge_gap(m.plunge_gap() * k)
            .with_gap_above(m.gap_above() * k)
            .with_gap_below(m.gap_below().map(|g| g * k))
            .with_home([home[0] * k, home[1] * k, home[2] * k]);
    }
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
