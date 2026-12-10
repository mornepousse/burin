//! Writing a machine file block by block, the way a post processor file describes.

use super::fields::tokens_in;
use super::{PostDef, PostJob};
use crate::arcs::Step;
use crate::cam::toolpath::{Move, PostPath, Tool};
use std::collections::HashMap;

/// What the last line written was, as far as the choice of the next block goes.
#[derive(Clone, Copy, PartialEq)]
enum Wrote {
    Header,
    ToolChange,
    Segment,
    Rapid,
    Feed,
    Plunge,
    Retract,
    Clockwise,
    CounterClockwise,
}

#[derive(Clone, Copy)]
struct ArcFields {
    centre: [f64; 2],
    from_start: [f64; 2],
    radius: f64,
}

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
    path_name: &'a str,
    path_notes: &'a str,
    dwell: f64,
    /// While an arc is written: its centre, and how far that is from where it starts.
    arc: Option<ArcFields>,
    /// Which line of a multi-line variable is being written.
    note_line: usize,
}

impl Writer<'_> {
    fn number(&self, token: &str) -> Option<f64> {
        let j = self.job;
        let k = j.scale;
        let z = |v: f64| (v + j.z_shift) * k;
        Some(match token {
            "X" => (self.at[0] - j.origin[0]) * k,
            "Y" => (self.at[1] - j.origin[1]) * k,
            "Z" => z(self.at[2]),
            "XH" => (j.home[0] - j.origin[0]) * k,
            "YH" => (j.home[1] - j.origin[1]) * k,
            "ZH" => z(j.home[2]),
            "SAFEZ" => z(j.safe_z),
            "F" => self.rate * k,
            "FC" => self.tool?.feed * k,
            "FP" => self.tool?.plunge * k,
            "S" => self.tool?.rpm,
            "T" => self.tool?.number as f64,
            "N" => self.line,
            "DWELL" => self.dwell,
            "I" => self.arc?.from_start[0] * k,
            "J" => self.arc?.from_start[1] * k,
            "IA" => (self.arc?.centre[0] - j.origin[0]) * k,
            "JA" => (self.arc?.centre[1] - j.origin[1]) * k,
            "R" => self.arc?.radius * k,
            "XMIN" => (0.0 - j.origin[0]) * k,
            "YMIN" => (0.0 - j.origin[1]) * k,
            "XMAX" => (j.size[0] - j.origin[0]) * k,
            "YMAX" => (j.size[1] - j.origin[1]) * k,
            "ZMIN" => z(-j.size[2]),
            "ZMAX" => z(0.0),
            "XLENGTH" => j.size[0] * k,
            "YLENGTH" => j.size[1] * k,
            "ZLENGTH" => j.size[2] * k,
            _ => return None,
        })
    }

    fn field(&mut self, token: &str) -> String {
        if let Some(value) = self.number(token) {
            let text = match self.def.formats.get(token) {
                Some(format) => {
                    let written = format.write(value);
                    // A missing centre would be read as zero by the machine: always write it.
                    let centre = matches!(token, "I" | "J" | "IA" | "JA" | "R");
                    if !format.always && !centre {
                        if self.last.get(token) == Some(&written) {
                            return String::new();
                        }
                        self.last.insert(token.to_string(), written.clone());
                    }
                    written
                }
                None if token == "T" || token == "S" || token == "N" => format!("{value:.0}"),
                None => format!("{value:.3}"),
            };
            if token == "N" {
                self.line += self.def.line_step;
                if self.line > self.def.line_max {
                    self.line = self.def.line_start;
                }
            }
            return text;
        }
        let tool = self.tool;
        let text = match token {
            "FILE_NOTES" => return self.note(self.job.notes),
            "TOOL_NOTES" => return self.note(tool.map_or("", |t| t.notes.as_str())),
            "TOOLPATH_NOTES" => return self.note(self.path_notes),
            "TP_FILENAME" | "PATHNAME" => self.job.file_name.to_string(),
            "TP_DIR" => String::new(),
            "TP_EXT" => self.def.extension.clone(),
            "TOOLPATH_NAME" | "TOOLPATHS_OUTPUT" => self.path_name.to_string(),
            "TOOLNAME" | "TOOL_NAME" => tool.map_or(String::new(), |t| t.name.clone()),
            "TOOL_DIAMETER" => tool.map_or(String::new(), |t| format!("{:.3}", t.dia * self.job.scale)),
            "DATE" => self.job.date.clone(),
            "TIME" => self.job.time.clone(),
            "PRODUCT" => "Burin".to_string(),
            "UNITS" => {
                if self.job.metric {
                    "mm".to_string()
                } else {
                    "inch".to_string()
                }
            }
            // Burin's own fields: LinuxCNC's corner tolerance, when asked for in Machine files,
            "G64" => self.job.blend.map_or(String::new(), |p| format!("G64 P{p:.4}")),
            // and the code that sets the file's unit, for files written in the job's.
            "UNIT_CODE" => {
                if self.job.metric {
                    "G21".to_string()
                } else {
                    "G20".to_string()
                }
            }
            _ => String::new(),
        };
        self.substituted(&text)
    }

    /// Text fields go through the file's own list of characters to change.
    fn substituted(&self, text: &str) -> String {
        text.chars().map(|c| self.def.substitute.iter().find(|(from, _)| *from == c).map_or(c, |(_, to)| *to)).collect()
    }

    /// One line of notes. They're the person's own words and usually land inside a G-code comment:
    /// a bracket closing it early would turn the rest of the line into a command. So a file with no
    /// list of its own still gets these two changed.
    fn note(&self, text: &str) -> String {
        let line = note_lines(text).get(self.note_line).copied().unwrap_or("");
        let done = self.substituted(line);
        if self.def.substitute.is_empty() {
            done.replace('(', "[").replace(')', "]")
        } else {
            done
        }
    }

    /// How many times a line of the file has to be written, for the notes in it.
    fn times_for(&self, line: &str) -> usize {
        let tool = self.tool.map_or("", |t| t.notes.as_str());
        tokens_in(line)
            .iter()
            .map(|t| match t.as_str() {
                "FILE_NOTES" => note_lines(self.job.notes).len(),
                "TOOL_NOTES" => note_lines(tool).len(),
                "TOOLPATH_NOTES" => note_lines(self.path_notes).len(),
                _ => 1,
            })
            .max()
            .unwrap_or(1)
    }

    fn write_block(&mut self, names: &[&str]) {
        let Some(lines) = names.iter().find_map(|n| self.def.blocks.get(*n)) else { return };
        for line in lines.clone() {
            for note_line in 0..self.times_for(&line) {
                self.note_line = note_line;
                let mut text = String::new();
                let mut rest = line.as_str();
                while let Some(start) = rest.find('[') {
                    text.push_str(&rest[..start]);
                    let after = &rest[start + 1..];
                    match after.find(']') {
                        Some(end) => {
                            text.push_str(&self.field(&after[..end].trim().to_uppercase()));
                            rest = &after[end + 1..];
                        }
                        None => {
                            text.push('[');
                            rest = after;
                        }
                    }
                }
                text.push_str(rest);
                // A line made only of fields that had nothing to say (a corner tolerance not asked
                // for) goes; a line left empty on purpose stays.
                if text.trim().is_empty() && !line.trim().is_empty() {
                    continue;
                }
                self.out.push_str(&text);
                self.out.push_str(&self.def.line_ending);
            }
        }
    }
}

