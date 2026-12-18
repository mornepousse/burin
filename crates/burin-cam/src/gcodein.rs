//! Reading a machine file written by another program back in as a toolpath, to see it, simulate it
//! and send it out again. Burin's own reading; the menu entry and adding the toolpath are in
//! gcodeimport.rs.

use crate::toolpath::Move;

/// Arcs become straight pieces no further than this from the true curve, in millimetres.
const ARC_TOLERANCE_MM: f64 = 0.01;

#[derive(Debug, PartialEq)]
pub struct Read {
    pub moves: Vec<Move>,
    /// In millimetres, as the file said with G21, or inches with G20.
    pub metric: Option<bool>,
    /// Lines with something Burin doesn't follow, such as a work offset or a canned cycle.
    pub skipped: Vec<String>,
    /// The first of the moves whose height is known: those before it come ahead of any height the
    /// file gives, so their Z is only where reading started.
    pub height_known_from: usize,
}

/// What the machine has been told so far, as a file is read line by line.
struct Reading {
    at: [f64; 3],
    /// The kind of move in force: 0 fast, 1 cutting, 2 and 3 arcs.
    motion: u8,
    absolute: bool,
    /// Arc centres from where the arc starts (G91.1, the usual), or from zero (G90.1).
    centres_absolute: bool,
    metric: Option<bool>,
    moves: Vec<Move>,
    skipped: Vec<String>,
    /// Whether the file has given a height yet.
    height_known: bool,
    height_known_from: Option<usize>,
}

impl Reading {
    /// Takes one line of the file: what it sets, and the move it makes when it names an axis.
    fn line(&mut self, raw: &str) {
        let w = words(raw);
        if w.is_empty() {
            return;
        }
        let said = self.said_by(raw, &w);
        if !said.has_axis {
            return;
        }
        // A move in the machine's own positions, or by way of its home: where it ends isn't
        // somewhere on the work.
        if w.iter().any(|(letter, v)| *letter == 'G' && [28.0, 30.0, 53.0].contains(v)) {
            return;
        }
        if self.height_known && self.height_known_from.is_none() {
            self.height_known_from = Some(self.moves.len());
        }
        match self.motion {
            0 => self.moves.push(Move { p: said.target, rapid: true, join: false }),
            1 => self.moves.push(Move { p: said.target, rapid: false, join: false }),
            _ => self.arc(&said),
        }
        self.at = said.target;
    }

    /// Takes what the words of a line set (the kind of move, the unit, absolute or relative), and
    /// gives where the line goes and its arc's centre or radius.
    fn said_by(&mut self, raw: &str, w: &[(char, f64)]) -> Said {
        let at = self.at;
        let mut target = at;
        let mut has_axis = false;
        let (mut i, mut j, mut r) = (None, None, None);
        for (letter, v) in w {
            match (letter, *v) {
                ('G', g) if g == 0.0 || g == 1.0 || g == 2.0 || g == 3.0 => self.motion = g as u8,
                ('G', 20.0) => self.metric = Some(false),
                ('G', 21.0) => self.metric = Some(true),
                ('G', 90.0) => self.absolute = true,
                ('G', 91.0) => self.absolute = false,
                ('G', g) if (g - 90.1).abs() < burin_geometry::geom::SAME => self.centres_absolute = true,
                ('G', g) if (g - 91.1).abs() < burin_geometry::geom::SAME => self.centres_absolute = false,
                ('G', g) if [17.0, 40.0, 43.0, 49.0, 54.0, 64.0, 80.0, 94.0, 61.0].contains(&g) => {}
                ('G', _) => self.skipped.push(raw.trim().to_string()),
                ('X' | 'Y' | 'Z', v) => {
                    let k = match letter {
                        'X' => 0,
                        'Y' => 1,
                        _ => 2,
                    };
                    target[k] = if self.absolute { v } else { at[k] + v };
                    has_axis = true;
                    self.height_known |= k == 2 && self.absolute;
                }
                ('I', v) => i = Some(v),
                ('J', v) => j = Some(v),
                ('R', v) => r = Some(v),
                _ => {}
            }
        }
        Said { target, has_axis, i, j, r }
    }

