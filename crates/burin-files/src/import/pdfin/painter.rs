//! The painter: follows a page's drawing commands and keeps the paths they paint.

use super::commands::Commands;
use super::find;
use super::postscript::ShortNames;
use crate::import::Budget;
use crate::import::{LeftOut, LeftOuts};
use burin_geometry::geom::{Path, P};
use std::rc::Rc;

/// How deep forms within forms are followed.
const DEEPEST_FORM: usize = 6;

/// The most forms drawn, copies counted.
const MOST_FORMS: usize = 20_000;
/// The points made from one file, copies kept by `gsave` counted: beyond, it is damaged or made
/// to fill the memory.
#[cfg(not(test))]
pub(super) const POINT_BUDGET: usize = 20_000_000;
/// Smaller in tests, so a hostile file reaches it quickly.
#[cfg(test)]
pub(super) const POINT_BUDGET: usize = 1_000_000;
/// The bytes read again to draw forms, each time counted, and to look through resources, once
/// for each: a long form drawn many times would otherwise take hours.
#[cfg(not(test))]
const WORK_BYTES_BUDGET: usize = 2_000_000_000;
/// Smaller in tests, so a hostile file reaches it quickly.
#[cfg(test)]
const WORK_BYTES_BUDGET: usize = 20_000_000;
/// The most of the drawing's state kept to be brought back.
const MOST_SAVED: usize = 10_000;

/// What a page's drawing draws with, kept beside it in the file. Resources looked through the
/// first time take what is read from `work`; nothing is found once it is spent.
pub(super) trait Document {
    /// What `Do` draws, by its name among the resources given.
    fn found(&self, name: &[u8], resources: &Rc<[u8]>, work: &mut Budget) -> Option<Found>;
    /// Whether the layer of this name is hidden.
    fn hidden(&self, name: &[u8], resources: &Rc<[u8]>, work: &mut Budget) -> bool;
}

/// What `Do` draws.
pub(super) enum Found {
    /// A form: its content (unpacked once however often it is drawn), its matrix, and its own
    /// resources.
    Form(Rc<[u8]>, [f64; 6], Rc<[u8]>),
    Picture,
    /// Something on a hidden layer.
    Hidden,
}

/// PostScript keeps nothing beside its drawing.
pub(super) struct NoDocument;

impl Document for NoDocument {
    fn found(&self, _: &[u8], _: &Rc<[u8]>, _: &mut Budget) -> Option<Found> {
        None
    }
    fn hidden(&self, _: &[u8], _: &Rc<[u8]>, _: &mut Budget) -> bool {
        false
    }
}

/// The path being drawn: its outlines done, the one in hand, and the pen.
#[derive(Clone, Default)]
struct Pen {
    path: Vec<Path>,
    current: Vec<P>,
    start: P,
    at: P,
    /// The pen has been put somewhere since the path began.
    placed: bool,
    /// Points of the path were refused by the budget: it is left out whole.
    cut: bool,
    /// The points the path holds, counted as they are made.
    points: usize,
}

/// Follows a page's drawing commands, with the transforms in force.
pub(super) struct Painter {
    /// How far a step drawn for a curve may stray from it, in the job's unit.
    sag: f64,
    ctm: [f64; 6],
    saved: Vec<([f64; 6], Option<Pen>)>,
    pen: Pen,
    pub(super) objects: Vec<Vec<Path>>,
    pub(super) left_out: LeftOuts,
    pub(super) resources: Rc<[u8]>,
    depth: usize,
    forms_drawn: usize,
    /// The marked parts open, each with whether it is on a hidden layer.
    marked: Vec<bool>,
    short_names: ShortNames,
    /// Text that doesn't show: the words under a scanned page.
    unseen_text: bool,
    /// The block of text in hand has been counted.
    text_counted: bool,
    /// The points that may still be made, copies of the path kept by `gsave` counted.
    budget: Budget,
    /// The bytes that may still be read again for forms and look-ups.
    work: Budget,
}

impl Painter {
    pub(super) fn new(ctm: [f64; 6], sag: f64) -> Painter {
        Painter {
            sag,
            ctm,
            saved: Vec::new(),
            pen: Pen::default(),
            objects: Vec::new(),
            left_out: LeftOuts::default(),
            resources: Rc::from([]),
            depth: 0,
            forms_drawn: 0,
            marked: Vec::new(),
            short_names: ShortNames::default(),
            unseen_text: false,
            text_counted: false,
            budget: Budget::of_points(POINT_BUDGET),
            work: Budget::of_work(WORK_BYTES_BUDGET),
        }
    }

