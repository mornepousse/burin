//! The built-in G-code writer, its settings, and slowing down in tight corners.

use super::*;
use gcode_lines::*;
use level_run::*;
pub use post_path::PostPath;
pub use post_settings::PostSettings;
pub use slow_moves::{slow_corners, SlowMoves, BLEND_TOLERANCE_MM, CORNER_RATE_SHARE, CORNER_REACH};

mod gcode_lines;
mod level_run;
mod post_path;
mod post_settings;
mod slow_moves;

/// How long the spindle is given to reach its speed after it starts, in seconds, at first.
pub const SPIN_UP_SECONDS: f64 = 3.0;

/// The machine file formats on offer: name, file extension, and whether it is in millimetres.
pub const POSTS: [(&str, &str, bool); 6] = [
    ("Generic G-code (inch) (*.nc)", "nc", false),
    ("Generic G-code (mm) (*.nc)", "nc", true),
    ("GRBL (mm) (*.gcode)", "gcode", true),
    ("GRBL (inch) (*.gcode)", "gcode", false),
    ("Mach3 (inch) (*.tap)", "tap", false),
    ("Mach3 (mm) (*.tap)", "tap", true),
];

/// Each path's tool with its numbers in the job's unit. A tool says which unit its own numbers
/// are in, and one kept in inches can sit in a millimetre job (an old or hand-edited file): its
/// rates written as they stand would be 25.4 times off. Every writer of machine files starts
/// here, so no rate or size of a tool reaches a file in another unit than the moves beside it.
pub(crate) fn tools_in_job_unit(paths: &[PostPath], job_metric: bool) -> Vec<Tool> {
    paths.iter().map(|p| p.tool.in_units(job_metric)).collect()
}

/// The same paths, each with its tool from `tools`.
pub(crate) fn with_tools<'a>(paths: &[PostPath<'a>], tools: &'a [Tool]) -> Vec<PostPath<'a>> {
    paths.iter().zip(tools).map(|(p, tool)| PostPath { tool, ..*p }).collect()
}

/// The rate a straight cutting move from `from` to `to` is written with, in the job's unit, for
/// a tool whose numbers are in that unit (`tools_in_job_unit`): the plunge rate when it goes up
/// or down further than it goes across, otherwise the cutting rate, at its share near a tight
/// corner. Every writer of machine files asks here.
pub(crate) fn move_rate(tool: &Tool, from: [f64; 3], to: [f64; 3], slow: Option<&SlowMoves>) -> f64 {
    let flat = (to[0] - from[0]).hypot(to[1] - from[1]);
    if flat < (to[2] - from[2]).abs() {
        tool.plunge
    } else {
        tool.feed * SlowMoves::share_at(slow, to)
    }
}

/// The rate an arc is written with, in the job's unit, for a tool whose numbers are in that
/// unit: the cutting rate, whichever way it goes.
pub(crate) fn arc_rate(tool: &Tool) -> f64 {
    tool.feed
}

/// Plain G-code for a list of cutting paths.
pub fn gcode(paths: &[PostPath], post: &PostSettings) -> String {
    let tools = tools_in_job_unit(paths, post.job_metric);
    let paths = with_tools(paths, &tools);
    let mut lines = GcodeLines::new(post);
    let mut current: Option<&Tool> = None;
    // Where the paths written so far have left the tool.
    let mut at: Option<[f64; 3]> = None;
    for path in &paths {
        let (tool, moves) = (path.tool, path.moves);
        let _ = writeln!(lines.text, "(Toolpath: {})", in_comment(path.name));
        if current != Some(tool) {
            lines.change_tool(tool, &mut at);
            current = Some(tool);
        }
        lines.start_path(moves.first().map_or([0.0; 3], |m| m.p));
        let steps: Vec<Step> = match (post.arcs, path.steps) {
            (Some(_), Some(exact)) => exact.to_vec(),
            (Some(tol), None) => fit_arcs(moves, tol),
            _ => moves.iter().map(|m| Step::Straight(*m)).collect(),
        };
        for (i, step) in steps.iter().enumerate() {
            match step {
                Step::Straight(m) => lines.straight(m, path, matches!(steps.get(i + 1), Some(Step::Straight(n)) if n.rapid)),
                Step::Arc { end, centre, counter_clockwise } => lines.arc(*end, *centre, *counter_clockwise, tool),
            }
        }
        if !steps.is_empty() {
            at = Some(lines.prev);
        }
    }
    lines.text.push_str("M5\nM30\n");
    lines.text
}

/// A name as it can stand inside a G-code comment: LinuxCNC refuses a file with one comment inside
/// another, and a tool's name often has brackets of its own.
fn in_comment(name: &str) -> String {
    one_line(&plain_text(name))
        .chars()
        .map(|c| match c {
            '(' => '[',
            ')' => ']',
            c => c,
        })
        .collect()
}

/// Text read from a file (a name, a note) as it can go into one line of a line-based output: every
/// line break and other control character becomes a space. A name comes from whoever wrote the
/// file it was read from; a line break in it would start a line of its own, and in a machine file
/// that line is a command the machine runs.
pub fn one_line(text: &str) -> String {
    text.chars().map(|c| if breaks_line(c) { ' ' } else { c }).collect()
}

/// Whether a character can end a line or is a control character: the ASCII ones and DEL, the C1
/// ones (next line among them), and the Unicode line and paragraph separators.
fn breaks_line(c: char) -> bool {
    c.is_control() || matches!(c, '\u{2028}' | '\u{2029}')
}

/// A name as a machine file writes it: the degree sign, shown on screen, as " deg", so the
/// file stays in plain characters every controller reads.
pub fn plain_text(name: &str) -> String {
    name.replace('°', " deg")
}
