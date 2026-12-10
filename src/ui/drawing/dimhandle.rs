//! Dimensions drawn on the sheet, and the handles that change one once it's drawn: its two ends,
//! how far its line stands from them, and where its text is.

use crate::geom::{self, Path, P};
use crate::ui::app::{App, LeftForm, Tool2, Vector, Xform};
use crate::ui::drawing::types::Drag;
use crate::ui::theme;
use egui::{Color32, Painter, Pos2, Rect, Stroke, StrokeKind};
use serde::{Deserialize, Serialize};

/// How long an arrow head is, for text of height 1.
const HEAD: f64 = 0.6;

/// What a dimension's lines don't say by themselves.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Mark {
    /// Follows the line from one end to the other, rather than keeping its own way.
    pub along: bool,
    pub decimals: usize,
    /// The words it says; the length it measures when empty.
    #[serde(default)]
    pub text: String,
    /// How far its text was dragged from its usual place, along the dimension and up from it, for
    /// text of height 1.
    #[serde(default)]
    pub place: [f64; 2],
}

/// Where a dimension is: between two points, its line parallel to `dir` and `off` from the first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Span {
    pub a: P,
    pub b: P,
    /// Of length 1, the way from `a` to `b` is measured.
    pub dir: P,
    pub off: f64,
    /// The height of its text.
    pub size: f64,
}

impl Span {
    /// What it measures.
    fn length(&self) -> f64 {
        dot([self.b[0] - self.a[0], self.b[1] - self.a[1]], self.dir)
    }

    /// The two ends of its line.
    fn line(&self) -> (P, P) {
        let (n, len) = (left_of(self.dir), self.length());
        let p = [self.a[0] + n[0] * self.off, self.a[1] + n[1] * self.off];
        (p, [p[0] + self.dir[0] * len, p[1] + self.dir[1] * len])
    }

    /// The way its text is read, never upside down.
    fn reading(&self) -> P {
        if self.dir[0] < -1e-9 || (self.dir[0].abs() <= crate::geom::SAME && self.dir[1] < 0.0) {
            [-self.dir[0], -self.dir[1]]
        } else {
            self.dir
        }
    }

    /// Its lines: one from each end, the line between with an arrow at each end, then its text.
    pub(super) fn paths(&self, mark: &Mark) -> Vec<Path> {
        let (p, q) = self.line();
        let head = self.size * HEAD;
        let arrow = |at: P, d: P| {
            let n = left_of(d);
            let wing = |s: f64| [at[0] + (d[0] + n[0] * 0.35 * s) * head, at[1] + (d[1] + n[1] * 0.35 * s) * head];
            vec![wing(1.0), at, wing(-1.0)]
        };
        let mut paths = vec![
            Path::open(vec![self.a, p]),
            Path::open(vec![self.b, q]),
            Path::open(vec![p, q]),
            Path::open(arrow(p, self.dir)),
            Path::open(arrow(q, [-self.dir[0], -self.dir[1]])),
        ];
        let label = if mark.text.is_empty() { format!("{:.*}", mark.decimals, self.length()) } else { mark.text.clone() };
        let read = self.reading();
        let up = left_of(read);
        let (along, above) = (mark.place[0] * self.size, (mark.place[1] + 0.4) * self.size);
        let at = [(p[0] + q[0]) / 2.0 + read[0] * along + up[0] * above, (p[1] + q[1]) / 2.0 + read[1] * along + up[1] * above];
        let glyphs = geom::text_paths(&label, self.size, [0.0, 0.0]);
        let width = geom::bbox(&glyphs).map_or(0.0, |(_, hi)| hi[0]);
        for mut g in glyphs {
            for t in &mut g.pts {
                let x = t[0] - width / 2.0;
                *t = [at[0] + x * read[0] + t[1] * up[0], at[1] + x * read[1] + t[1] * up[1]];
            }
            paths.push(g);
        }
        paths
    }

    /// The span a dimension's lines show, wherever they were moved, turned or resized to since.
    /// None once they're no longer laid out as a dimension's.
    fn of(paths: &[Path]) -> Option<Span> {
        let [a, b, line, head, tail, ..] = paths else { return None };
        let (&[a, p], &[b, q], &[p2, q2]) = (a.pts.as_slice(), b.pts.as_slice(), line.pts.as_slice()) else { return None };
        let close = |x: P, y: P| (x[0] - y[0]).hypot(x[1] - y[1]) < crate::geom::NEAR;
        if !close(p, p2) || !close(q, q2) || head.pts.len() != 3 || tail.pts.len() != 3 || !close(head.pts[1], p) {
            return None;
        }
        let len = (q[0] - p[0]).hypot(q[1] - p[1]);
        if len < crate::geom::NEAR {
            return None;
        }
        let dir = [(q[0] - p[0]) / len, (q[1] - p[1]) / len];
        let off = dot([p[0] - a[0], p[1] - a[1]], left_of(dir));
        let size = dot([head.pts[0][0] - p[0], head.pts[0][1] - p[1]], dir).abs() / HEAD;
        // Stretched out of square, its ends are no longer straight across from its line.
        let span = Span { a, b, dir, off, size };
        let (x, y) = span.line();
        (close(x, p) && close(y, q) && size > crate::geom::SAME).then_some(span)
    }

