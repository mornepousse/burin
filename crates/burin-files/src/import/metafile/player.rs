//! Plays a metafile's drawing records, whichever kind of file they come from: the numbers they
//! give are the drawing's, turned into the job's with the transforms in force.

use super::canvas::Canvas;
use super::mapping::Mapping;
use super::objects::{Objects, WHITE};
use super::shapes::{self, ArcEnd};
use super::types::{Ink, Object, State};
use crate::import::affine::{apply, mirrors, Affine};
use crate::import::{LeftOut, LeftOuts};
use burin_geometry::geom::{Path, P};

/// The most states saved at once.
const MOST_SAVED: usize = 10_000;

/// The drawing being played: what is in force, what was saved of it, its objects and its lines.
#[derive(Debug)]
pub(super) struct Player {
    state: State,
    saved: Vec<State>,
    objects: Objects,
    /// Where the pen is, in the job's units.
    at: P,
    canvas: Canvas,
    /// How far a curve's steps may stray from it, in the job's units.
    sag: f64,
}

impl Player {
    /// A black pen and a white brush, arcs going the other way from the clock.
    pub(super) fn new(mapping: Mapping, sag: f64) -> Self {
        let state = State { mapping, ink: Ink { pen: Some(0), brush: Some(WHITE) }, clockwise: false };
        Player { state, saved: Vec::new(), objects: Objects::default(), at: [0.0, 0.0], canvas: Canvas::default(), sag }
    }

    pub(super) fn mapping(&mut self) -> &mut Mapping {
        &mut self.state.mapping
    }

    pub(super) fn leave_out(&mut self, kind: LeftOut) {
        self.canvas.leave_out(kind);
    }

    /// The lines drawn, each with its colour, and what was left out.
    pub(super) fn finish(self) -> (Vec<(usize, Path)>, LeftOuts) {
        self.canvas.finish(self.state.ink)
    }

    fn place(&self, p: P) -> P {
        apply(&self.state.mapping.affine(), p)
    }

    pub(super) fn save(&mut self) {
        if self.saved.len() < MOST_SAVED {
            self.saved.push(self.state.clone());
        }
    }

    /// Brings back a saved state: counted back from the last when `n` is below zero, from the
    /// first otherwise. Those saved after it are dropped with it.
    pub(super) fn restore(&mut self, n: i64) {
        let Ok(len) = i64::try_from(self.saved.len()) else { return };
        let Ok(k) = usize::try_from(if n < 0 { len + n } else { n - 1 }) else { return };
        if let Some(state) = self.saved.get(k).cloned() {
            self.state = state;
            self.saved.truncate(k);
        }
    }

    pub(super) fn set_clockwise(&mut self, clockwise: bool) {
        self.state.clockwise = clockwise;
    }

    /// A new object, in the first free place or at its own.
    pub(super) fn make(&mut self, at: Option<u32>, object: Object) {
        match at {
            Some(at) => self.objects.put(at, object),
            None => self.objects.add(object),
        }
    }

    pub(super) fn delete(&mut self, at: u32) {
        self.objects.delete(at);
    }

    /// Takes up an object made before, or a standard one: the lines from then on have its colour.
    pub(super) fn select(&mut self, at: u32) {
        match self.objects.get(at) {
            Some(Object::Pen(colour)) => {
                self.canvas.end_figure(false, self.state.ink);
                self.state.ink.pen = colour;
            }
            Some(Object::Brush(colour)) => self.state.ink.brush = colour,
            Some(Object::Other) | None => {}
        }
    }

    pub(super) fn move_to(&mut self, p: P) {
        self.canvas.end_figure(false, self.state.ink);
        self.at = self.place(p);
    }

    pub(super) fn line_to(&mut self, p: P) {
        self.lines_to(&[p]);
    }

    /// Lines from where the pen is through the points, the pen ending at the last.
    pub(super) fn lines_to(&mut self, pts: &[P]) {
        let pts: Vec<P> = pts.iter().map(|p| self.place(*p)).collect();
        if let Some(last) = pts.last() {
            let from = self.at;
            self.at = *last;
            self.canvas.extend(from, pts);
        }
    }

    /// Curves from where the pen is, by three points each: two controls and the end.
    pub(super) fn curves_to(&mut self, pts: &[P]) {
        if self.canvas.full() {
            return;
        }
        let mut from = self.at;
        let mut line = Vec::new();
        // Each curve's points are made only when there is room for them.
        let mut room = self.canvas.room_left();
        for [c1, c2, end] in pts.as_chunks::<3>().0.iter().map(|c| c.map(|p| self.place(p))) {
            let n = shapes::curve_steps(from, c1, c2, end, self.sag);
            if n > room {
                self.canvas.cut_figure();
                break;
            }
            room -= n;
            line.extend(shapes::curve(from, c1, c2, end, self.sag));
            from = end;
        }
        let start = self.at;
        self.at = from;
        self.canvas.extend(start, line);
    }

