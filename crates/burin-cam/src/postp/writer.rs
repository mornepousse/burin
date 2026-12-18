//! Writing a machine file block by block, the way a post processor file describes.

use super::fields::tokens_in;
use super::{PostDef, PostJob};
use crate::arcs::Step;
use crate::toolpath::{one_line, Move, PostPath, Tool};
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
            "T" => self.tool_number(self.tool?),
            "LIST_T" => self.tool_number(self.tools.get(self.note_line)?),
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

    /// The number a tool goes by: its own, or its place in the list when it has none and the file
    /// asks for that.
    fn tool_number(&self, tool: &Tool) -> f64 {
        let place = self.tools.iter().position(|t| *t == tool).filter(|_| tool.number == 0 && self.def.numbers_tools);
        place.map_or(f64::from(tool.number), |i| i as f64 + 1.0)
    }

    /// A field of a line, `[X]`, or `[X!]` to have it written even when it hasn't changed. `after`
    /// is what the line has after the field.
    fn field(&mut self, token: &str, after: &str) -> String {
        let (token, forced) = token.strip_suffix('!').map_or((token, false), |t| (t, true));
        match self.number(token) {
            Some(value) => self.number_field(token, value, forced),
            None => self.text_field(token, after),
        }
    }

    /// A field that is a number, in the file's format for it: nothing when it is one written only
    /// when it changes, it has not, and it isn't `forced`.
    fn number_field(&mut self, token: &str, value: f64, forced: bool) -> String {
        let text = match self.def.formats.get(token) {
            Some(format) => {
                let written = format.write(value);
                // A missing centre would be read as zero by the machine: always write it.
                let centre = matches!(token, "I" | "J" | "IA" | "JA" | "R");
                if !format.always && !centre {
                    if !forced && self.last.get(token) == Some(&written) {
                        return String::new();
                    }
                    self.last.insert(token.to_string(), written.clone());
                }
                written
            }
            None if token == "T" || token == "LIST_T" || token == "S" || token == "N" => format!("{value:.0}"),
            None => format!("{value:.3}"),
        };
        if token == "N" {
            self.line += self.def.line_step;
            if self.line > self.def.line_max {
                self.line = self.def.line_start;
            }
        }
        text
    }

    /// A field that is text: a name, a date, the notes, or one of Burin's own. `after` is what the
    /// line has after the field.
    fn text_field(&self, token: &str, after: &str) -> String {
        let tool = self.tool;
        let text = match token {
            "FILE_NOTES" => return self.note(self.job.notes, after),
            "TOOL_NOTES" => return self.note(tool.map_or("", |t| t.notes.as_str()), after),
            "TOOLPATH_NOTES" => return self.note(self.path_notes, after),
            "TP_FILENAME" | "PATHNAME" => crate::toolpath::plain_text(self.job.file_name),
            "TP_DIR" => String::new(),
            "TP_EXT" => self.def.extension.clone(),
            "TOOLPATH_NAME" | "TOOLPATHS_OUTPUT" => crate::toolpath::plain_text(self.path_name),
            "TOOLNAME" | "TOOL_NAME" => tool.map_or(String::new(), |t| crate::toolpath::plain_text(&t.name)),
            "LIST_TOOLNAME" => self.tools.get(self.note_line).map_or(String::new(), |t| crate::toolpath::plain_text(&t.name)),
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
        // The file's own list first: whatever it changes a character to, the cleaning comes after.
        not_acted_on(in_one_comment(one_line(&self.substituted(&text)), after), after)
    }

    /// Text fields go through the file's own list of characters to change.
    fn substituted(&self, text: &str) -> String {
        text.chars().map(|c| self.def.substitute.iter().find(|(from, _)| *from == c).map_or(c, |(_, to)| *to)).collect()
    }

    /// One line of notes. They're the person's own words and usually land inside a G-code comment:
    /// a bracket closing it early would turn the rest of the line into a command. So brackets the
    /// file's own list left are changed too. `after` is what the line has after the field.
    fn note(&self, text: &str, after: &str) -> String {
        let line = note_lines(text).get(self.note_line).copied().unwrap_or("");
        not_acted_on(one_line(&self.substituted(line)).replace('(', "[").replace(')', "]"), after)
    }

    /// How many times a line of the file has to be written, for the notes in it or the list of the tools.
    fn times_for(&self, line: &str) -> usize {
        let tool = self.tool.map_or("", |t| t.notes.as_str());
        tokens_in(line)
            .iter()
            .map(|t| match t.as_str() {
                "FILE_NOTES" => note_lines(self.job.notes).len(),
                "TOOL_NOTES" => note_lines(tool).len(),
                "TOOLPATH_NOTES" => note_lines(self.path_notes).len(),
                "LIST_T" | "LIST_TOOLNAME" => self.tools.len(),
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
                            text.push_str(&self.field(&after[..end].trim().to_uppercase(), &after[end + 1..]));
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

    /// Whether the machine is already where the tool now is, as far as the file's numbers tell.
    fn is_there(&self) -> bool {
        ["X", "Y", "Z"].iter().all(|token| {
            let (Some(format), Some(value)) = (self.def.formats.get(*token), self.number(token)) else { return false };
            !format.always && self.last.get(*token) == Some(&format.write(value))
        })
    }

    /// Says so ahead of the move, where the file has a line for a new cutting rate.
    fn note_rate(&mut self) {
        if self.written_rate != Some(self.rate) && self.has("FEED_RATE_CHANGE") {
            self.write_block(&["FEED_RATE_CHANGE"]);
        }
        self.written_rate = Some(self.rate);
    }

    /// An arc from where the tool is to `end`, about `centre`.
    fn arc_move(&mut self, tool: &Tool, end: [f64; 3], centre: [f64; 2], counter_clockwise: bool) {
        let before = self.at;
        let radius = (before[0] - centre[0]).hypot(before[1] - centre[1]);
        self.arc = Some(ArcFields { centre, from_start: [centre[0] - before[0], centre[1] - before[1]], radius });
        self.at = end;
        self.rate = crate::toolpath::arc_rate(tool);
        self.note_rate();
        let kind = if counter_clockwise { Wrote::CounterClockwise } else { Wrote::Clockwise };
        let names: [&str; 2] = match (counter_clockwise, self.wrote != kind) {
            (false, true) => ["FIRST_CW_ARC_MOVE", "CW_ARC_MOVE"],
            (false, false) => ["CW_ARC_MOVE", "FIRST_CW_ARC_MOVE"],
            (true, true) => ["FIRST_CCW_ARC_MOVE", "CCW_ARC_MOVE"],
            (true, false) => ["CCW_ARC_MOVE", "FIRST_CCW_ARC_MOVE"],
        };
        self.write_block(&names);
        self.arc = None;
        self.wrote = kind;
    }

    /// A fast move to where the tool now is, `flat` along and `rise` up from where it was: straight
    /// down at the plunge rate when the file asks for that, a retract straight up, or a fast move.
    fn fast_move(&mut self, tool: &Tool, flat: f64, rise: f64) {
        if flat < burin_geometry::geom::SAME && rise < 0.0 && !self.def.rapid_plunge {
            self.rate = tool.plunge;
            self.note_rate();
            self.plunge();
        } else if flat < burin_geometry::geom::SAME && rise > 0.0 {
            self.retract(tool);
        } else {
            self.rapid(tool);
        }
    }

    /// A cutting move to where the tool now is, at the rate already set: a plunge straight down, a
    /// retract straight up (at the rate set, where the file has a line for that), or a cut.
    fn cutting_move(&mut self, tool: &Tool, flat: f64, rise: f64) {
        self.note_rate();
        if flat < burin_geometry::geom::SAME && rise < 0.0 {
            self.plunge();
        } else if flat < burin_geometry::geom::SAME && rise > 0.0 {
            if self.has("FEED_RETRACT_MOVE") {
                self.write_block(&["FEED_RETRACT_MOVE"]);
                self.wrote = Wrote::Retract;
            } else {
                self.retract(tool);
            }
        } else {
            self.feed();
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

/// A name or other text field as it can stand inside a comment of the line, `after` being what
/// the line has after it: it must not close the comment early, nor open one that swallows the
/// rest. Brackets the file's own list left are changed, all but one group that ends the text when no
/// other field comes after it on the line, `(End Mill (3 mm))`, as some machines' own files have
/// it: a machine that ends the comment at that group's bracket then finds only the file's own
/// words after it, never another name.
fn in_one_comment(text: String, after: &str) -> String {
    let opens = text.matches('(').count();
    let closes = text.matches(')').count();
    let one_group_at_end = opens == 1 && closes == 1 && text.ends_with(')') && text.find('(') < text.find(')');
    if opens + closes == 0 || (one_group_at_end && !after.contains('[')) {
        text
    } else {
        text.replace('(', "[").replace(')', "]")
    }
}

/// Words that make some machines act on a comment that starts with them and a comma: show it, write
/// it to a file, stop. Ordinary words, so a name that only starts with one is left alone.
const ACTED_ON_WITH_COMMA: [&str; 4] = ["debug", "print", "log", "abort"];

/// Words a machine acts on at the start of a comment that are no ordinary words, some taking no comma
/// (`LOGCLOSE`, `PROBEOPEN file`): open or empty a file, run a script, show a message. Guarded whatever
/// follows them.
const ACTED_ON_ANY_WAY: [&str; 9] = ["msg", "logopen", "logappend", "logclose", "py", "pyrun", "pyreload", "probeopen", "probeclose"];

/// Text that may start a comment, `after` being what the line has after it, with a mark in front when
/// it starts with a word a machine acts on: one of [`ACTED_ON_ANY_WAY`], or one of
/// [`ACTED_ON_WITH_COMMA`] with a comma after it (spaces allowed before the comma), in the text or,
/// when the text is only that word, in what comes after it on the line.
fn not_acted_on(text: String, after: &str) -> String {
    let start = text.trim_start();
    let word = start.chars().take_while(char::is_ascii_alphanumeric).collect::<String>().to_lowercase();
    let rest = start.get(word.len()..).unwrap_or("").trim_start();
    let next_is_comma = rest.starts_with(',') || (rest.is_empty() && after.trim_start().starts_with([',', '[']));
    if ACTED_ON_ANY_WAY.contains(&word.as_str()) || (ACTED_ON_WITH_COMMA.contains(&word.as_str()) && next_is_comma) {
        format!("_{text}")
    } else {
        text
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