    /// The same with its ends at `a` and `b`, its line where it was. None when they're too close.
    fn between(&self, a: P, b: P, mark: &Mark) -> Option<Span> {
        let d = [b[0] - a[0], b[1] - a[1]];
        let len = if mark.along { d[0].hypot(d[1]) } else { dot(d, self.dir).abs() };
        if len < crate::geom::NEAR {
            return None;
        }
        let mut new = Span { a, b, ..*self };
        if mark.along {
            new.dir = [d[0] / len, d[1] / len];
        } else {
            // Its line stays where it is; crossing over the other end turns it round.
            let (p, _) = self.line();
            new.off = dot([p[0] - a[0], p[1] - a[1]], left_of(self.dir));
            if dot(d, self.dir) < 0.0 {
                new.dir = [-self.dir[0], -self.dir[1]];
                new.off = -new.off;
            }
        }
        Some(new)
    }
}

/// A handle of a dimension.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Grip {
    From,
    To,
    Line,
    Text,
}

/// A handle being dragged: the dimension as it was, and where it was grabbed.
#[derive(Clone, Debug)]
pub(crate) struct Pull {
    pub id: u64,
    grip: Grip,
    start: P,
    span: Span,
    place: [f64; 2],
    changed: bool,
}

impl App {
    /// The dimension whose handles show: the only shape chosen.
    fn chosen_dimension(&self) -> Option<(u64, &Mark, Span)> {
        let [only] = self.selected.as_slice() else { return None };
        let ready = match &self.left {
            LeftForm::None => self.handles_on.as_deref() != Some(self.selected.as_slice()),
            LeftForm::Xform(f) => f.kind == Xform::Dimension,
            _ => false,
        };
        if self.tool != Tool2::Select || !ready {
            return None;
        }
        let v = self.doc.vectors.iter().find(|v| v.id == *only)?;
        dimension_of(v).map(|(mark, span)| (v.id, mark, span))
    }

