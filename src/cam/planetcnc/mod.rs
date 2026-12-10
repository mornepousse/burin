//! Machine files for PlanetCNC, laid out like the jobs that machine already runs.
//! All of those use one tool to a file, so what happens between two tools is a careful guess.

use crate::cam::toolpath::{PostPath, Tool};
use std::fmt::Write;

mod last_written;
mod planet_job;
#[cfg(test)]
mod tests;
mod writing;

use last_written::LastWritten;
pub use planet_job::PlanetJob;
use writing::Writing;

/// The name it has in the list of machine file formats.
pub const NAME: &str = "PlanetCNC (mm) (*.gcode)";

/// What ends every line of the file.
const LINE_END: &str = "\r\n";

pub fn gcode(paths: &[PostPath], job: &PlanetJob) -> String {
    let own = crate::cam::toolpath::tools_in_job_unit(paths, job.job_metric);
    let paths = crate::cam::toolpath::with_tools(paths, &own);
    let mut tools: Vec<&Tool> = Vec::new();
    for p in &paths {
        if !tools.contains(&p.tool) {
            tools.push(p.tool);
        }
    }
    let mut file = Writing { job, text: header(job, &tools), written: LastWritten::default() };
    let mut current: Option<&Tool> = None;
    for path in &paths {
        let tool = path.tool;
        if current != Some(tool) {
            file.change_tool(&tools, tool, current.is_some());
            current = Some(tool);
        }
        let _ = write!(file.text, "({}){LINE_END}", path.name);
        file.path(path);
    }
    let _ = write!(file.text, "M5{LINE_END}G49{LINE_END}G53 G00 Z#<_tc_safeheight>{LINE_END}M2{LINE_END}");
    file.text
}

/// The head of the file: the job's name and date, its material, its tools, and the line that sets the machine up.
fn header(job: &PlanetJob, tools: &[&Tool]) -> String {
    let mut s = String::new();
    let _ = write!(s, "({}){LINE_END}", job.name);
    let _ = write!(s, "(Created: {}){LINE_END}", job.created);
    let _ = write!(s, "(Material Size: X={}, Y={}, Z={}){LINE_END}", mm(job.material[0]), mm(job.material[1]), mm(job.material[2]));
    let _ = write!(s, "(Tools:){LINE_END}");
    for t in tools {
        let _ = write!(s, "({} = {}){LINE_END}", tool_number(tools, t), t.name);
    }
    let _ = write!(s, "{LINE_END}G21 G17 G40 G49 G90 G91.1 G94{LINE_END}{LINE_END}");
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
