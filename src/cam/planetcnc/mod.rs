//! Machine files for PlanetCNC, laid out like the jobs that machine already runs.
//! All of those use one tool to a file, so what happens between two tools is a careful guess.

use crate::arcs::{fit_arcs, Step};
use crate::cam::toolpath::{PostPath, Tool};
use std::fmt::Write;

mod last_written;
mod planet_job;
#[cfg(test)]
mod tests;

use last_written::LastWritten;
pub use planet_job::PlanetJob;

/// The name it has in the list of machine file formats.
pub const NAME: &str = "PlanetCNC (mm) (*.gcode)";

/// What ends every line of the file.
const LINE_END: &str = "\r\n";

pub fn gcode(paths: &[PostPath], job: &PlanetJob) -> String {
    let own = crate::cam::toolpath::tools_in_job_unit(paths, job.job_metric);
    let paths = crate::cam::toolpath::with_tools(paths, &own);
    let k = job.scale;
    let mut s = String::new();
    let mut tools: Vec<&Tool> = Vec::new();
    for p in &paths {
        if !tools.contains(&p.tool) {
            tools.push(p.tool);
        }
    }
    let _ = write!(s, "({}){LINE_END}", job.name);
    let _ = write!(s, "(Created: {}){LINE_END}", job.created);
    let _ = write!(s, "(Material Size: X={}, Y={}, Z={}){LINE_END}", mm(job.material[0]), mm(job.material[1]), mm(job.material[2]));
    let _ = write!(s, "(Tools:){LINE_END}");
    for t in &tools {
        let _ = write!(s, "({} = {}){LINE_END}", tool_number(&tools, t), t.name);
    }
    let _ = write!(s, "{LINE_END}G21 G17 G40 G49 G90 G91.1 G94{LINE_END}{LINE_END}");
    let mut current: Option<&Tool> = None;
    let mut written = LastWritten::default();
    for path in &paths {
        let tool = path.tool;
        if current != Some(tool) {
            if current.is_some() {
                let _ = write!(s, "M5{LINE_END}G49{LINE_END}");
            }
            let n = tool_number(&tools, tool);
            let _ = write!(s, "T{n} M6 ({}){LINE_END}G43 H{n}{LINE_END}S{:.2} M3{LINE_END}", tool.name, tool.rpm);
            current = Some(tool);
            written = LastWritten::default();
        }
        let _ = write!(s, "({}){LINE_END}", path.name);
        let moves = crate::cam::toolpath::working_moves(path.moves);
        let steps: Vec<Step> = match (job.arcs, path.steps) {
            (Some(_), Some(exact)) => crate::cam::toolpath::working_steps(exact).to_vec(),
            (Some(tol), None) => fit_arcs(moves, tol),
            _ => moves.iter().map(|m| Step::Straight(*m)).collect(),
        };
        let mut prev = path.moves.first().map_or([0.0; 3], |m| m.p);
        for (i, step) in steps.iter().enumerate() {
            let m = match step {
                Step::Straight(m) => m,
                Step::Arc { end, centre, counter_clockwise } => {
                    let (x, y) = ((end[0] - job.origin[0]) * k, (end[1] - job.origin[1]) * k);
                    // Arcs always name both ends of their move, and their centre from where they start.
                    let (ci, cj) = ((centre[0] - prev[0]) * k, (centre[1] - prev[1]) * k);
                    written.axis[0] = Some(mm(x));
                    written.axis[1] = Some(mm(y));
                    // Only an arc that also goes down says so; a flat one names no height.
                    let height = written.axis(2, (end[2] + job.z_shift) * k);
                    let feed = written.feed(crate::cam::toolpath::arc_rate(tool) * k);
                    let _ = write!(
                        s,
                        "{} X{} Y{}{height} I{} J{}{feed}{LINE_END}",
                        if *counter_clockwise { "G03" } else { "G02" },
                        mm(x),
                        mm(y),
                        mm(ci),
                        mm(cj)
                    );
                    prev = *end;
                    continue;
                }
            };
            let (x, y, z) = ((m.p[0] - job.origin[0]) * k, (m.p[1] - job.origin[1]) * k, (m.p[2] + job.z_shift) * k);
            let words = format!("{}{}{}", written.axis(0, x), written.axis(1, y), written.axis(2, z));
            if m.rapid {
                if !words.is_empty() {
                    let _ = write!(s, "G00{words}{LINE_END}");
                }
            } else {
                let flat = (m.p[0] - prev[0]).hypot(m.p[1] - prev[1]);
                let rate = crate::cam::toolpath::move_rate(tool, prev, m.p, path.slow) * k;
                if !words.is_empty() {
                    // Going straight down always states its speed.
                    if flat < crate::geom::SAME {
                        written.feed = None;
                    }
                    let feed = written.feed(rate);
                    let _ = write!(s, "G01{words}{feed}{LINE_END}");
                }
                if path.dwell > 0.0 && flat < crate::geom::SAME && matches!(steps.get(i + 1), Some(Step::Straight(n)) if n.rapid) {
                    let _ = write!(s, "G04 P{:.2}{LINE_END}", path.dwell);
                }
            }
            prev = m.p;
        }
    }
    let _ = write!(s, "M5{LINE_END}G49{LINE_END}G53 G00 Z#<_tc_safeheight>{LINE_END}M2{LINE_END}");
    s
}

/// The number a tool goes by: its own, or its place in the list when it has none.
fn tool_number(tools: &[&Tool], tool: &Tool) -> u32 {
    if tool.number > 0 {
        return tool.number;
    }
    tools.iter().position(|t| *t == tool).map_or(1, |i| i as u32 + 1)
}

/// The bytes to save: one byte per accented letter, as in the file this format comes from.
pub fn file_bytes(text: &str) -> Vec<u8> {
    text.chars().map(|c| if (c as u32) < 256 { c as u32 as u8 } else { b'?' }).collect()
}

/// A number with three decimals, never "-0.000".
fn mm(v: f64) -> String {
    let text = format!("{v:.3}");
    if text == "-0.000" {
        "0.000".to_string()
    } else {
        text
    }
}
