//! The built-in G-code writer, its settings, and slowing down in tight corners.

use super::*;

/// How long the spindle is given to reach its speed after it starts, in seconds, at first.
pub const SPIN_UP_SECONDS: f64 = 3.0;

/// Slowing down in tight corners: where the path turns sharply the cutter takes a wider bite, so
/// the rate drops near the corner. Off unless asked for. This is the least turn, in degrees, that
/// counts as a tight corner.
const CORNER_TURN_DEGREES: f64 = 45.0;
/// The share of the cutting rate near a tight corner, at first.
pub const CORNER_RATE_SHARE: f64 = 0.5;

/// The corner tolerance offered for LinuxCNC's `G64 P`, in millimetres: what the person's own
/// LinuxCNC files use (`G64 P0.03`).
pub const BLEND_TOLERANCE_MM: f64 = 0.03;

/// How far before and after the corner the rate stays down, in tool diameters.
pub const CORNER_REACH: f64 = 1.0;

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

pub struct PostSettings {
    pub inches: bool,
    /// The job is in millimetres (else in inches): the unit its moves are in, and the one every
    /// tool's numbers are put in before anything is written.
    pub job_metric: bool,
    /// Where the machine's origin sits, in job coordinates.
    pub origin: [f64; 2],
    /// Added to Z: the thickness when zero is on the machine bed.
    pub z_shift: f64,
    /// Multiplies every length, when the output unit differs from the job's.
    pub scale: f64,
    /// When set, curves are written as true arcs, following them within this distance.
    pub arcs: Option<f64>,
    /// When set, written as `G64 P` at the top: how far LinuxCNC may round a corner to keep its
    /// speed. Without it, LinuxCNC rounds as far as it likes (its G-code reference, G64).
    pub blend: Option<f64>,
    /// The home position, in job coordinates: where the tool goes before each tool change.
    pub home: [f64; 3],
    /// Seconds the spindle is given to reach its speed each time it starts, before the tool moves
    /// off; 0 for no wait.
    pub spin_up: f64,
}

/// One cutting path ready for output.
#[derive(Clone, Copy)]
pub struct PostPath<'a> {
    pub name: &'a str,
    pub tool: &'a Tool,
    pub moves: &'a [Move],
    /// Seconds to pause at the bottom of each drill pass.
    pub dwell: f64,
    /// The same path with its exact arcs, when another program's file gave them.
    pub steps: Option<&'a [Step]>,
    /// The toolpath's own notes, for `[TOOLPATH_NOTES]`.
    pub notes: &'a str,
    /// Moves near a tight corner to cut more slowly, and the share of the cutting rate they get.
    pub slow: Option<&'a SlowMoves>,
}

/// The end points of the moves that cut slowly, and their share of the cutting rate.
#[derive(Clone, Debug, Default)]
pub struct SlowMoves {
    share: f64,
    pub(super) ends: std::collections::HashSet<[u64; 3]>,
}

impl SlowMoves {
    fn key(p: [f64; 3]) -> [u64; 3] {
        [p[0].to_bits(), p[1].to_bits(), p[2].to_bits()]
    }

    /// The cutting rate's share for a move ending here.
    pub(super) fn share_at(slow: Option<&SlowMoves>, p: [f64; 3]) -> f64 {
        slow.filter(|s| s.ends.contains(&Self::key(p))).map_or(1.0, |s| s.share)
    }
}

/// Whether the built-in output with this index is plain G-code that LinuxCNC reads: GRBL and
/// Mach3 don't take `G64 P`.
pub fn post_takes_blend(index: usize) -> bool {
    POSTS.get(index).is_some_and(|p| p.0.starts_with("Generic"))
}