    /// A line through the points, a figure of its own; closed and filled for a polygon.
    pub(super) fn polyline(&mut self, pts: &[P], polygon: bool) {
        let ink = self.state.ink;
        self.canvas.end_figure(false, ink);
        let mut placed: Vec<P> = pts.iter().map(|p| self.place(*p)).collect();
        placed.dedup();
        if !polygon {
            if let Some((first, rest)) = placed.split_first() {
                self.canvas.extend(*first, rest.iter().copied());
            }
            self.canvas.end_figure(false, ink);
            return;
        }
        if placed.len() > 2 && placed.first() == placed.last() {
            placed.pop();
        }
        if placed.len() >= 2 {
            self.canvas.shape(Path::closed(placed), true, ink);
        }
    }

    /// Curves through the points, a figure of its own: the first point, then three by three.
    pub(super) fn curves(&mut self, pts: &[P]) {
        let Some((first, rest)) = pts.split_first() else { return };
        self.canvas.end_figure(false, self.state.ink);
        self.at = self.place(*first);
        self.curves_to(rest);
        self.canvas.end_figure(false, self.state.ink);
    }

    pub(super) fn rectangle(&mut self, b: [P; 2]) {
        let path = shapes::rectangle(&self.state.mapping.affine(), b);
        self.filled_shape(Some(path));
    }

    pub(super) fn round_rectangle(&mut self, b: [P; 2], corner: P) {
        if self.canvas.full() {
            return;
        }
        let path = shapes::round_rectangle(&self.state.mapping.affine(), b, corner, self.sag);
        self.filled_shape(Some(path));
    }

    pub(super) fn ellipse(&mut self, b: [P; 2]) {
        if self.canvas.full() {
            return;
        }
        let path = shapes::ellipse(&self.state.mapping.affine(), b, self.sag);
        self.filled_shape(path);
    }

    /// An arc, a pie or a chord: the part of the ellipse in a box between two lines from its centre.
    pub(super) fn arc(&mut self, b: [P; 2], start: P, end: P, how: ArcEnd) {
        if self.canvas.full() {
            return;
        }
        let m = self.state.mapping.affine();
        let path = shapes::arc(&m, b, start, end, self.growing(&m), how, self.sag);
        if how == ArcEnd::Open {
            self.canvas.end_figure(false, self.state.ink);
            if let Some(path) = path {
                self.canvas.shape(path, false, self.state.ink);
            }
        } else {
            self.filled_shape(path);
        }
    }

    /// An arc that the pen draws from where it is, by a line to its start; the pen ends at its end.
    pub(super) fn arc_to(&mut self, b: [P; 2], start: P, end: P) {
        if self.canvas.full() {
            return;
        }
        let m = self.state.mapping.affine();
        if let Some(path) = shapes::arc(&m, b, start, end, self.growing(&m), ArcEnd::Open, self.sag) {
            let from = self.at;
            let mut pts = path.pts;
            if let Some(&first) = pts.first().filter(|_| path.closed) {
                pts.push(first);
            }
            self.at = pts.last().copied().unwrap_or(from);
            self.canvas.extend(from, pts);
        }
    }

    /// Whether the angle round an ellipse in the drawing's numbers grows along the arc: the device
    /// counts down, so the other way from the clock on it is the angle shrinking, unless the
    /// drawing is turned over on its way there. The job counts up: `m` always turns it over once.
    fn growing(&self, m: &Affine) -> bool {
        let turned_over_on_device = !mirrors(m);
        self.state.clockwise != turned_over_on_device
    }

    fn filled_shape(&mut self, path: Option<Path>) {
        self.canvas.end_figure(false, self.state.ink);
        if let Some(path) = path {
            self.canvas.shape(path, true, self.state.ink);
        }
    }

    pub(super) fn begin_path(&mut self) {
        self.canvas.begin_path(self.state.ink);
    }

    pub(super) fn end_path(&mut self) {
        self.canvas.end_path(self.state.ink);
    }

    pub(super) fn close_figure(&mut self) {
        self.canvas.close_figure(self.state.ink);
    }

    /// Draws the path gathered: its outline, or filled (the outline in the pen's colour when there
    /// is one, else in the brush's).
    pub(super) fn paint_path(&mut self, filled: bool) {
        self.canvas.paint_path(filled, self.state.ink);
    }

    pub(super) fn drop_path(&mut self) {
        self.canvas.drop_path();
    }
}
