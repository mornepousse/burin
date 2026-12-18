//! The outlines of one drawn object, collected from path commands and plain shapes.

use super::matrix::Matrix;
use super::scan::Scan;
use crate::import::Budget;
use burin_geometry::geom::{Path, P};

/// The most steps of one curve: enough for one metres long.
const MOST_STEPS: usize = 1000;

/// Where the path commands have brought the pen: where it is, where the outline in hand began,
/// and the control point of the last curve, for the smooth curve commands.
struct Pen {
    at: P,
    start: P,
    cubic_ctrl: Option<P>,
    quad_ctrl: Option<P>,
}

/// Collects outlines in the file's own coordinates and hands them over transformed. Every point
/// is taken from the reading's allowance before it is made; past it the outlines stop, and the
/// caller leaves them out.
pub(super) struct Outlines<'b> {
    m: Matrix,
    /// Curves are followed to about this distance, in job units.
    tolerance: f64,
    budget: &'b mut Budget,
    pub(super) done: Vec<Path>,
    current: Vec<P>,
}

impl<'b> Outlines<'b> {
    pub(super) fn new(m: Matrix, tolerance: f64, budget: &'b mut Budget) -> Self {
        Outlines { m, tolerance, budget, done: Vec::new(), current: Vec::new() }
    }

    /// A point of the outline in hand, if the allowance has room for it.
    pub(super) fn put(&mut self, p: P) {
        if self.budget.take_points(1) {
            self.current.push(p);
        }
    }

    /// Points of the outline in hand, if the allowance has room for all of them.
    pub(super) fn put_all(&mut self, pts: &[P]) {
        if self.budget.take_points(pts.len()) {
            self.current.extend_from_slice(pts);
        }
    }

    fn steps(&self, length: f64) -> usize {
        ((length * self.m.size() / self.tolerance).sqrt().ceil() as usize).clamp(4, MOST_STEPS)
    }

    pub(super) fn finish(&mut self, closed: bool) {
        let mut pts: Vec<P> = Vec::with_capacity(self.current.len());
        for p in self.current.drain(..) {
            let q = self.m.apply(p);
            if pts.last().is_none_or(|l: &P| (l[0] - q[0]).hypot(l[1] - q[1]) > burin_geometry::geom::SAME) {
                pts.push(q);
            }
        }
        let ends_meet =
            pts.len() > 2 && (pts[0][0] - pts[pts.len() - 1][0]).hypot(pts[0][1] - pts[pts.len() - 1][1]) < self.tolerance * 0.1;
        if ends_meet {
            pts.pop();
        }
        if pts.len() >= 3 && (closed || ends_meet) {
            self.done.push(Path::closed(pts));
        } else if pts.len() >= 2 {
            self.done.push(Path::open(pts));
        }
    }