/// Splits the cutting moves near each tight corner so they can go slower. A corner is tight where
/// the way in over one tool radius and the way out over one tool radius differ by more than
/// `CORNER_TURN_DEGREES`, which also catches small curves drawn as many short moves. Only level
/// cuts count; ramps and plunges keep their own rate.
pub fn slow_corners(moves: &[Move], dia: f64, share: f64, reach: f64) -> (Vec<Move>, SlowMoves) {
    let mut out: Vec<Move> = Vec::with_capacity(moves.len());
    let mut slow = SlowMoves { share, ends: Default::default() };
    let level = |a: [f64; 3], b: &Move| {
        !b.rapid
            && (b.p[0] - a[0]).hypot(b.p[1] - a[1]) >= (b.p[2] - a[2]).abs() * 4.0
            && (b.p[0] - a[0]).hypot(b.p[1] - a[1]) > crate::geom::SAME
    };
    let mut i = 0;
    while i < moves.len() {
        // A run of level cuts from moves[i - 1] (its start point) through moves[j - 1].
        if i == 0 || !level(moves[i - 1].p, &moves[i]) {
            out.push(moves[i]);
            i += 1;
            continue;
        }
        let mut j = i;
        while j < moves.len() && level(moves[j - 1].p, &moves[j]) {
            j += 1;
        }
        let pts: Vec<[f64; 3]> = moves[i - 1..j].iter().map(|m| m.p).collect();
        let mut along = vec![0.0];
        for w in pts.windows(2) {
            along.push(along.last().copied().unwrap_or(0.0) + (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]));
        }
        let at = |d: f64| {
            let d = d.clamp(0.0, along.last().copied().unwrap_or(0.0));
            let k = along.partition_point(|a| *a < d).clamp(1, pts.len() - 1);
            let t = (d - along[k - 1]) / (along[k] - along[k - 1]).max(crate::geom::NIL);
            [pts[k - 1][0] + (pts[k][0] - pts[k - 1][0]) * t, pts[k - 1][1] + (pts[k][1] - pts[k - 1][1]) * t]
        };
        let r = dia / 2.0;
        let mut spans: Vec<(f64, f64)> = Vec::new();
        for k in 1..pts.len() - 1 {
            let (a, v, b) = (at(along[k] - r), pts[k], at(along[k] + r));
            let (u, w) = ([v[0] - a[0], v[1] - a[1]], [b[0] - v[0], b[1] - v[1]]);
            let (lu, lw) = (u[0].hypot(u[1]), w[0].hypot(w[1]));
            if lu < crate::geom::SAME || lw < crate::geom::SAME {
                continue;
            }
            let cos = ((u[0] * w[0] + u[1] * w[1]) / (lu * lw)).clamp(-1.0, 1.0);
            if cos.acos().to_degrees() > CORNER_TURN_DEGREES {
                let span = (along[k] - reach * dia, along[k] + reach * dia);
                match spans.last_mut() {
                    Some(last) if span.0 <= last.1 => last.1 = span.1,
                    _ => spans.push(span),
                }
            }
        }
        if spans.is_empty() {
            out.extend_from_slice(&moves[i..j]);
            i = j;
            continue;
        }
        let inside = |d: f64| spans.iter().any(|s| d > s.0 && d < s.1);
        for k in 1..pts.len() {
            let (d0, d1) = (along[k - 1], along[k]);
            // Cut this move where a slow span starts or ends inside it.
            let mut cuts: Vec<f64> =
                spans.iter().flat_map(|s| [s.0, s.1]).filter(|c| *c > d0 + crate::geom::SAME && *c < d1 - crate::geom::SAME).collect();
            cuts.sort_by(f64::total_cmp);
            cuts.push(d1);
            let mut from = d0;
            let orig = moves[i - 1 + k];
            for c in cuts {
                let t = (c - d0) / (d1 - d0).max(crate::geom::NIL);
                let p = if c >= d1 {
                    orig.p
                } else {
                    [
                        pts[k - 1][0] + (pts[k][0] - pts[k - 1][0]) * t,
                        pts[k - 1][1] + (pts[k][1] - pts[k - 1][1]) * t,
                        pts[k - 1][2] + (pts[k][2] - pts[k - 1][2]) * t,
                    ]
                };
                let m = Move { p, ..orig };
                if inside((from + c) / 2.0) {
                    slow.ends.insert(SlowMoves::key(p));
                }
                out.push(m);
                from = c;
            }
        }
        i = j;
    }
    (out, slow)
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
