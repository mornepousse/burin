//! The outlines of one drawn object, collected from path commands and plain shapes.

use super::matrix::Matrix;
use super::scan::Scan;
use crate::geom::{Path, P};

/// Collects outlines in the file's own coordinates and hands them over transformed.
pub(super) struct Outlines {
    m: Matrix,
    /// Curves are followed to about this distance, in job units.
    tolerance: f64,
    pub(super) done: Vec<Path>,
    pub(super) current: Vec<P>,
}

impl Outlines {
    pub(super) fn new(m: Matrix, tolerance: f64) -> Self {
        Outlines { m, tolerance, done: Vec::new(), current: Vec::new() }
    }

    fn steps(&self, length: f64) -> usize {
        ((length * self.m.size() / self.tolerance).sqrt().ceil() as usize).clamp(4, 96)
    }

    pub(super) fn finish(&mut self, closed: bool) {
        let mut pts: Vec<P> = Vec::with_capacity(self.current.len());
        for p in self.current.drain(..) {
            let q = self.m.apply(p);
            if pts.last().is_none_or(|l: &P| (l[0] - q[0]).hypot(l[1] - q[1]) > crate::geom::SAME) {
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
        if rx < crate::geom::NIL || ry < crate::geom::NIL {
            self.current.push(to);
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
        for i in 1..=n {
            let t = start + turn * i as f64 / n as f64;
            let (px, py) = (rx * t.cos(), ry * t.sin());
            self.current.push([c * px - s * py + cx, s * px + c * py + cy]);
        }
    }

    pub(super) fn path_data(&mut self, d: &str) {
        let mut scan = Scan::new(d);
        let (mut at, mut start): (P, P) = ([0.0, 0.0], [0.0, 0.0]);
        // The control point of the last curve, for the smooth curve commands.
        let mut cubic_ctrl: Option<P> = None;
        let mut quad_ctrl: Option<P> = None;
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
            let rel = command.is_ascii_lowercase();
            let base = if rel { at } else { [0.0, 0.0] };
            let read = |scan: &mut Scan| -> Option<P> { Some([scan.number()? + base[0], scan.number()? + base[1]]) };
            let kind = command.to_ascii_uppercase();
            let ok = (|| -> Option<()> {
                match kind {
                    b'M' => {
                        let p = read(&mut scan)?;
                        if !self.current.is_empty() {
                            self.finish(false);
                        }
                        self.current.push(p);
                        at = p;
                        start = p;
                    }
                    b'L' => {
                        let p = read(&mut scan)?;
                        self.begin_if_needed(at);
                        self.current.push(p);
                        at = p;
                    }
                    b'H' => {
                        let x = scan.number()? + base[0];
                        self.begin_if_needed(at);
                        at = [x, at[1]];
                        self.current.push(at);
                    }
                    b'V' => {
                        let y = scan.number()? + base[1];
                        self.begin_if_needed(at);
                        at = [at[0], y];
                        self.current.push(at);
                    }
                    b'C' | b'S' => {
                        let first = if kind == b'C' {
                            read(&mut scan)?
                        } else {
                            cubic_ctrl.map_or(at, |c| [2.0 * at[0] - c[0], 2.0 * at[1] - c[1]])
                        };
                        let second = read(&mut scan)?;
                        let end = read(&mut scan)?;
                        self.begin_if_needed(at);
                        self.cubic(at, first, second, end);
                        cubic_ctrl = Some(second);
                        at = end;
                    }
                    b'Q' | b'T' => {
                        let ctrl = if kind == b'Q' {
                            read(&mut scan)?
                        } else {
                            quad_ctrl.map_or(at, |c| [2.0 * at[0] - c[0], 2.0 * at[1] - c[1]])
                        };
                        let end = read(&mut scan)?;
                        self.begin_if_needed(at);
                        self.quadratic(at, ctrl, end);
                        quad_ctrl = Some(ctrl);
                        at = end;
                    }
                    b'A' => {
                        let (rx, ry, angle) = (scan.number()?, scan.number()?, scan.number()?);
                        let (large, sweep) = (scan.flag()?, scan.flag()?);
                        let end = read(&mut scan)?;
                        self.begin_if_needed(at);
                        self.arc(at, rx, ry, angle, large, sweep, end);
                        at = end;
                    }
                    b'Z' => {
                        self.finish(true);
                        at = start;
                    }
                    _ => return None,
                }
                Some(())
            })();
            if !matches!(kind, b'C' | b'S') {
                cubic_ctrl = None;
            }
            if !matches!(kind, b'Q' | b'T') {
                quad_ctrl = None;
            }
            // A broken file keeps what was read before the fault; so does a step that read nothing
            // (numbers after a Z, which takes none), or it would go round for ever.
            if ok.is_none() || scan.at == was_at {
                break;
            }
        }
        if !self.current.is_empty() {
            self.finish(false);
        }
    }

    fn begin_if_needed(&mut self, at: P) {
        if self.current.is_empty() {
            self.current.push(at);
        }
    }

    pub(super) fn ellipse(&mut self, c: P, rx: f64, ry: f64) {
        let n = self.steps(std::f64::consts::TAU * rx.max(ry)).max(12) * 2;
        for i in 0..n {
            let t = std::f64::consts::TAU * i as f64 / n as f64;
            self.current.push([c[0] + rx * t.cos(), c[1] + ry * t.sin()]);
        }
        self.finish(true);
    }

    pub(super) fn rectangle(&mut self, x: f64, y: f64, w: f64, h: f64, rx: f64, ry: f64) {
        let (rx, ry) = (rx.min(w / 2.0), ry.min(h / 2.0));
        if rx <= 0.0 || ry <= 0.0 {
            self.current.extend([[x, y], [x + w, y], [x + w, y + h], [x, y + h]]);
        } else {
            self.current.push([x + rx, y]);
            self.current.push([x + w - rx, y]);
            self.arc([x + w - rx, y], rx, ry, 0.0, false, true, [x + w, y + ry]);
            self.current.push([x + w, y + h - ry]);
            self.arc([x + w, y + h - ry], rx, ry, 0.0, false, true, [x + w - rx, y + h]);
            self.current.push([x + rx, y + h]);
            self.arc([x + rx, y + h], rx, ry, 0.0, false, true, [x, y + h - ry]);
            self.current.push([x, y + ry]);
            self.arc([x, y + ry], rx, ry, 0.0, false, true, [x + rx, y]);
        }
        self.finish(true);
    }
}
