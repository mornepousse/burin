//! The plotter a file drives: where its pen is, whether it is down, and the lines it has drawn.

use super::scaling::Scaling;
use super::types::Command;
use crate::import::dxfin::round;
use crate::import::{LeftOut, LeftOuts};
use burin_geometry::geom::{Path, P};

/// How far a curve's steps may stray from it, in plotter units (a 200th of a millimetre).
const SAG: f64 = 0.2;
/// A line whose ends are this close is closed, in plotter units (a 80th of a millimetre).
const CLOSING: f64 = 0.5;
/// The largest circle or arc drawn, by its radius in plotter units (a kilometre): beyond, the file
/// is damaged.
const LARGEST_RADIUS: f64 = 4.0e7;

/// The pen, the paper, and what is drawn on it, in plotter units.
#[derive(Debug, Default)]
pub(super) struct Plotter {
    at: P,
    down: bool,
    relative: bool,
    pen: usize,
    scaling: Scaling,
    /// The line the pen is drawing.
    line: Vec<P>,
    /// The lines drawn, each with its pen.
    lines: Vec<(usize, Path)>,
    left_out: LeftOuts,
    said: Vec<String>,
}

impl Plotter {
    pub(super) fn new() -> Self {
        Plotter { pen: 1, ..Default::default() }
    }

    /// Does what a command says. Says whether it is one Burin knows.
    pub(super) fn run(&mut self, command: &Command) -> bool {
        let n = &command.numbers[..];
        match &command.name {
            b"IN" | b"DF" => self.start_again(command.name == *b"IN"),
            b"SP" => self.take_pen(n),
            b"PU" => {
                self.lift();
                self.go_through(n);
            }
            b"PD" => {
                self.down = true;
                self.go_through(n);
            }
            b"PA" | b"PR" => {
                self.relative = command.name == *b"PR";
                self.go_through(n);
            }
            b"CI" => self.circle(n),
            b"AA" | b"AR" => self.arc(n, command.name == *b"AR"),
            // ER and RR are relative, EA and RA absolute.
            b"EA" | b"RA" | b"ER" | b"RR" => self.rectangle(n, command.name[1] == b'R'),
            b"IP" => self.scaling.set_corners(n),
            b"SC" => self.scale(n),
            b"LB" => self.left_out.add(LeftOut::Text),
            b"PE" => self.left_out.add(LeftOut::Other),
            b"LT" | b"VS" | b"FS" | b"PW" | b"PT" | b"PS" | b"RO" | b"BP" | b"PG" | b"DT" | b"SI" | b"SR" | b"SM" | b"CO" => {}
            _ => return false,
        }
        true
    }

    /// The lines drawn, what was left out, and what there is to say.
    pub(super) fn finish(mut self) -> (Vec<(usize, Path)>, LeftOuts, Vec<String>) {
        self.end_line();
        (self.lines, self.left_out, self.said)
    }

    /// IN and DF: the pen up, absolute numbers, and (IN) the plotter's own units at its zero.
    fn start_again(&mut self, whole: bool) {
        self.lift();
        self.relative = false;
        if whole {
            self.scaling = Scaling::default();
            self.at = [0.0, 0.0];
        }
    }

    fn take_pen(&mut self, n: &[f64]) {
        self.end_line();
        self.pen = n.first().map_or(0, |p| p.clamp(0.0, 1e6) as usize);
    }

    fn scale(&mut self, n: &[f64]) {
        if self.scaling.set(n) && self.said.is_empty() {
            let said = burin_base::i18n::tr(
                "The file gives its drawing in units of its own without saying the paper's size: its size may be wrong.",
            );
            self.said.push(said.into());
        }
    }

    fn lift(&mut self) {
        self.down = false;
        self.end_line();
    }

    /// Ends the line being drawn: a line of one point is a dot, left out; one whose ends meet is
    /// closed.
    fn end_line(&mut self) {
        let mut line = std::mem::take(&mut self.line);
        match line.len() {
            0 => {}
            1 => self.left_out.add(LeftOut::Point),
            _ => {
                let (first, last) = (line[0], line[line.len() - 1]);
                let closed = line.len() > 2 && (first[0] - last[0]).hypot(first[1] - last[1]) <= CLOSING;
                if closed {
                    line.pop();
                }
                self.lines.push((self.pen, Path { pts: line, closed }));
            }
        }
    }

    /// Ends the line being drawn before a shape of its own, the pen staying as it is: a pen only
    /// put down is no dot.
    fn put_line_aside(&mut self) {
        if self.line.len() == 1 {
            self.line.clear();
        }
        self.end_line();
    }

    /// Goes through the points the numbers give, two by two, drawing when the pen is down.
    fn go_through(&mut self, n: &[f64]) {
        for pair in n.as_chunks::<2>().0 {
            let p = *pair;
            let to = if self.relative { add(self.at, self.scaling.size(p)) } else { self.scaling.place(p) };
            self.move_to(to);
        }
        // A pen put down where it is starts a line there.
        if self.down && self.line.is_empty() {
            self.line.push(self.at);
        }
    }

    fn move_to(&mut self, to: P) {
        if self.down {
            if self.line.is_empty() {
                self.line.push(self.at);
            }
            if self.line.last() != Some(&to) {
                self.line.push(to);
            }
        }
        self.at = to;
    }

    /// CI: a circle round where the pen is, drawn whether the pen is up or down.
    fn circle(&mut self, n: &[f64]) {
        let Some(&r) = n.first() else { return };
        let r = self.scaling.length(r);
        if !(r > 0.0 && r < LARGEST_RADIUS) {
            return;
        }
        self.put_line_aside();
        self.lines.push((self.pen, Path::closed(round::circle(self.at, r, SAG))));
    }

    /// AA and AR: an arc from where the pen is, round a centre, over an angle in degrees.
    fn arc(&mut self, n: &[f64], relative: bool) {
        let [x, y, sweep, ..] = *n else { return };
        let c = if relative { add(self.at, self.scaling.size([x, y])) } else { self.scaling.place([x, y]) };
        let r = (self.at[0] - c[0]).hypot(self.at[1] - c[1]);
        if !(r > 0.0 && r < LARGEST_RADIUS) {
            return;
        }
        let start = (self.at[1] - c[1]).atan2(self.at[0] - c[0]).to_degrees();
        for p in round::arc(c, r, start, sweep.clamp(-360.0, 360.0), SAG).into_iter().skip(1) {
            self.move_to(p);
        }
    }

    /// EA, ER, RA and RR: a rectangle from where the pen is to a corner, the pen staying there.
    fn rectangle(&mut self, n: &[f64], relative: bool) {
        let [x, y, ..] = *n else { return };
        let to = if relative { add(self.at, self.scaling.size([x, y])) } else { self.scaling.place([x, y]) };
        self.put_line_aside();
        let a = self.at;
        self.lines.push((self.pen, Path::closed(vec![a, [to[0], a[1]], to, [a[0], to[1]]])));
    }
}

fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1]]
}
