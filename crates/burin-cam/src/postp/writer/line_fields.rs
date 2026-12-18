//! Filling a block's lines: each field, number or text, written as the post processor's file says.

use super::comment_text::{in_one_comment, not_acted_on, note_lines};
use super::Writer;
use crate::postp::fields::tokens_in;
use crate::toolpath::{one_line, Tool};

impl Writer<'_> {
    pub(super) fn number(&self, token: &str) -> Option<f64> {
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

    pub(super) fn write_block(&mut self, names: &[&str]) {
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
