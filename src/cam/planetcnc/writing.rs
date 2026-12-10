//! The PlanetCNC file as it is written: its text so far, and each tool change, path and move added to it.

use super::{mm, tool_number, LastWritten, PlanetJob, LINE_END};
use crate::arcs::{fit_arcs, Step};
use crate::cam::toolpath::{Move, PostPath, Tool};
use std::fmt::Write;

/// The file being written: its text so far, and what the machine was last told.
pub(super) struct Writing<'a> {
    pub(super) job: &'a PlanetJob<'a>,
    pub(super) text: String,
    pub(super) written: LastWritten,
}

impl Writing<'_> {
    /// The lines that put `tool` in the spindle, after stopping the one before when there `was_one`.
    pub(super) fn change_tool(&mut self, tools: &[&Tool], tool: &Tool, was_one: bool) {
        if was_one {
            let _ = write!(self.text, "M5{LINE_END}G49{LINE_END}");
        }
        let n = tool_number(tools, tool);
        let _ = write!(self.text, "T{n} M6 ({}){LINE_END}G43 H{n}{LINE_END}S{:.2} M3{LINE_END}", tool.name, tool.rpm);
        self.written = LastWritten::default();
    }

    /// The moves of one path.
    pub(super) fn path(&mut self, path: &PostPath) {
        let moves = crate::cam::toolpath::working_moves(path.moves);
        let steps: Vec<Step> = match (self.job.arcs, path.steps) {
            (Some(_), Some(exact)) => crate::cam::toolpath::working_steps(exact).to_vec(),
            (Some(tol), None) => fit_arcs(moves, tol),
            _ => moves.iter().map(|m| Step::Straight(*m)).collect(),
        };
        let mut prev = path.moves.first().map_or([0.0; 3], |m| m.p);
        for (i, step) in steps.iter().enumerate() {
            match step {
                Step::Straight(m) => {
                    self.straight(path, prev, m, steps.get(i + 1));
                    prev = m.p;
                }
                Step::Arc { end, centre, counter_clockwise } => {
                    self.arc(path.tool, prev, *end, *centre, *counter_clockwise);
                    prev = *end;
                }
            }
        }
    }

    /// An arc from `prev` to `end`, about `centre`.
    fn arc(&mut self, tool: &Tool, prev: [f64; 3], end: [f64; 3], centre: [f64; 2], counter_clockwise: bool) {
        let (job, k) = (self.job, self.job.scale);
        let (x, y) = ((end[0] - job.origin[0]) * k, (end[1] - job.origin[1]) * k);
        // Arcs always name both ends of their move, and their centre from where they start.
        let (ci, cj) = ((centre[0] - prev[0]) * k, (centre[1] - prev[1]) * k);
        self.written.axis[0] = Some(mm(x));
        self.written.axis[1] = Some(mm(y));
        // Only an arc that also goes down says so; a flat one names no height.
        let height = self.written.axis(2, (end[2] + job.z_shift) * k);
        let feed = self.written.feed(crate::cam::toolpath::arc_rate(tool) * k);
        let _ = write!(
            self.text,
            "{} X{} Y{}{height} I{} J{}{feed}{LINE_END}",
            if counter_clockwise { "G03" } else { "G02" },
            mm(x),
            mm(y),
            mm(ci),
            mm(cj)
        );
    }

    /// A straight move from `prev` to `m`, fast or cutting, and the pause at the bottom of a drilled
    /// hole when the step after it, `next`, goes back up fast.
    fn straight(&mut self, path: &PostPath, prev: [f64; 3], m: &Move, next: Option<&Step>) {
        let (job, k) = (self.job, self.job.scale);
        let (x, y, z) = ((m.p[0] - job.origin[0]) * k, (m.p[1] - job.origin[1]) * k, (m.p[2] + job.z_shift) * k);
        let words = format!("{}{}{}", self.written.axis(0, x), self.written.axis(1, y), self.written.axis(2, z));
        if m.rapid {
            if !words.is_empty() {
                let _ = write!(self.text, "G00{words}{LINE_END}");
            }
        } else {
            let flat = (m.p[0] - prev[0]).hypot(m.p[1] - prev[1]);
            let rate = crate::cam::toolpath::move_rate(path.tool, prev, m.p, path.slow) * k;
            if !words.is_empty() {
                // Going straight down always states its speed.
                if flat < crate::geom::SAME {
                    self.written.feed = None;
                }
                let feed = self.written.feed(rate);
                let _ = write!(self.text, "G01{words}{feed}{LINE_END}");
            }
            if path.dwell > 0.0 && flat < crate::geom::SAME && matches!(next, Some(Step::Straight(n)) if n.rapid) {
                let _ = write!(self.text, "G04 P{:.2}{LINE_END}", path.dwell);
            }
        }
    }
}
