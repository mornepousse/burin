//! Writing a machine file block by block, the way a post processor file describes.

use super::{PostDef, PostJob};
use crate::arcs::Step;
use crate::toolpath::{Move, PostPath, Tool};
use std::collections::HashMap;
use types::{ArcFields, Wrote};

mod comment_text;
mod line_fields;
mod moves;
mod types;

struct Writer<'a> {
    wrote: Wrote,
    written_rate: Option<f64>,
    def: &'a PostDef,
    job: &'a PostJob<'a>,
    out: String,
    /// What each changing number was last written as.
    last: HashMap<String, String>,
    line: f64,
    at: [f64; 3],
    rate: f64,
    tool: Option<&'a Tool>,
    /// The file's tools, each once, in the order they are first used.
    tools: Vec<&'a Tool>,
    path_name: &'a str,
    path_notes: &'a str,
    dwell: f64,
    /// While an arc is written: its centre, and how far that is from where it starts.
    arc: Option<ArcFields>,
    /// Which line of a multi-line variable, or which tool of the list, is being written.
    note_line: usize,
}

impl<'a> Writer<'a> {
    /// A writer at the start of the file for these paths: nothing written yet, the tool at the job's home.
    fn new(def: &'a PostDef, job: &'a PostJob<'a>, paths: &[PostPath<'a>]) -> Writer<'a> {
        let mut tools: Vec<&Tool> = Vec::new();
        for path in paths {
            if !tools.contains(&path.tool) {
                tools.push(path.tool);
            }
        }
        Writer {
            wrote: Wrote::Header,
            written_rate: None,
            def,
            job,
            out: String::new(),
            last: HashMap::new(),
            line: def.line_start,
            at: job.home,
            rate: 0.0,
            tool: None,
            tools,
            path_name: "",
            path_notes: "",
            dwell: 0.0,
            arc: None,
            note_line: 0,
        }
    }
}

/// Writes the machine file the way the post processor describes.
pub fn render(def: &PostDef, paths: &[PostPath], job: &PostJob, arcs: Option<f64>) -> String {
    let tools = crate::toolpath::tools_in_job_unit(paths, job.job_metric);
    let paths = crate::toolpath::with_tools(paths, &tools);
    let mut w = Writer::new(def, job, &paths);
    let arcs = arcs.filter(|_| def.can_write_arcs());
    for (i, path) in paths.iter().enumerate() {
        let same_tool = w.tool == Some(path.tool);
        w.tool = Some(path.tool);
        w.path_name = path.name;
        w.path_notes = path.notes;
        w.rate = path.tool.feed;
        w.dwell = path.dwell;
        if i == 0 {
            w.write_block(&["HEADER"]);
            w.wrote = Wrote::Header;
        } else {
            // Each toolpath repeats everything rather than assume the machine remembers, unless the file says it does.
            if !same_tool || !def.remembers {
                w.last.clear();
            }
            w.wrote = Wrote::Segment;
            if !same_tool {
                w.write_block(&["TOOLCHANGE"]);
                w.wrote = Wrote::ToolChange;
            }
            w.write_block(&["NEW_SEGMENT"]);
        }
        write_moves(&mut w, path, arcs);
    }
    w.write_block(&["FOOTER"]);
    w.out
}

fn write_moves(w: &mut Writer, path: &PostPath, arcs: Option<f64>) {
    let tool = path.tool;
    let steps = steps_of(path, arcs);
    for (i, step) in steps.iter().enumerate() {
        let before = w.at;
        let m = match step {
            Step::Straight(m) => m,
            Step::Arc { end, centre, counter_clockwise } => {
                w.arc_move(tool, *end, *centre, *counter_clockwise);
                continue;
            }
        };
        let flat = (m.p[0] - before[0]).hypot(m.p[1] - before[1]);
        let rise = m.p[2] - before[2];
        // A move that goes nowhere would only write its G word (and maybe a rate) on its own line.
        if flat < burin_geometry::geom::SAME && rise.abs() < burin_geometry::geom::SAME && i > 0 && !w.def.skips_still {
            continue;
        }
        w.at = m.p;
        let still = w.def.skips_still && w.is_there();
        if m.rapid {
            if !still {
                w.fast_move(tool, flat, rise);
            }
            continue;
        }
        w.rate = crate::toolpath::move_rate(tool, before, m.p, path.slow);
        if !still {
            w.cutting_move(tool, flat, rise);
        }
        if path.dwell > 0.0 && flat < burin_geometry::geom::SAME && matches!(steps.get(i + 1), Some(Step::Straight(n)) if n.rapid) {
            w.write_block(&["DWELL_MOVE"]);
        }
    }
}

/// The steps a path is written as: its exact arcs when it has them, arcs fitted to its moves
/// within the distance given, or its moves as they are when no arcs are asked for.
fn steps_of(path: &PostPath, arcs: Option<f64>) -> Vec<Step> {
    let moves: &[Move] = path.moves;
    match (arcs, path.steps) {
        (Some(_), Some(exact)) => exact.to_vec(),
        (Some(tol), None) => crate::arcs::fit_arcs(moves, tol),
        _ => moves.iter().map(|m| Step::Straight(*m)).collect(),
    }
}