    /// The straight pieces of an arc from where the machine is to where the line goes.
    fn arc(&mut self, said: &Said) {
        let (at, target) = (self.at, said.target);
        let clockwise = self.motion == 2;
        let centre = match (said.i, said.j, said.r) {
            (_, _, Some(r)) => centre_from_radius(at, target, r, clockwise),
            (i, j, _) if self.centres_absolute => Some([i.unwrap_or(at[0]), j.unwrap_or(at[1])]),
            (i, j, _) => Some([at[0] + i.unwrap_or(0.0), at[1] + j.unwrap_or(0.0)]),
        };
        // A file that doesn't say its unit may be in inches: close enough for either.
        let tolerance = if self.metric == Some(true) { ARC_TOLERANCE_MM } else { ARC_TOLERANCE_MM / 25.4 };
        match centre {
            Some(c) => self.moves.extend(arc_points(at, target, c, clockwise, tolerance).into_iter().map(|p| Move {
                p,
                rapid: false,
                join: false,
            })),
            None => self.moves.push(Move { p: target, rapid: false, join: false }),
        }
    }
}

/// What one line says about its move: where it goes, whether it names an axis at all, and an
/// arc's centre (I, J) or radius (R).
struct Said {
    target: [f64; 3],
    has_axis: bool,
    i: Option<f64>,
    j: Option<f64>,
    r: Option<f64>,
}

/// The moves a G-code file makes, in its own unit.
pub fn read(text: &str) -> Read {
    let mut reading = Reading {
        at: [0.0f64; 3],
        motion: 0u8,
        absolute: true,
        centres_absolute: false,
        metric: None,
        moves: Vec::new(),
        skipped: Vec::new(),
        height_known: false,
        height_known_from: None,
    };
    for raw in text.lines() {
        reading.line(raw);
    }
    let height_known_from = reading.height_known_from.unwrap_or(reading.moves.len());
    Read { moves: reading.moves, metric: reading.metric, skipped: reading.skipped, height_known_from }
}

/// The centre of an arc given by its radius: a negative radius takes the long way round.
fn centre_from_radius(from: [f64; 3], to: [f64; 3], r: f64, clockwise: bool) -> Option<[f64; 2]> {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let chord = dx.hypot(dy);
    if chord < burin_geometry::geom::NIL || r.abs() * 2.0 < chord - burin_geometry::geom::SAME {
        return None;
    }
    let h = (r * r - chord * chord / 4.0).max(0.0).sqrt();
    let (mx, my) = (from[0] + dx / 2.0, from[1] + dy / 2.0);
    let side = if clockwise == (r > 0.0) { -1.0 } else { 1.0 };
    Some([mx - side * h * dy / chord, my + side * h * dx / chord])
}

/// Points along an arc, Z changing evenly for a helix, the last one exactly the end.
fn arc_points(from: [f64; 3], to: [f64; 3], c: [f64; 2], clockwise: bool, tolerance: f64) -> Vec<[f64; 3]> {
    let r = (from[0] - c[0]).hypot(from[1] - c[1]);
    let a0 = (from[1] - c[1]).atan2(from[0] - c[0]);
    let a1 = (to[1] - c[1]).atan2(to[0] - c[0]);
    let mut sweep = a1 - a0;
    let tau = std::f64::consts::TAU;
    if clockwise {
        while sweep >= -1e-12 {
            sweep -= tau;
        }
    } else {
        while sweep <= burin_geometry::geom::NIL {
            sweep += tau;
        }
    }
    // A whole turn when it ends where it began.
    if (from[0] - to[0]).hypot(from[1] - to[1]) > burin_geometry::geom::SAME && sweep.abs() > tau - burin_geometry::geom::SAME {
        sweep -= tau * sweep.signum();
    }
    let step = if r > tolerance { 2.0 * (1.0 - tolerance / r).acos() } else { sweep.abs() };
    let n = ((sweep.abs() / step.max(1e-3)).ceil() as usize).clamp(1, 10000);
    (1..=n)
        .map(|k| {
            let t = k as f64 / n as f64;
            if k == n {
                to
            } else {
                let a = a0 + sweep * t;
                [c[0] + r * a.cos(), c[1] + r * a.sin(), from[2] + (to[2] - from[2]) * t]
            }
        })
        .collect()
}