    /// The chosen dimension's handles, on the screen. While more dimensions are being drawn, its ends
    /// have none: the next one often starts right there.
    pub(crate) fn dimension_handles(&self) -> Vec<(Grip, Pos2)> {
        let Some((id, _, span)) = self.chosen_dimension() else { return Vec::new() };
        let (p, q) = span.line();
        let mut out = Vec::new();
        if matches!(self.left, LeftForm::None) {
            out.push((Grip::From, self.to_screen(span.a)));
            out.push((Grip::To, self.to_screen(span.b)));
        }
        out.push((Grip::Line, self.to_screen([(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0])));
        let v = self.doc.vectors.iter().find(|v| v.id == id);
        if let Some((lo, hi)) = v.and_then(|v| geom::bbox(v.paths.get(5..)?)) {
            out.push((Grip::Text, self.to_screen([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0])));
        }
        out
    }

    /// Changes the chosen dimension by dragging one of its handles: whether the pointer was taken
    /// up by that.
    pub(super) fn drag_dimension(&mut self, response: &egui::Response, pointer: Option<Pos2>, press: Option<Pos2>) -> bool {
        let under = |app: &App, at: Pos2| app.dimension_handles().into_iter().find(|(_, h)| (*h - at).length() < 8.0).map(|(g, _)| g);
        if response.hover_pos().is_some_and(|p| under(self, p).is_some()) {
            response.ctx.set_cursor_icon(egui::CursorIcon::Grab);
        }
        if let Some((at, grip)) = press.and_then(|p| Some((p, under(self, p)?))) {
            if let Some((id, mark, span)) = self.chosen_dimension() {
                let pull = Pull { id, grip, start: self.to_world(at), span, place: mark.place, changed: false };
                self.view2d.drag = Drag::Dimension(Box::new(pull));
            }
        }
        let Drag::Dimension(pull) = &self.view2d.drag else { return false };
        let pull = Pull::clone(pull);
        if let Some(p) = pointer {
            let raw = self.to_world(p);
            let to = if pull.grip == Grip::Text { raw } else { self.snapped(raw) };
            if self.pull_dimension(&pull, to) && !pull.changed {
                self.view2d.drag = Drag::Dimension(Box::new(Pull { changed: true, ..pull }));
            }
        }
        if response.drag_stopped() {
            self.view2d.drag = Drag::None;
        }
        true
    }

    /// Draws a dimension again with the handle held now at `to`: whether that changed it.
    fn pull_dimension(&mut self, pull: &Pull, to: P) -> bool {
        let Some(i) = self.doc.vectors.iter().position(|v| v.id == pull.id) else { return false };
        let Some(mut mark) = self.doc.vectors[i].dimension.as_deref().cloned() else { return false };
        let was = pull.span;
        let span = match pull.grip {
            Grip::From => was.between(to, was.b, &mark),
            Grip::To => was.between(was.a, to, &mark),
            Grip::Line => Some(Span { off: dot([to[0] - was.a[0], to[1] - was.a[1]], left_of(was.dir)), ..was }),
            Grip::Text => {
                let (read, moved) = (was.reading(), [to[0] - pull.start[0], to[1] - pull.start[1]]);
                mark.place = [pull.place[0] + dot(moved, read) / was.size, pull.place[1] + dot(moved, left_of(read)) / was.size];
                Some(was)
            }
        };
        let Some(span) = span else { return false };
        let paths = span.paths(&mark);
        if paths == self.doc.vectors[i].paths {
            return false;
        }
        if !pull.changed {
            self.checkpoint();
        }
        self.doc.vectors[i].paths = paths;
        self.doc.vectors[i].dimension = Some(Box::new(mark));
        self.dirty = true;
        let unit = self.doc.job.units.word();
        self.status = tf!("Dimension: {:.3} {}", span.length(), unit);
        true
    }

    pub(super) fn paint_dimension_handles(&self, painter: &Painter) {
        let edge = Stroke::new(1.5, theme::ACCENT);
        for (grip, at) in self.dimension_handles() {
            match grip {
                Grip::From | Grip::To => {
                    painter.circle(at, 4.5, Color32::WHITE, edge);
                }
                Grip::Line => {
                    let r = egui::vec2(5.5, 5.5);
                    let corners =
                        vec![at - egui::vec2(0.0, r.y), at + egui::vec2(r.x, 0.0), at + egui::vec2(0.0, r.y), at - egui::vec2(r.x, 0.0)];
                    painter.add(egui::Shape::convex_polygon(corners, Color32::WHITE, edge));
                }
                Grip::Text => {
                    let r = Rect::from_center_size(at, egui::vec2(8.0, 8.0));
                    painter.rect(r, 1.5, Color32::WHITE, edge, StrokeKind::Middle);
                }
            }
        }
    }
}

fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn left_of(d: P) -> P {
    [-d[1], d[0]]
}

/// The dimension a shape is, if it's one.
fn dimension_of(v: &Vector) -> Option<(&Mark, Span)> {
    Some((v.dimension.as_deref()?, Span::of(&v.paths)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_say_where_the_dimension_is_after_it_is_moved_and_turned() {
        let mark = Mark { decimals: 2, ..Default::default() };
        let span = Span { a: [1.0, 1.0], b: [4.0, 5.0], dir: [1.0, 0.0], off: 6.0, size: 0.5 };
        let mut paths = span.paths(&mark);
        assert_eq!(span.length(), 3.0);
        for p in paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
            *p = [10.0 - p[1], p[0] * 1.0 + 2.0];
        }
        let found = Span::of(&paths).expect("still a dimension");
        assert!((found.length() - 3.0).abs() < 1e-9 && (found.off - 6.0).abs() < 1e-9 && (found.size - 0.5).abs() < 1e-9, "{found:?}");
        // Stretched out of square, it's only lines.
        for p in paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
            p[0] += p[1] * 0.3;
        }
        assert_eq!(Span::of(&paths), None);
    }

    #[test]
    fn an_end_pulled_past_the_other_keeps_the_line_in_place() {
        let mark = Mark::default();
        let span = Span { a: [0.0, 0.0], b: [4.0, 0.0], dir: [1.0, 0.0], off: 2.0, size: 0.5 };
        let turned = span.between([6.0, 1.0], span.b, &mark).unwrap();
        assert_eq!(turned.length(), 2.0);
        let (p, q) = turned.line();
        assert!((p[1] - 2.0).abs() < 1e-9 && (q[1] - 2.0).abs() < 1e-9, "{p:?} {q:?}");
        assert_eq!(span.between(span.b, span.b, &mark), None);
    }
}
