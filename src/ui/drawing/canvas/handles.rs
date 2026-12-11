//! The handles round the chosen shapes: for resizing, for turning, and the point they turn about.

use super::View2dState;
use crate::geom::P;
use crate::project::{spun, TurnedBox};
use crate::ui::app::App;
use egui::{vec2, Pos2, Vec2};

/// How far out from the selection's box its resizing handles are drawn, in pixels on screen.
const HANDLE_GAP: f32 = 8.0;

/// How far each resizing handle sits out from the selection's box on screen, in the order of
/// `handle_points` (the sheet's Y goes up, the screen's down).
const HANDLE_OUT: [Vec2; 8] = [
    Vec2::new(-HANDLE_GAP, HANDLE_GAP),
    Vec2::new(HANDLE_GAP, HANDLE_GAP),
    Vec2::new(HANDLE_GAP, -HANDLE_GAP),
    Vec2::new(-HANDLE_GAP, -HANDLE_GAP),
    Vec2::new(0.0, HANDLE_GAP),
    Vec2::new(HANDLE_GAP, 0.0),
    Vec2::new(0.0, -HANDLE_GAP),
    Vec2::new(-HANDLE_GAP, 0.0),
];

/// A handle of the chosen shapes' box.
#[derive(Clone, Copy)]
pub(super) struct BoxHandle {
    /// Its place and the point that stays put, as if the box stood straight.
    pub(super) start: P,
    pub(super) anchor: P,
    /// Its place on the sheet, and how far out from there it's drawn.
    pub(super) place: P,
    pub(super) out: Vec2,
}

impl View2dState {
    /// The handles for resizing, round the chosen shapes' box `frame` (see `handle_box`), each with the
    /// point that stays put: the corners, then the middles of the sides.
    pub(crate) fn handle_rects(&self, frame: Option<TurnedBox>) -> Vec<(Pos2, P)> {
        handle_points(frame).into_iter().map(|h| (self.to_screen(h.place) + h.out, h.anchor)).collect()
    }

    /// The handles for turning, a little beyond the corners.
    pub(crate) fn rotate_handles(&self, frame: Option<TurnedBox>) -> Vec<Pos2> {
        let Some(b) = frame else { return Vec::new() };
        let beyond = 17.0;
        let aways = [vec2(-beyond, beyond), vec2(beyond, beyond), vec2(beyond, -beyond), vec2(-beyond, -beyond)];
        b.corners().into_iter().zip(aways).map(|(corner, away)| self.to_screen(corner) + spun_out(away, b.angle)).collect()
    }
}

impl App {
    /// The box the handles are on: turned, when the chosen shapes are. Only once a click on the selection has
    /// asked for them.
    pub(in crate::ui) fn handle_box(&self) -> Option<TurnedBox> {
        if self.work.selection.handles_on.as_deref() != Some(self.work.selection.shapes.as_slice()) {
            return None;
        }
        self.turned_box()
    }
}

/// The same handles in the drawing's own units.
pub(super) fn handle_points(frame: Option<TurnedBox>) -> Vec<BoxHandle> {
    let Some(b) = frame else { return Vec::new() };
    let (lo, hi) = (b.lo, b.hi);
    let [mx, my] = b.middle();
    let ends = [
        ([lo[0], lo[1]], [hi[0], hi[1]]),
        ([hi[0], lo[1]], [lo[0], hi[1]]),
        ([hi[0], hi[1]], [lo[0], lo[1]]),
        ([lo[0], hi[1]], [hi[0], lo[1]]),
        ([mx, lo[1]], [mx, hi[1]]),
        ([hi[0], my], [lo[0], my]),
        ([mx, hi[1]], [mx, lo[1]]),
        ([lo[0], my], [hi[0], my]),
    ];
    let seen = |(i, (start, anchor)): (usize, (P, P))| BoxHandle {
        start,
        anchor,
        place: b.on_sheet(start),
        out: spun_out(HANDLE_OUT[i], b.angle),
    };
    ends.into_iter().enumerate().map(seen).collect()
}

/// A step on the screen, turned with the box it goes out from.
fn spun_out(out: Vec2, degrees: f64) -> Vec2 {
    let [x, y] = spun([out.x as f64, -out.y as f64], degrees);
    vec2(x as f32, -y as f32)
}