    fn cubic(&mut self, a: P, b: P, c: P, d: P) {
        let d1 = |p: P, q: P| (p[0] - q[0]).hypot(p[1] - q[1]);
        let n = self.steps(d1(a, b) + d1(b, c) + d1(c, d));
        if !self.budget.take_points(n) {
            return;
        }
        for i in 1..=n {
            let t = i as f64 / n as f64;
            let u = 1.0 - t;
            let (w0, w1, w2, w3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            self.current.push([w0 * a[0] + w1 * b[0] + w2 * c[0] + w3 * d[0], w0 * a[1] + w1 * b[1] + w2 * c[1] + w3 * d[1]]);
        }
    }

    fn quadratic(&mut self, a: P, b: P, c: P) {
        let third = |p: P, q: P| [p[0] + (q[0] - p[0]) * 2.0 / 3.0, p[1] + (q[1] - p[1]) * 2.0 / 3.0];
        self.cubic(a, third(a, b), third(c, b), c);
    }

    /// An arc from `from` to `to`, worked out the way the SVG format defines it.
    #[allow(clippy::too_many_arguments)]
    fn arc(&mut self, from: P, mut rx: f64, mut ry: f64, angle: f64, large: bool, sweep: bool, to: P) {
        rx = rx.abs();
        ry = ry.abs();
        if rx < burin_geometry::geom::NIL || ry < burin_geometry::geom::NIL {
            self.put(to);
            return;
        }
        let (s, c) = angle.to_radians().sin_cos();
        let (dx, dy) = ((from[0] - to[0]) / 2.0, (from[1] - to[1]) / 2.0);
        let (x1, y1) = (c * dx + s * dy, -s * dx + c * dy);
        let grow = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry);
        if grow > 1.0 {
            rx *= grow.sqrt();
            ry *= grow.sqrt();
        }
        let top = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1;
        let under = rx * rx * y1 * y1 + ry * ry * x1 * x1;
        let mut k = (top / under.max(1e-30)).max(0.0).sqrt();
        if large == sweep {
            k = -k;
        }
        let (cx1, cy1) = (k * rx * y1 / ry, -k * ry * x1 / rx);
        let (cx, cy) = (c * cx1 - s * cy1 + (from[0] + to[0]) / 2.0, s * cx1 + c * cy1 + (from[1] + to[1]) / 2.0);
        let start = ((y1 - cy1) / ry).atan2((x1 - cx1) / rx);
        let end = ((-y1 - cy1) / ry).atan2((-x1 - cx1) / rx);
        let mut turn = end - start;
        if sweep && turn < 0.0 {
            turn += std::f64::consts::TAU;
        } else if !sweep && turn > 0.0 {
            turn -= std::f64::consts::TAU;
        }
        let n = self.steps(turn.abs() * rx.max(ry)).max(8);
        if !self.budget.take_points(n) {
            return;
        }
        for i in 1..=n {
            let t = start + turn * i as f64 / n as f64;
            let (px, py) = (rx * t.cos(), ry * t.sin());
            self.current.push([c * px - s * py + cx, s * px + c * py + cy]);
        }
    }

    pub(super) fn path_data(&mut self, d: &str) {
        let mut scan = Scan::new(d);
        let mut pen = Pen { at: [0.0, 0.0], start: [0.0, 0.0], cubic_ctrl: None, quad_ctrl: None };
        let mut command = b' ';
        loop {
            let was_at = scan.at;
            match scan.command() {
                Some(c) => command = c,
                None if scan.more_numbers() && command != b' ' => {
                    // A number with no letter repeats the last command.
                    if command == b'M' {
                        command = b'L';
                    } else if command == b'm' {
                        command = b'l';
                    }
                }
                None => break,
            }
            let kind = command.to_ascii_uppercase();
            let ok = self.path_command(command, &mut scan, &mut pen);
            if !matches!(kind, b'C' | b'S') {
                pen.cubic_ctrl = None;
            }
            if !matches!(kind, b'Q' | b'T') {
                pen.quad_ctrl = None;
            }
            // A broken file keeps what was read before the fault; so does a step that read nothing
            // (numbers after a Z, which takes none), or it would go round for ever.
            if ok.is_none() || scan.at == was_at || self.budget.is_used_up() {
                break;
            }
        }
        if !self.current.is_empty() {
            self.finish(false);
        }
    }

    /// One path command with its numbers; a small letter counts them from where the pen is. None
    /// when its numbers can't be read or the letter is no command.
    fn path_command(&mut self, command: u8, scan: &mut Scan, pen: &mut Pen) -> Option<()> {
        let rel = command.is_ascii_lowercase();
        let base = if rel { pen.at } else { [0.0, 0.0] };
        let kind = command.to_ascii_uppercase();
        match kind {
            b'M' | b'L' | b'H' | b'V' => self.line_command(kind, base, scan, pen)?,
            b'C' | b'S' | b'Q' | b'T' => self.curve_command(kind, base, scan, pen)?,
            b'A' => {
                let (rx, ry, angle) = (scan.number()?, scan.number()?, scan.number()?);
                let (large, sweep) = (scan.flag()?, scan.flag()?);
                let end = point(scan, base)?;
                self.begin_if_needed(pen.at);
                self.arc(pen.at, rx, ry, angle, large, sweep, end);
                pen.at = end;
            }
            b'Z' => {
                self.finish(true);
                pen.at = pen.start;
            }
            _ => return None,
        }
        Some(())
    }

