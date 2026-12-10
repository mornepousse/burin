//! The built-in G-code writer, its settings, and slowing down in tight corners.

use super::*;
pub use post_path::PostPath;
pub use post_settings::PostSettings;
pub use slow_moves::{slow_corners, SlowMoves, BLEND_TOLERANCE_MM, CORNER_RATE_SHARE, CORNER_REACH};

mod post_path;
mod post_settings;
mod slow_moves;

/// How long the spindle is given to reach its speed after it starts, in seconds, at first.
pub const SPIN_UP_SECONDS: f64 = 3.0;

/// The machine file formats on offer: name, file extension, and whether it is in millimetres.
pub const POSTS: [(&str, &str, bool); 7] = [
    ("Generic G-code (inch) (*.nc)", "nc", false),
    ("Generic G-code (mm) (*.nc)", "nc", true),
    ("GRBL (mm) (*.gcode)", "gcode", true),
    ("GRBL (inch) (*.gcode)", "gcode", false),
    ("Mach3 (inch) (*.tap)", "tap", false),
    ("Mach3 (mm) (*.tap)", "tap", true),
    (crate::cam::planetcnc::NAME, "gcode", true),
];

/// Whether the built-in output with this index is plain G-code that LinuxCNC reads: GRBL and
/// Mach3 don't take `G64 P`.
pub fn post_takes_blend(index: usize) -> bool {
    POSTS.get(index).is_some_and(|p| p.0.starts_with("Generic"))
}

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
    let mut s = String::new();
    let k = post.scale;
    let _ = writeln!(s, "(Written by Burin)");
    let _ = writeln!(s, "{} G90 G17", if post.inches { "G20" } else { "G21" });
    if let Some(p) = post.blend {
        let _ = writeln!(s, "G64 P{p:.4}");
    }
    let mut current: Option<&Tool> = None;
    // Where the paths written so far have left the tool.
    let mut at: Option<[f64; 3]> = None;
    for path in &paths {
        let (tool, moves) = (path.tool, path.moves);
        let _ = writeln!(s, "(Toolpath: {})", in_comment(path.name));
        if current != Some(tool) {
            let name = in_comment(&tool.name);
            let _ = writeln!(s, "(Tool: {name})");
            // A tool is changed at the home position, the known clear place the file also ends
            // at: not above the last cut, wherever the path before stopped.
            if at.is_some_and(|p| p != post.home) {
                let h = post.home;
                let (x, y, z) = ((h[0] - post.origin[0]) * k, (h[1] - post.origin[1]) * k, (h[2] + post.z_shift) * k);
                let _ = writeln!(s, "G0 X{x:.4} Y{y:.4} Z{z:.4}");
                at = Some(h);
            }
            let _ = writeln!(s, "M5\nM0 (Fit tool: {name})\nS{:.0} M3", tool.rpm);
            // The spindle is given time to reach its speed before the tool moves off and comes down.
            if post.spin_up > 0.0 {
                let _ = writeln!(s, "G4 P{:.2}", post.spin_up);
            }
            current = Some(tool);
        }
        let mut was_rapid = None;
        let mut feed = 0.0;
        let mut prev = moves.first().map_or([0.0; 3], |m| m.p);
        let steps: Vec<Step> = match (post.arcs, path.steps) {
            (Some(_), Some(exact)) => exact.to_vec(),
            (Some(tol), None) => fit_arcs(moves, tol),
            _ => moves.iter().map(|m| Step::Straight(*m)).collect(),
        };
        for (i, step) in steps.iter().enumerate() {
            let m = match step {
                Step::Straight(m) => m,
                Step::Arc { end, centre, counter_clockwise } => {
                    let (x, y, z) = ((end[0] - post.origin[0]) * k, (end[1] - post.origin[1]) * k, (end[2] + post.z_shift) * k);
                    let (ci, cj) = ((centre[0] - prev[0]) * k, (centre[1] - prev[1]) * k);
                    let wanted = arc_rate(tool) * k;
                    let _ = write!(s, "{} X{x:.4} Y{y:.4} Z{z:.4} I{ci:.4} J{cj:.4}", if *counter_clockwise { "G3" } else { "G2" });
                    if (wanted - feed).abs() > crate::geom::SAME {
                        let _ = write!(s, " F{wanted:.1}");
                        feed = wanted;
                    }
                    s.push('\n');
                    // The next straight move must name its own kind again.
                    was_rapid = None;
                    prev = *end;
                    continue;
                }
            };
            let (x, y, z) = ((m.p[0] - post.origin[0]) * k, (m.p[1] - post.origin[1]) * k, (m.p[2] + post.z_shift) * k);
            if m.rapid {
                if was_rapid != Some(true) {
                    s.push_str("G0 ");
                }
                let _ = writeln!(s, "X{x:.4} Y{y:.4} Z{z:.4}");
            } else {
                if was_rapid != Some(false) {
                    s.push_str("G1 ");
                }
                let flat = (m.p[0] - prev[0]).hypot(m.p[1] - prev[1]);
                let wanted = move_rate(tool, prev, m.p, path.slow) * k;
                let _ = write!(s, "X{x:.4} Y{y:.4} Z{z:.4}");
                if (wanted - feed).abs() > crate::geom::SAME {
                    let _ = write!(s, " F{wanted:.1}");
                    feed = wanted;
                }
                s.push('\n');
                if path.dwell > 0.0 && flat < crate::geom::SAME && matches!(steps.get(i + 1), Some(Step::Straight(n)) if n.rapid) {
                    let _ = writeln!(s, "G4 P{:.2}", path.dwell);
                    was_rapid = None;
                    prev = m.p;
                    continue;
                }
            }
            was_rapid = Some(m.rapid);
            prev = m.p;
        }
        if !steps.is_empty() {
            at = Some(prev);
        }
    }
    s.push_str("M5\nM30\n");
    s
}

/// A name as it can stand inside a G-code comment: LinuxCNC refuses a file with one comment inside
/// another, and a tool's name often has brackets of its own.
fn in_comment(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            '(' => '[',
            ')' => ']',
            '\n' | '\r' => ' ',
            c => c,
        })
        .collect()
}
