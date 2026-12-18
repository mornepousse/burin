//! The drawing commands of a page, PostScript's and PDF's, each read and acted on.

use super::document::{Document, Found};
use super::types::Pen;
use super::Painter;
use crate::import::pdfin::commands::Commands;
use crate::import::pdfin::find;
use crate::import::LeftOut;

/// How deep forms within forms are followed.
const DEEPEST_FORM: usize = 6;

/// The most forms drawn, copies counted.
const MOST_FORMS: usize = 20_000;
/// The most of the drawing's state kept to be brought back.
const MOST_SAVED: usize = 10_000;

impl Painter {
    /// Runs drawing commands. `postscript` skips what lies between braces (procedure
    /// definitions) and knows PostScript's and Illustrator's names for the same commands.
    pub(in crate::import::pdfin) fn run(&mut self, data: &[u8], postscript: bool, document: &dyn Document) {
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
        if spent && self.left_out.of(LeftOut::TooBig) == 0 {
            self.left_out.add(LeftOut::TooBig);
        }
        spent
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