    /// A move or a straight line: M, L, H or V.
    fn line_command(&mut self, kind: u8, base: P, scan: &mut Scan, pen: &mut Pen) -> Option<()> {
        match kind {
            b'M' => {
                let p = point(scan, base)?;
                if !self.current.is_empty() {
                    self.finish(false);
                }
                self.put(p);
                pen.at = p;
                pen.start = p;
            }
            b'L' => {
                let p = point(scan, base)?;
                self.begin_if_needed(pen.at);
                self.put(p);
                pen.at = p;
            }
            b'H' => {
                let x = scan.number()? + base[0];
                self.begin_if_needed(pen.at);
                pen.at = [x, pen.at[1]];
                self.put(pen.at);
            }
            b'V' => {
                let y = scan.number()? + base[1];
                self.begin_if_needed(pen.at);
                pen.at = [pen.at[0], y];
                self.put(pen.at);
            }
            _ => return None,
        }
        Some(())
    }

    /// A curve: C or Q with its control points, S or T carrying on from the curve before.
    fn curve_command(&mut self, kind: u8, base: P, scan: &mut Scan, pen: &mut Pen) -> Option<()> {
        let at = pen.at;
        match kind {
            b'C' | b'S' => {
                let first =
                    if kind == b'C' { point(scan, base)? } else { pen.cubic_ctrl.map_or(at, |c| [2.0 * at[0] - c[0], 2.0 * at[1] - c[1]]) };
                let second = point(scan, base)?;
                let end = point(scan, base)?;
                self.begin_if_needed(at);
                self.cubic(at, first, second, end);
                pen.cubic_ctrl = Some(second);
                pen.at = end;
            }
            b'Q' | b'T' => {
                let ctrl =
                    if kind == b'Q' { point(scan, base)? } else { pen.quad_ctrl.map_or(at, |c| [2.0 * at[0] - c[0], 2.0 * at[1] - c[1]]) };
                let end = point(scan, base)?;
                self.begin_if_needed(at);
                self.quadratic(at, ctrl, end);
                pen.quad_ctrl = Some(ctrl);
                pen.at = end;
            }
            _ => return None,
        }
        Some(())
    }

    fn begin_if_needed(&mut self, at: P) {
        if self.current.is_empty() {
            self.put(at);
        }
    }

    pub(super) fn ellipse(&mut self, c: P, rx: f64, ry: f64) {
        let n = self.steps(std::f64::consts::TAU * rx.max(ry)).max(12) * 2;
        if !self.budget.take_points(n) {
            return;
        }
        for i in 0..n {
            let t = std::f64::consts::TAU * i as f64 / n as f64;
            self.current.push([c[0] + rx * t.cos(), c[1] + ry * t.sin()]);
        }
        self.finish(true);
    }

    pub(super) fn rectangle(&mut self, x: f64, y: f64, w: f64, h: f64, rx: f64, ry: f64) {
        let (rx, ry) = (rx.min(w / 2.0), ry.min(h / 2.0));
        if rx <= 0.0 || ry <= 0.0 {
            self.put_all(&[[x, y], [x + w, y], [x + w, y + h], [x, y + h]]);
        } else {
            self.put([x + rx, y]);
            self.put([x + w - rx, y]);
            self.arc([x + w - rx, y], rx, ry, 0.0, false, true, [x + w, y + ry]);
            self.put([x + w, y + h - ry]);
            self.arc([x + w, y + h - ry], rx, ry, 0.0, false, true, [x + w - rx, y + h]);
            self.put([x + rx, y + h]);
            self.arc([x + rx, y + h], rx, ry, 0.0, false, true, [x, y + h - ry]);
            self.put([x, y + ry]);
            self.arc([x, y + ry], rx, ry, 0.0, false, true, [x + rx, y]);
        }
        self.finish(true);
    }
}

/// The next two numbers as a point, counted from `base`.
fn point(scan: &mut Scan, base: P) -> Option<P> {
    Some([scan.number()? + base[0], scan.number()? + base[1]])
}
