//! Where a metafile's lines end up, in the job's units: drawn at once with the pen or brush in
//! force, or gathered into a path that is drawn when the file says so.

use super::types::Ink;
use crate::import::Budget;
use crate::import::{LeftOut, LeftOuts};
use burin_geometry::geom::{Path, P, SAME};

/// The points made from one file, gathered or drawn: beyond, it is damaged or made to fill
/// the memory.
#[cfg(not(test))]
const POINT_BUDGET: usize = 20_000_000;
/// Smaller in tests, so a hostile file reaches it quickly.
#[cfg(test)]
const POINT_BUDGET: usize = 1_000_000;

/// The lines drawn, each with its colour, and the figure and path in hand.
#[derive(Debug)]
pub(super) struct Canvas {
    /// The figure being drawn from one point to the next.
    figure: Vec<P>,
    /// The path being gathered, between its start and its end.
    gathering: Option<Vec<Path>>,
    /// The path gathered, waiting to be drawn.
    gathered: Vec<Path>,
    /// The lines drawn, each with its colour.
    lines: Vec<(usize, Path)>,
    /// The points that may still be made, counted as they come into the figure, the path being
    /// gathered or the lines: a path gathered and never drawn counts too.
    budget: Budget,
    /// The figure in hand lost points to the budget: it is left out whole.
    figure_cut: bool,
    left_out: LeftOuts,
}

impl Default for Canvas {
    fn default() -> Self {
        Canvas {
            figure: Vec::new(),
            gathering: None,
            gathered: Vec::new(),
            lines: Vec::new(),
            budget: Budget::of_points(POINT_BUDGET),
            figure_cut: false,
            left_out: LeftOuts::default(),
        }
    }
}

impl Canvas {
    /// No more points can be made: what is still to come is left out without being worked out.
    pub(super) fn full(&mut self) -> bool {
        if self.budget.is_used_up() {
            self.left_out.add(LeftOut::TooMany);
        }
        self.budget.is_used_up()
    }

    pub(super) fn leave_out(&mut self, kind: LeftOut) {
        self.left_out.add(kind);
    }

    /// The lines drawn, each with its colour, and what was left out.
    pub(super) fn finish(mut self, ink: Ink) -> (Vec<(usize, Path)>, LeftOuts) {
        self.end_figure(false, ink);
        (self.lines, self.left_out)
    }

    /// How many more points may be made.
    pub(super) fn room_left(&self) -> usize {
        self.budget.points_left()
    }

    /// The figure in hand couldn't be made whole: it is left out when it ends.
    pub(super) fn cut_figure(&mut self) {
        self.figure_cut = true;
    }

    /// Goes on with the figure in hand to these points, starting it at `from`.
    pub(super) fn extend(&mut self, from: P, pts: impl IntoIterator<Item = P>) {
        if self.figure.is_empty() {
            self.keep_in_figure(from);
        }
        for p in pts {
            if self.figure.last() != Some(&p) {
                self.keep_in_figure(p);
            }
        }
    }

    fn keep_in_figure(&mut self, p: P) {
        if self.budget.take_points(1) {
            self.figure.push(p);
        } else {
            self.figure_cut = true;
        }
    }

    /// Ends the figure in hand: into the path being gathered, or drawn with the pen. One whose ends
    /// meet is closed.
    pub(super) fn end_figure(&mut self, closed: bool, ink: Ink) {
        let pts = std::mem::take(&mut self.figure);
        if std::mem::take(&mut self.figure_cut) {
            self.left_out.add(LeftOut::TooMany);
            return;
        }
        if pts.len() < 2 {
            return;
        }
        let path = closed_if_ends_meet(pts, closed);
        self.keep(path, false, ink);
    }

    /// A shape of its own: into the path being gathered, or drawn, filled or not; left out when
    /// its points are past the budget.
    pub(super) fn shape(&mut self, path: Path, filled: bool, ink: Ink) {
        if !self.budget.take_points(path.pts.len()) {
            self.left_out.add(LeftOut::TooMany);
            return;
        }
        self.keep(path, filled, ink);
    }

    /// A shape whose points are counted: into the path being gathered, or drawn.
    fn keep(&mut self, path: Path, filled: bool, ink: Ink) {
        match &mut self.gathering {
            Some(figures) => figures.push(path),
            None => self.draw(path, filled, ink),
        }
    }

    /// Starts gathering a path, the one before forgotten.
    pub(super) fn begin_path(&mut self, ink: Ink) {
        self.end_figure(false, ink);
        self.gathered.clear();
        self.gathering = Some(Vec::new());
    }

    /// Ends the path being gathered: it waits to be drawn.
    pub(super) fn end_path(&mut self, ink: Ink) {
        self.end_figure(false, ink);
        if let Some(figures) = self.gathering.take() {
            self.gathered = figures;
        }
    }

    /// Closes the figure in hand of the path being gathered.
    pub(super) fn close_figure(&mut self, ink: Ink) {
        if self.gathering.is_some() {
            self.end_figure(true, ink);
        }
    }

    /// Draws the path gathered, its figures closed when it is filled.
    pub(super) fn paint_path(&mut self, filled: bool, ink: Ink) {
        for mut path in std::mem::take(&mut self.gathered) {
            path.closed |= filled && path.pts.len() > 2;
            self.draw(path, filled, ink);
        }
    }

    /// Forgets the path gathered or being gathered: it only clips, or is given up.
    pub(super) fn drop_path(&mut self) {
        self.figure.clear();
        self.figure_cut = false;
        self.gathering = None;
        self.gathered.clear();
    }

    /// Keeps a line in the colour of the pen, or of the brush when a filled shape has no pen. One
    /// that draws nothing is left out as hidden.
    fn draw(&mut self, path: Path, filled: bool, ink: Ink) {
        let colour = if filled { ink.pen.or(ink.brush) } else { ink.pen };
        let Some(colour) = colour else {
            self.left_out.add(LeftOut::Hidden);
            return;
        };
        if path.pts.len() < 2 {
            return;
        }
        self.lines.push(((colour & 0x00FF_FFFF) as usize, path));
    }
}

/// A figure, closed when asked or when its ends meet, its last point then dropped.
fn closed_if_ends_meet(mut pts: Vec<P>, closed: bool) -> Path {
    let (first, last) = (pts[0], pts[pts.len() - 1]);
    let meet = pts.len() > 2 && (first[0] - last[0]).hypot(first[1] - last[1]) < SAME;
    if meet {
        pts.pop();
    }
    Path { pts, closed: closed || meet }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLACK: Ink = Ink { pen: Some(0), brush: None };

    #[test]
    fn a_path_is_drawn_only_when_the_file_says_so() {
        let mut c = Canvas::default();
        c.begin_path(BLACK);
        c.extend([0.0, 0.0], [[1.0, 0.0], [1.0, 1.0]]);
        c.close_figure(BLACK);
        c.end_path(BLACK);
        assert!(c.lines.is_empty());
        c.paint_path(false, BLACK);
        let (lines, _) = c.finish(BLACK);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].1.closed);
    }

    #[test]
    fn what_has_no_pen_and_no_brush_is_hidden() {
        let mut c = Canvas::default();
        c.shape(Path::closed(vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]), true, Ink { pen: None, brush: None });
        c.shape(Path::closed(vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]), true, Ink { pen: None, brush: Some(0x0000FF) });
        let (lines, left_out) = c.finish(BLACK);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].0, 0xFF);
        assert_eq!(left_out.of(LeftOut::Hidden), 1);
    }
}