impl Writer<'_> {
    fn has(&self, block: &str) -> bool {
        self.def.blocks.contains_key(block)
    }

    fn rapid(&mut self, tool: &Tool) {
        let changed = self.wrote != Wrote::Rapid;
        if changed && matches!(self.wrote, Wrote::Header | Wrote::ToolChange) && self.has("INITIAL_RAPID_MOVE") {
            self.write_block(&["INITIAL_RAPID_MOVE"]);
        } else if changed && self.has("FIRST_RAPID_MOVE") {
            self.write_block(&["FIRST_RAPID_MOVE"]);
        } else if self.has("RAPID_MOVE") {
            self.write_block(&["RAPID_MOVE"]);
        } else {
            self.rate = tool.feed;
            self.feed();
            return;
        }
        self.wrote = Wrote::Rapid;
    }

    fn feed(&mut self) {
        if self.wrote != Wrote::Feed {
            self.write_block(&["FIRST_FEED_MOVE", "FEED_MOVE"]);
        } else {
            self.write_block(&["FEED_MOVE", "FIRST_FEED_MOVE"]);
        }
        self.wrote = Wrote::Feed;
    }

    fn plunge(&mut self) {
        if self.wrote != Wrote::Plunge && self.has("FIRST_PLUNGE_MOVE") {
            self.write_block(&["FIRST_PLUNGE_MOVE"]);
        } else if self.has("PLUNGE_MOVE") {
            self.write_block(&["PLUNGE_MOVE"]);
        } else {
            self.feed();
        }
        self.wrote = Wrote::Plunge;
    }

    fn retract(&mut self, tool: &Tool) {
        if self.has("RETRACT_MOVE") {
            self.write_block(&["RETRACT_MOVE"]);
        } else {
            self.rapid(tool);
        }
        self.wrote = Wrote::Retract;
    }

    /// Says so ahead of the move, where the file has a line for a new cutting rate.
    fn note_rate(&mut self) {
        if self.written_rate != Some(self.rate) && self.has("FEED_RATE_CHANGE") {
            self.write_block(&["FEED_RATE_CHANGE"]);
        }
        self.written_rate = Some(self.rate);
    }
}

