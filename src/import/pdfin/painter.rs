//! The painter: follows a page's drawing commands and keeps the paths they paint.

use super::commands::Commands;
use super::find;
use crate::geom::{Path, P};

/// How deep forms within forms are followed.
const DEEPEST_FORM: usize = 6;

/// Follows a page's drawing commands, with the transforms in force.
pub(super) struct Painter {
    /// How far a step drawn for a curve may stray from it, in the job's unit.
    sag: f64,
    ctm: [f64; 6],
    saved: Vec<[f64; 6]>,
    path: Vec<Path>,
    current: Vec<P>,
    start: P,
    pen: P,
    clipping: bool,
    pub(super) objects: Vec<Vec<Path>>,
    pub(super) resources: Vec<u8>,
    depth: usize,
}

impl Painter {
    pub(super) fn new(ctm: [f64; 6], sag: f64) -> Painter {
        Painter {
            sag,
            ctm,
            saved: Vec::new(),
            path: Vec::new(),
            current: Vec::new(),
            start: [0.0; 2],
            pen: [0.0; 2],
            clipping: false,
            objects: Vec::new(),
            resources: Vec::new(),
            depth: 0,
        }
    }

    fn place(&self, x: f64, y: f64) -> P {
        let m = self.ctm;
        [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]]
    }

    fn end_subpath(&mut self, closed: bool) {
        if self.current.len() >= 2 {
            let mut pts = std::mem::take(&mut self.current);
            let ends_at_start =
                pts.len() > 2 && (pts[0][0] - pts[pts.len() - 1][0]).hypot(pts[0][1] - pts[pts.len() - 1][1]) < crate::geom::SAME;
            if ends_at_start {
                pts.pop();
            }
            self.path.push(if closed || ends_at_start { Path::closed(pts) } else { Path::open(pts) });
        }
        self.current.clear();
    }

    fn line_to(&mut self, q: P) {
        if self.current.is_empty() {
            self.current.push(self.place(self.pen[0], self.pen[1]));
        }
        self.current.push(self.place(q[0], q[1]));
        self.pen = q;
    }

    fn curve_to(&mut self, c1: P, c2: P, end: P) {
        if self.current.is_empty() {
            self.current.push(self.place(self.pen[0], self.pen[1]));
        }
        let (a, b, c, d) =
            (self.place(self.pen[0], self.pen[1]), self.place(c1[0], c1[1]), self.place(c2[0], c2[1]), self.place(end[0], end[1]));
        let n = crate::model3d::crv3d::bezier_steps(a, b, c, d, self.sag).clamp(2, 400);
        for k in 1..=n {
            let t = k as f64 / n as f64;
            let u = 1.0 - t;
            let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            self.current
                .push([w[0] * a[0] + w[1] * b[0] + w[2] * c[0] + w[3] * d[0], w[0] * a[1] + w[1] * b[1] + w[2] * c[1] + w[3] * d[1]]);
        }
        self.pen = end;
    }

    /// The path painted (or only used to clip, then dropped).
    fn paint(&mut self, filled: bool, keep: bool) {
        self.end_subpath(filled);
        let path = std::mem::take(&mut self.path);
        if keep && !self.clipping && !path.is_empty() {
            self.objects.push(path);
        }
        self.clipping = false;
    }

    /// Runs drawing commands. `postscript` skips what lies between braces (procedure
    /// definitions) and knows PostScript's and Illustrator's names for the same commands.
    pub(super) fn run(&mut self, data: &[u8], postscript: bool, forms: &mut FindForm) {
        let mut text = Commands { data, i: 0, stack: Vec::new(), last_name: Vec::new(), braces: 0 };
        while text.i < data.len() {
            if text.skip() {
                continue;
            }
            let Some(word) = text.word() else { continue };
            if text.number(word) {
                continue;
            }
            if postscript && text.braces > 0 {
                text.stack.clear();
                continue;
            }
            // Inline pictures: skipped up to their end.
            if word == b"BI" {
                if let Some(e) = find(data, b"EI", text.i) {
                    text.i = e + 2;
                }
                text.stack.clear();
                continue;
            }
            if !(self.transform(word, &text) || self.outline(word, &text) || self.painting(word)) {
                self.form(word, &text.last_name, forms);
            }
            text.stack.clear();
        }
    }

    /// The commands that keep, bring back and change the transform. False for any other.
    fn transform(&mut self, word: &[u8], text: &Commands) -> bool {
        match word {
            b"q" | b"gsave" => self.saved.push(self.ctm),
            b"Q" | b"grestore" => {
                if let Some(m) = self.saved.pop() {
                    self.ctm = m;
                }
            }
            b"cm" | b"concat" => {
                if let Some(v) = text.take(6) {
                    self.ctm = compose([v[0], v[1], v[2], v[3], v[4], v[5]], self.ctm);
                }
            }
            _ => return false,
        }
        true
    }

    /// The commands that build the path: moves, lines, curves, rectangles. False for any other.
    fn outline(&mut self, word: &[u8], text: &Commands) -> bool {
        match word {
            b"m" | b"moveto" => {
                if let Some(v) = text.take(2) {
                    self.end_subpath(false);
                    self.pen = [v[0], v[1]];
                    self.start = self.pen;
                }
            }
            b"l" | b"L" | b"lineto" => {
                if let Some(v) = text.take(2) {
                    self.line_to([v[0], v[1]]);
                }
            }
            b"c" | b"C" | b"curveto" => {
                if let Some(v) = text.take(6) {
                    self.curve_to([v[0], v[1]], [v[2], v[3]], [v[4], v[5]]);
                }
            }
            b"v" | b"V" => {
                if let Some(v) = text.take(4) {
                    self.curve_to(self.pen, [v[0], v[1]], [v[2], v[3]]);
                }
            }
            b"y" | b"Y" => {
                if let Some(v) = text.take(4) {
                    self.curve_to([v[0], v[1]], [v[2], v[3]], [v[2], v[3]]);
                }
            }
            b"h" | b"closepath" => {
                self.end_subpath(true);
                self.pen = self.start;
            }
            b"re" => {
                if let Some(v) = text.take(4) {
                    self.end_subpath(false);
                    let (x, y, w, h) = (v[0], v[1], v[2], v[3]);
                    self.current = vec![self.place(x, y), self.place(x + w, y), self.place(x + w, y + h), self.place(x, y + h)];
                    self.end_subpath(true);
                    self.pen = [x, y];
                    self.start = self.pen;
                }
            }
            _ => return false,
        }
        true
    }

    /// The commands that paint the path, clip with it or drop it. False for any other.
    fn painting(&mut self, word: &[u8]) -> bool {
        match word {
            b"W" | b"W*" | b"clip" | b"eoclip" => self.clipping = true,
            b"S" | b"stroke" => self.paint(false, true),
            b"s" => {
                self.end_subpath(true);
                self.paint(false, true);
            }
            b"f" | b"F" | b"f*" | b"fill" | b"eofill" | b"B" | b"B*" | b"b" | b"b*" => self.paint(true, true),
            b"n" | b"N" | b"newpath" => self.paint(false, false),
            _ => return false,
        }
        true
    }

    /// `Do`: the form called `name` drawn in place, under its own matrix and resources.
    fn form(&mut self, word: &[u8], name: &[u8], forms: &mut FindForm) {
        if word != b"Do" || self.depth >= DEEPEST_FORM {
            return;
        }
        let res = self.resources.clone();
        if let Some((content, m, inner)) = forms(name, &res) {
            let (saved_ctm, saved_res) = (self.ctm, std::mem::replace(&mut self.resources, inner));
            self.ctm = compose(m, self.ctm);
            self.depth += 1;
            self.run(&content, false, forms);
            self.depth -= 1;
            self.ctm = saved_ctm;
            self.resources = saved_res;
        }
    }
}

/// A form drawn by `Do`: its content, its matrix, and its own resources.
type Form = (Vec<u8>, [f64; 6], Vec<u8>);
/// Finds a form by its name among the resources given.
type FindForm<'a> = dyn FnMut(&[u8], &[u8]) -> Option<Form> + 'a;

/// [a b c d e f] then [g h i j k l]: the first applied first.
fn compose(m: [f64; 6], n: [f64; 6]) -> [f64; 6] {
    [
        m[0] * n[0] + m[1] * n[2],
        m[0] * n[1] + m[1] * n[3],
        m[2] * n[0] + m[3] * n[2],
        m[2] * n[1] + m[3] * n[3],
        m[4] * n[0] + m[5] * n[2] + n[4],
        m[4] * n[1] + m[5] * n[3] + n[5],
    ]
}
