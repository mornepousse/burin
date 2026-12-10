//! A guide: a straight line across the job to draw against.

use crate::geom::P;
use egui::Rect;
use serde::{Deserialize, Serialize};

/// A straight line across the job to draw against: up and down (`vertical`, at an X) or across
/// (at a Y), or turned by `turn` degrees about a point on it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Guide {
    pub vertical: bool,
    pub at: f64,
    /// Where along it the guide turns about (a Y for an upright guide, an X for one across).
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub pivot: f64,
    /// Degrees it is turned from upright, or from across, anticlockwise.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub turn: f64,
    /// A locked guide stays where it is: it can't be dragged.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
}

impl Guide {
    pub fn straight(vertical: bool, at: f64) -> Self {
        Guide { vertical, at, pivot: 0.0, turn: 0.0, locked: false }
    }

    /// A point it goes through.
    pub fn point(&self) -> P {
        if self.vertical {
            [self.at, self.pivot]
        } else {
            [self.pivot, self.at]
        }
    }

    /// Its direction, in degrees from the X axis.
    pub fn angle(&self) -> f64 {
        (if self.vertical { 90.0 } else { 0.0 }) + self.turn
    }

    /// Whether it runs straight up or straight across.
    pub fn is_straight(&self) -> bool {
        self.turn.abs() < crate::geom::SAME
    }

    pub(super) fn dir(&self) -> P {
        let a = self.angle().to_radians();
        [a.cos(), a.sin()]
    }

    /// How far `p` is from it.
    pub fn distance(&self, p: P) -> f64 {
        let (o, d) = (self.point(), self.dir());
        ((p[0] - o[0]) * d[1] - (p[1] - o[1]) * d[0]).abs()
    }

    /// The point on it nearest `p`.
    pub fn nearest(&self, p: P) -> P {
        let (o, d) = (self.point(), self.dir());
        let t = (p[0] - o[0]) * d[0] + (p[1] - o[1]) * d[1];
        [o[0] + d[0] * t, o[1] + d[1] * t]
    }

    /// Moves it so it goes through `p`, keeping its angle.
    pub fn through(&mut self, p: P) {
        if self.vertical {
            (self.at, self.pivot) = (p[0], if self.is_straight() { self.pivot } else { p[1] });
        } else {
            (self.at, self.pivot) = (p[1], if self.is_straight() { self.pivot } else { p[0] });
        }
    }

    /// Turns it to `degrees` from the X axis about the point it goes through. Upright and across
    /// become plain upright and across guides again.
    pub fn set_angle(&mut self, degrees: f64) {
        let p = self.point();
        let a = degrees.rem_euclid(180.0);
        if (a - 90.0).abs() < crate::geom::SAME {
            *self = Guide { vertical: true, at: p[0], pivot: p[1], turn: 0.0, locked: self.locked };
        } else if a < crate::geom::SAME || (a - 180.0).abs() < crate::geom::SAME {
            *self = Guide { vertical: false, at: p[1], pivot: p[0], turn: 0.0, locked: self.locked };
        } else {
            self.turn = a - if self.vertical { 90.0 } else { 0.0 };
        }
    }

    /// Where it crosses `rect` (a screen rectangle), given how the world maps to the screen.
    pub fn ends_in(&self, rect: Rect, to_screen: impl Fn(P) -> egui::Pos2) -> Option<[egui::Pos2; 2]> {
        let o = to_screen(self.point());
        let far = to_screen({
            let (p, d) = (self.point(), self.dir());
            [p[0] + d[0], p[1] + d[1]]
        });
        let d = far - o;
        if d.length() < 1e-9 {
            return None;
        }
        let d = d / d.length();
        let reach = rect.width() + rect.height() + (o - rect.center()).length();
        let (a, b) = (o - d * reach, o + d * reach);
        Some([a, b])
    }
}

fn is_nothing(v: &f64) -> bool {
    *v == 0.0
}
