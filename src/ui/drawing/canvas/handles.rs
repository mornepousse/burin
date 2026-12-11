//! The handles round the chosen shapes: for resizing, for turning, and the point they turn about.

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

impl App {
    /// The handles for resizing, each with the point that stays put: the corners, then the middles
    /// of the sides. Only once a click on the selection has asked for them.
    pub(crate) fn handle_rects(&self) -> Vec<(Pos2, P)> {
        self.handle_points().into_iter().map(|h| (self.to_screen(h.place) + h.out, h.anchor)).collect()
    }

    /// The box the handles are on: turned, when the chosen shapes are.
    pub(super) fn handle_box(&self) -> Option<TurnedBox> {
        if self.work.selection.handles_on.as_deref() != Some(self.work.selection.shapes.as_slice()) {
            return None;
        }
        self.turned_box()
    }

    /// The same handles in the drawing's own units.
    pub(super) fn handle_points(&self) -> Vec<BoxHandle> {
        let Some(b) = self.handle_box() else { return Vec::new() };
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

    /// The handles for turning, a little beyond the corners.
    pub(crate) fn rotate_handles(&self) -> Vec<Pos2> {
        let Some(b) = self.handle_box() else { return Vec::new() };
        let beyond = 17.0;
        let aways = [vec2(-beyond, beyond), vec2(beyond, beyond), vec2(beyond, -beyond), vec2(-beyond, -beyond)];
        b.corners().into_iter().zip(aways).map(|(corner, away)| self.to_screen(corner) + spun_out(away, b.angle)).collect()
    }

    /// What the selection turns about: the middle of what moves with it, unless it has been moved.
    pub(crate) fn rotation_centre(&self) -> Option<P> {
        if let Some(c) = self.work.selection.rotate_centres.get(&self.centre_key()) {
            return Some(*c);
        }
        let (lo, hi) = self.moving_bbox()?;
        Some([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0])
    }
}

/// A step on the screen, turned with the box it goes out from.
fn spun_out(out: Vec2, degrees: f64) -> Vec2 {
    let [x, y] = spun([out.x as f64, -out.y as f64], degrees);
    vec2(x as f32, -y as f32)
}