/// The words of a line, comments left out: `(...)` and everything after `;`.
fn words(line: &str) -> Vec<(char, f64)> {
    let mut clean = String::new();
    let mut depth = 0;
    for c in line.chars() {
        match c {
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            ';' if depth == 0 => break,
            c if depth == 0 => clean.push(c),
            _ => {}
        }
    }
    let mut out = Vec::new();
    let chars: Vec<char> = clean.chars().filter(|c| !c.is_whitespace()).collect();
    let mut i = 0;
    while i < chars.len() {
        let letter = chars[i].to_ascii_uppercase();
        i += 1;
        let start = i;
        while i < chars.len() && (chars[i].is_ascii_digit() || matches!(chars[i], '.' | '-' | '+')) {
            i += 1;
        }
        if letter.is_ascii_alphabetic() {
            if let Ok(v) = chars[start..i].iter().collect::<String>().parse::<f64>() {
                out.push((letter, v));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_moves_and_units_are_read() {
        let r = read("%\n(a comment G0 X99)\nG21 G90\nG0 X10 Y5 Z5 ; going there\nG1 Z-2 F300\nX20\nG91 G1 X5\nM30\n%");
        assert_eq!(r.metric, Some(true));
        let points: Vec<([f64; 3], bool)> = r.moves.iter().map(|m| (m.p, m.rapid)).collect();
        assert_eq!(points, [([10.0, 5.0, 5.0], true), ([10.0, 5.0, -2.0], false), ([20.0, 5.0, -2.0], false), ([25.0, 5.0, -2.0], false)]);
        assert!(r.skipped.is_empty());
        assert_eq!(read("G20\nG0X1Y2").metric, Some(false));
        assert_eq!(read("G28 X0\nG0 X1").skipped, ["G28 X0"]);
    }

    #[test]
    fn moves_in_the_machines_own_positions_and_heights_not_yet_given_are_told() {
        let r = read("G0 X5 Y5\nG0 Z5\nG53 G0 Z-10\nG28 G91 Z0\nG90\nG1 Z-1");
        let points: Vec<[f64; 3]> = r.moves.iter().map(|m| m.p).collect();
        assert_eq!(points, [[5.0, 5.0, 0.0], [5.0, 5.0, 5.0], [5.0, 5.0, -1.0]], "no move to a machine position");
        assert_eq!(r.height_known_from, 1, "the first move's height is only where reading started");
        assert_eq!(read("G0 X1 Y1 Z1").height_known_from, 0);
        assert_eq!(read("G0 X1").height_known_from, 1);
    }

    #[test]
    fn arcs_come_out_as_close_points_both_ways() {
        // A half circle of radius 10 round the origin, each way, and by its radius.
        for line in ["G2 X10 Y0 I10 J0", "G2 X10 Y0 R10"] {
            let r = read(&format!("G0 X-10 Y0 Z0\n{line}"));
            assert!(r.moves.len() > 10);
            let last = r.moves.last().unwrap().p;
            assert_eq!([last[0], last[1]], [10.0, 0.0]);
            for m in &r.moves[1..] {
                assert!((m.p[0].hypot(m.p[1]) - 10.0).abs() < 0.011, "{:?}", m.p);
            }
            assert!(r.moves[r.moves.len() / 2].p[1] > 9.0, "clockwise from the left goes over the top: {line}");
        }
        let ccw = read("G0 X-10 Y0\nG3 X10 Y0 I10 J0");
        assert!(ccw.moves[ccw.moves.len() / 2].p[1] < -9.0);
        // A full circle, and a helix going down as it turns.
        let full = read("G0 X10 Y0 Z0\nG3 X10 Y0 Z-3 I-10 J0");
        assert!(full.moves.len() > 40);
        assert!((full.moves.last().unwrap().p[2] + 3.0).abs() < 1e-9);
    }
}