/// Writes the machine file the way the post processor describes.
pub fn render(def: &PostDef, paths: &[PostPath], job: &PostJob, arcs: Option<f64>) -> String {
    let tools = crate::cam::toolpath::tools_in_job_unit(paths, job.job_metric);
    let paths = crate::cam::toolpath::with_tools(paths, &tools);
    let mut w = Writer {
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
        path_name: "",
        path_notes: "",
        dwell: 0.0,
        arc: None,
        note_line: 0,
    };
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
            // Each toolpath repeats everything rather than assume the machine remembers.
            w.last.clear();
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
    let moves: &[Move] = path.moves;
    let tool = path.tool;
    let steps: Vec<Step> = match (arcs, path.steps) {
        (Some(_), Some(exact)) => exact.to_vec(),
        (Some(tol), None) => crate::arcs::fit_arcs(moves, tol),
        _ => moves.iter().map(|m| Step::Straight(*m)).collect(),
    };
    for (i, step) in steps.iter().enumerate() {
        let before = w.at;
        let m = match step {
            Step::Straight(m) => m,
            Step::Arc { end, centre, counter_clockwise } => {
                let radius = (before[0] - centre[0]).hypot(before[1] - centre[1]);
                w.arc = Some(ArcFields { centre: *centre, from_start: [centre[0] - before[0], centre[1] - before[1]], radius });
                w.at = *end;
                w.rate = crate::cam::toolpath::arc_rate(tool);
                w.note_rate();
                let kind = if *counter_clockwise { Wrote::CounterClockwise } else { Wrote::Clockwise };
                let names: [&str; 2] = match (*counter_clockwise, w.wrote != kind) {
                    (false, true) => ["FIRST_CW_ARC_MOVE", "CW_ARC_MOVE"],
                    (false, false) => ["CW_ARC_MOVE", "FIRST_CW_ARC_MOVE"],
                    (true, true) => ["FIRST_CCW_ARC_MOVE", "CCW_ARC_MOVE"],
                    (true, false) => ["CCW_ARC_MOVE", "FIRST_CCW_ARC_MOVE"],
                };
                w.write_block(&names);
                w.arc = None;
                w.wrote = kind;
                continue;
            }
        };
        let flat = (m.p[0] - before[0]).hypot(m.p[1] - before[1]);
        let rise = m.p[2] - before[2];
        // A move that goes nowhere would only write its G word (and maybe a rate) on its own line.
        if flat < crate::geom::SAME && rise.abs() < crate::geom::SAME && i > 0 {
            continue;
        }
        w.at = m.p;
        if m.rapid {
            if flat < crate::geom::SAME && rise < 0.0 && !w.def.rapid_plunge {
                w.rate = tool.plunge;
                w.note_rate();
                w.plunge();
            } else if flat < crate::geom::SAME && rise > 0.0 {
                w.retract(tool);
            } else {
                w.rapid(tool);
            }
            continue;
        }
        w.rate = crate::cam::toolpath::move_rate(tool, before, m.p, path.slow);
        w.note_rate();
        if flat < crate::geom::SAME && rise < 0.0 {
            w.plunge();
        } else if flat < crate::geom::SAME && rise > 0.0 {
            w.retract(tool);
        } else {
            w.feed();
        }
        if path.dwell > 0.0 && flat < crate::geom::SAME && matches!(steps.get(i + 1), Some(Step::Straight(n)) if n.rapid) {
            w.write_block(&["DWELL_MOVE"]);
        }
    }
}

/// The lines of a multi-line variable: blank ones go, and a line stops at a carriage return. With
/// nothing in it there is still one line, empty.
fn note_lines(text: &str) -> Vec<&str> {
    let lines: Vec<&str> = text.split('\n').map(|l| l.split('\r').next().unwrap_or("")).filter(|l| !l.is_empty()).collect();
    if lines.is_empty() {
        vec![""]
    } else {
        lines
    }
}