    /// Takes room for `n` more points of the path; false, the path then left out, when there
    /// is none.
    fn room(&mut self, n: usize) -> bool {
        if self.budget.take_points(n) {
            self.pen.points += n;
            return true;
        }
        self.pen.cut = true;
        false
    }

    /// Counts something left out, or hidden.
    fn leave_out(&mut self, kind: LeftOut) {
        let hidden = self.marked.contains(&true);
        self.left_out.add(if hidden { LeftOut::Hidden } else { kind });
    }

    fn place(&self, x: f64, y: f64) -> P {
        let m = self.ctm;
        [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]]
    }

    fn end_subpath(&mut self, closed: bool) {
        if self.pen.current.len() >= 2 {
            let mut pts = std::mem::take(&mut self.pen.current);
            let ends_at_start =
                pts.len() > 2 && (pts[0][0] - pts[pts.len() - 1][0]).hypot(pts[0][1] - pts[pts.len() - 1][1]) < burin_geometry::geom::SAME;
            if ends_at_start {
                pts.pop();
            }
            self.pen.path.push(if closed || ends_at_start { Path::closed(pts) } else { Path::open(pts) });
        }
        self.pen.current.clear();
    }

    fn line_to(&mut self, q: P) {
        let from = std::mem::replace(&mut self.pen.at, q);
        let first = usize::from(self.pen.current.is_empty());
        if !self.room(1 + first) {
            return;
        }
        if first == 1 {
            self.pen.current.push(self.place(from[0], from[1]));
        }
        self.pen.current.push(self.place(q[0], q[1]));
    }

    fn curve_to(&mut self, c1: P, c2: P, end: P) {
        let (a, b, c, d) =
            (self.place(self.pen.at[0], self.pen.at[1]), self.place(c1[0], c1[1]), self.place(c2[0], c2[1]), self.place(end[0], end[1]));
        let n = burin_geometry::bezier::steps_within(a, b, c, d, self.sag).clamp(2, 400);
        let first = usize::from(self.pen.current.is_empty());
        if !self.room(n + first) {
            self.pen.at = end;
            return;
        }
        if first == 1 {
            self.pen.current.push(a);
        }
        for k in 1..=n {
            let t = k as f64 / n as f64;
            let u = 1.0 - t;
            let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            self.pen
                .current
                .push([w[0] * a[0] + w[1] * b[0] + w[2] * c[0] + w[3] * d[0], w[0] * a[1] + w[1] * b[1] + w[2] * c[1] + w[3] * d[1]]);
        }
        self.pen.at = end;
    }

    /// The path painted, or dropped.
    fn paint(&mut self, filled: bool, keep: bool) {
        self.end_subpath(filled);
        let pen = std::mem::take(&mut self.pen);
        if keep && pen.cut {
            return self.left_out.add(LeftOut::TooMany);
        }
        let path = pen.path;
        if !keep || path.is_empty() {
            return;
        }
        if self.marked.contains(&true) {
            self.left_out.add(LeftOut::Hidden);
        } else {
            self.objects.push(path);
        }
    }

    /// Runs drawing commands. `postscript` skips what lies between braces (procedure
    /// definitions) and knows PostScript's and Illustrator's names for the same commands.
    pub(super) fn run(&mut self, data: &[u8], postscript: bool, document: &dyn Document) {
        let mut text = Commands::new(data);
        while text.i < data.len() && !self.work.is_used_up() {
            if text.skip() {
                if let Some((name, body)) = text.procedure.take().filter(|_| postscript) {
                    self.short_names.define(&name, body);
                }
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
            if word == b"BI" && !postscript {
                // With no end, the rest is the picture: searched once, not again at each `BI`.
                text.i = find(data, b"EI", text.i).map_or(data.len(), |e| e + 2);
                self.leave_out(LeftOut::Picture);
                text.done();
                continue;
            }
            match self.short_names.commands(word) {
                Some(commands) => commands.iter().for_each(|c| self.postscript_command(c, &mut text, document)),
                None if postscript => self.postscript_command(word, &mut text, document),
                None => self.command(word, &text, document),
            }
            text.done();
        }
    }

    /// One command of a PostScript file, whose numbers are then used up.
    fn postscript_command(&mut self, word: &[u8], text: &mut Commands, document: &dyn Document) {
        if !self.postscript_outline(word, text) {
            self.command(word, text, document);
        }
        text.stack.clear();
    }

    fn command(&mut self, word: &[u8], text: &Commands, document: &dyn Document) {
        if !(self.transform(word, text) || self.outline(word, text) || self.painting(word) || self.words(word, text)) {
            self.layer(word, text, document);
            if word == b"Do" {
                self.form(&text.last_name, document);
            }
        }
    }

    /// The commands only PostScript has: moves counted from the pen, arcs, rectangles painted at
    /// once, the page moved, scaled and turned. False for any other.
    fn postscript_outline(&mut self, word: &[u8], text: &Commands) -> bool {
        let [x, y] = self.pen.at;
        match (word, text.take(6), text.take(5), text.take(4), text.take(2)) {
            (b"rmoveto", .., Some(v)) => self.move_to([x + v[0], y + v[1]]),
            (b"rlineto", .., Some(v)) => self.line_to([x + v[0], y + v[1]]),
            (b"rcurveto", Some(v), ..) => self.curve_to([x + v[0], y + v[1]], [x + v[2], y + v[3]], [x + v[4], y + v[5]]),
            (b"arc" | b"arcn", _, Some(v), ..) => self.arc([v[0], v[1]], v[2], v[3], v[4], word == b"arcn"),
            (b"rectfill" | b"rectstroke", _, _, Some(v), _) => {
                let aside = std::mem::take(&mut self.pen);
                self.rectangle(v[0], v[1], v[2], v[3]);
                self.paint(true, true);
                self.pen = aside;
            }
            (b"translate", .., Some(v)) => self.ctm = compose([1.0, 0.0, 0.0, 1.0, v[0], v[1]], self.ctm),
            (b"scale", .., Some(v)) => self.ctm = compose([v[0], 0.0, 0.0, v[1], 0.0, 0.0], self.ctm),
            (b"rotate", ..) => {
                let (s, c) = text.take(1).map_or(0.0, |v| v[0]).to_radians().sin_cos();
                self.ctm = compose([c, s, -s, c, 0.0, 0.0], self.ctm);
            }
            (b"gsave", ..) => self.save(true),
            (b"show" | b"ashow" | b"widthshow" | b"awidthshow" | b"kshow" | b"xshow" | b"yshow" | b"xyshow" | b"glyphshow", ..) => {
                self.leave_out(LeftOut::Text);
            }
            (b"image" | b"colorimage" | b"imagemask", ..) => self.leave_out(LeftOut::Picture),
            _ => return false,
        }
        true
    }

    /// The commands of texts. False for any other.
    fn words(&mut self, word: &[u8], text: &Commands) -> bool {
        match word {
            b"BT" => self.text_counted = false,
            b"Tr" => self.unseen_text = text.take(1).is_some_and(|v| v[0] == 3.0),
            b"Tj" | b"TJ" | b"'" | b"\"" => {
                if !self.unseen_text && !std::mem::replace(&mut self.text_counted, true) {
                    self.leave_out(LeftOut::Text);
                }
            }
            _ => return false,
        }
        true
    }

    /// The start and the end of a marked part, which may be on a hidden layer.
    fn layer(&mut self, word: &[u8], text: &Commands, document: &dyn Document) {
        match word {
            b"BDC" => {
                let hidden = text.name_before == b"/OC" && document.hidden(&text.last_name, &self.resources, &mut self.work);
                self.stop_if_worn_out();
                self.marked.push(hidden);
            }
            b"BMC" => self.marked.push(false),
            b"EMC" => {
                self.marked.pop();
            }
            _ => {}
        }
    }

    /// Keeps the transform to bring it back, and in PostScript the path.
    fn save(&mut self, with_path: bool) {
        if self.saved.len() >= MOST_SAVED {
            return;
        }
        // The copy of the path is counted as made: one past the budget leaves the path out.
        let pen = with_path.then(|| {
            if self.budget.take_points(self.pen.points) {
                self.pen.clone()
            } else {
                self.pen.cut = true;
                Pen { cut: true, ..Pen::default() }
            }
        });
        self.saved.push((self.ctm, pen));
    }

    /// The commands that keep, bring back and change the transform. False for any other.
    fn transform(&mut self, word: &[u8], text: &Commands) -> bool {
        match word {
            b"q" => self.save(false),
            b"Q" | b"grestore" => {
                if let Some((m, pen)) = self.saved.pop() {
                    self.ctm = m;
                    self.pen = pen.unwrap_or_else(|| std::mem::take(&mut self.pen));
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
                    self.move_to([v[0], v[1]]);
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
                    self.curve_to(self.pen.at, [v[0], v[1]], [v[2], v[3]]);
                }
            }
            b"y" | b"Y" => {
                if let Some(v) = text.take(4) {
                    self.curve_to([v[0], v[1]], [v[2], v[3]], [v[2], v[3]]);
                }
            }
            b"h" | b"closepath" => {
                self.end_subpath(true);
                self.pen.at = self.pen.start;
            }
            b"re" => {
                if let Some(v) = text.take(4) {
                    self.rectangle(v[0], v[1], v[2], v[3]);
                }
            }
            _ => return false,
        }
        true
    }

    /// The commands that paint the path or drop it. Clipping with it (W, clip) changes nothing
    /// here: what is painted through it comes in whole. False for any other.
    fn painting(&mut self, word: &[u8]) -> bool {
        match word {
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

    /// `Do`: what is called `name` drawn in place, a form under its own matrix and resources.
    fn form(&mut self, name: &[u8], document: &dyn Document) {
        let found = document.found(name, &self.resources, &mut self.work);
        if self.stop_if_worn_out() {
            return;
        }
        let (content, m, inner) = match found {
            Some(Found::Form(content, m, inner)) => (content, m, inner),
            Some(Found::Picture) => return self.leave_out(LeftOut::Picture),
            Some(Found::Hidden) => return self.left_out.add(LeftOut::Hidden),
            None => return,
        };
        if self.depth >= DEEPEST_FORM || self.forms_drawn >= MOST_FORMS {
            return self.left_out.add(LeftOut::TooMany);
        }
        // The form is read again in full; its resources are looked through once, on first use.
        if !self.work.take_work(content.len()) {
            self.stop_if_worn_out();
            return;
        }
        self.forms_drawn += 1;
        let (saved_ctm, saved_res, open) = (self.ctm, std::mem::replace(&mut self.resources, inner), self.marked.len());
        self.ctm = compose(m, self.ctm);
        self.depth += 1;
        self.run(&content, false, document);
        self.depth -= 1;
        self.ctm = saved_ctm;
        self.resources = saved_res;
        self.marked.truncate(open);
    }

    /// Once the bytes read again are spent, what the page draws from there is left out, said
    /// once. Whether it is spent.
    fn stop_if_worn_out(&mut self) -> bool {
        let spent = self.work.is_used_up();
        if spent && self.left_out.of(LeftOut::TooMany) == 0 {
            self.left_out.add(LeftOut::TooMany);
        }
        spent
    }

    /// The pen put somewhere without drawing.
    fn move_to(&mut self, p: P) {
        self.end_subpath(false);
        self.pen.at = p;
        self.pen.start = p;
        self.pen.placed = true;
    }

    /// A rectangle, whole, from its corner.
    fn rectangle(&mut self, x: f64, y: f64, w: f64, h: f64) {
        self.end_subpath(false);
        if !self.room(4) {
            return;
        }
        self.pen.current = vec![self.place(x, y), self.place(x + w, y), self.place(x + w, y + h), self.place(x, y + h)];
        self.end_subpath(true);
        self.pen.at = [x, y];
        self.pen.start = self.pen.at;
        self.pen.placed = true;
    }

    /// An arc round `c` between two angles in degrees, joined by a line to where the pen is.
    fn arc(&mut self, c: P, r: f64, from: f64, to: f64, clockwise: bool) {
        // Round the right way: as many turns on as it takes.
        let turn = if clockwise { (from - to).rem_euclid(360.0) } else { (to - from).rem_euclid(360.0) };
        let turn = if turn == 0.0 && from != to { 360.0 } else { turn };
        let sweep = if clockwise { -turn } else { turn }.to_radians();
        let at = |t: f64| [c[0] + r * t.cos(), c[1] + r * t.sin()];
        let start = from.to_radians();
        let size = (self.ctm[0] * self.ctm[3] - self.ctm[1] * self.ctm[2]).abs().sqrt() * r.abs();
        let steps = ((sweep.abs() * (size / (8.0 * self.sag)).sqrt()).ceil() as usize).clamp(8, 4096);
        // Not worked out at all when its points can't all be kept.
        if self.budget.points_left() < steps + 2 {
            self.room(steps + 2);
            self.pen.at = at(start + sweep);
            return;
        }
        if self.pen.placed {
            self.line_to(at(start));
        } else {
            self.move_to(at(start));
        }
        for k in 1..=steps {
            self.line_to(at(start + sweep * k as f64 / steps as f64));
        }
    }
}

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
