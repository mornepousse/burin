//! A shape that was turned keeps the way it was turned: the box round it, its handles, and
//! resizing, mirroring and distorting it then follow it rather than the sheet.

use crate::geom::{self, P};
use crate::ui::app::{App, Prim, Vector};

/// The box round some shapes, turned the way they are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TurnedBox {
    /// In degrees.
    pub angle: f64,
    /// Its corners, as they'd be without the turn (`straight`).
    pub lo: P,
    pub hi: P,
}

impl TurnedBox {
    pub(super) fn is_turned(&self) -> bool {
        self.angle != 0.0
    }

    /// From the sheet to where the box is straight.
    fn straight(self, p: P) -> P {
        spun(p, -self.angle)
    }

    pub(super) fn on_sheet(self, p: P) -> P {
        spun(p, self.angle)
    }

    pub(super) fn middle(&self) -> P {
        [(self.lo[0] + self.hi[0]) / 2.0, (self.lo[1] + self.hi[1]) / 2.0]
    }

    /// Its corners on the sheet, from the bottom left one anticlockwise.
    pub(super) fn corners(&self) -> [P; 4] {
        let (lo, hi) = (self.lo, self.hi);
        [lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]].map(|p| self.on_sheet(p))
    }

    /// What moves a point of the sheet the way `f` does where the box is straight.
    pub(super) fn along(self, f: impl Fn(P) -> P) -> impl Fn(P) -> P {
        move |p| self.on_sheet(f(self.straight(p)))
    }
}

/// A turn, as the box sees it: a quarter turn changes nothing, so from -45 to 45 degrees.
pub(crate) fn squared(degrees: f64) -> f64 {
    if !degrees.is_finite() {
        return 0.0;
    }
    let t = degrees.rem_euclid(90.0);
    let t = if t > 45.0 { t - 90.0 } else { t };
    if t.abs() < geom::NEAR {
        0.0
    } else {
        t
    }
}

/// A point turned about 0,0.
pub(super) fn spun(p: P, degrees: f64) -> P {
    if degrees == 0.0 {
        return p;
    }
    let (s, k) = degrees.to_radians().sin_cos();
    [p[0] * k - p[1] * s, p[0] * s + p[1] * k]
}

/// The turn of a box once everything is moved by `f`: none when it no longer is a box.
fn carried(turn: f64, at: P, f: &impl Fn(P) -> P) -> f64 {
    let from = f(at);
    let goes = |degrees: f64| {
        let d = spun([1.0, 0.0], degrees);
        let to = f([at[0] + d[0], at[1] + d[1]]);
        [to[0] - from[0], to[1] - from[1]]
    };
    let (u, v) = (goes(turn), goes(turn + 90.0));
    let long = u[0].hypot(u[1]) * v[0].hypot(v[1]);
    if long > 0.0 && (u[0] * v[0] + u[1] * v[1]).abs() <= long * geom::NEAR {
        squared(u[1].atan2(u[0]).to_degrees())
    } else {
        0.0
    }
}

/// The turn these shapes share, if they do.
pub(crate) fn shared_turn<'a>(shapes: impl Iterator<Item = &'a Vector>) -> f64 {
    let mut turns = shapes.map(Vector::turned);
    let Some(first) = turns.next() else { return 0.0 };
    if turns.all(|t| squared(t - first) == 0.0) {
        first
    } else {
        0.0
    }
}

impl Vector {
    /// How far it's turned. A shape still as its kind is drawn (a rectangle, a text) stands straight.
    pub(super) fn turned(&self) -> f64 {
        if matches!(self.prim, Prim::Free | Prim::Bezier { .. } | Prim::Placed { .. }) {
            self.turn
        } else {
            0.0
        }
    }

    /// Follows its points, all about to be moved by `f`.
    pub(crate) fn carry_turn(&mut self, f: &impl Fn(P) -> P) {
        let turn = self.turned();
        if let Some(at) = self.paths.first().and_then(|p| p.pts.first()) {
            self.turn = carried(turn, *at, f);
        }
    }
}

impl App {
    /// The box round the chosen shapes: turned, when they all are the same way.
    pub(crate) fn turned_box(&self) -> Option<TurnedBox> {
        let angle = shared_turn(self.chosen_vectors());
        if angle == 0.0 {
            return self.selected_bbox().map(|(lo, hi)| TurnedBox { angle, lo, hi });
        }
        let mut b: Option<(P, P)> = None;
        for p in self.chosen_vectors().flat_map(|v| v.paths.iter()).flat_map(|p| p.pts.iter()) {
            let p = spun(*p, -angle);
            b = Some(b.map_or((p, p), |(l, h)| ([l[0].min(p[0]), l[1].min(p[1])], [h[0].max(p[0]), h[1].max(p[1])])));
        }
        b.map(|(lo, hi)| TurnedBox { angle, lo, hi })
    }

    /// The box of the chosen shapes, only when it's turned.
    pub(crate) fn box_turned(&self) -> Option<TurnedBox> {
        self.turned_box().filter(TurnedBox::is_turned)
    }

    /// The chosen shapes' box is straight on the sheet again; the shapes stay as they are.
    pub(crate) fn straighten_box(&mut self) {
        self.checkpoint();
        for v in self.doc.vectors.iter_mut().filter(|v| self.selected.contains(&v.id)) {
            v.turn = 0.0;
        }
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_follows_turns_mirrors_and_its_own_stretch() {
        let at = [3.0, 2.0];
        let close = |a: f64, b: f64| assert!((a - b).abs() < 1e-6, "{a} {b}");
        close(carried(0.0, at, &|p| spun(p, 30.0)), 30.0);
        close(carried(30.0, at, &|p| spun(p, 30.0)), -30.0);
        close(carried(30.0, at, &|p: P| [-p[0], p[1]]), -30.0);
        close(carried(30.0, at, &|p: P| spun([spun(p, -30.0)[0] * 2.0, spun(p, -30.0)[1]], 30.0)), 30.0);
        assert_eq!(carried(30.0, at, &|p: P| [p[0] * 2.0, p[1]]), 0.0, "slanted: no longer a box");
        assert_eq!(carried(0.0, at, &|p: P| [p[0] * 2.0, p[1]]), 0.0);
        assert_eq!(squared(90.0), 0.0);
        assert_eq!(squared(f64::NAN), 0.0);
    }
}
