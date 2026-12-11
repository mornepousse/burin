//! The 3D view's own controls, in its corner: the buttons for how it's seen, and a cube that
//! shows which way the job is turned and turns it.

use crate::i18n::tr;
use crate::ui::app::{View3d, WindowLayout};
use crate::ui::drawing::canvas::View2dState;
use crate::ui::icons::{self, Icon};
use crate::ui::model::view3d::Camera;
use crate::ui::theme;
use egui::{pos2, vec2, Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, Ui};

/// Half the side of the cube, in points.
const CUBE_HALF_SIDE: f32 = 21.0;

/// The sides of the cube that can show (the bottom never does), each with the name written on it.
const CUBE_SIDES: [Side; 5] = [
    ([0.0, 0.0, 1.0], "Top", 0.0, 0.0),
    ([0.0, -1.0, 0.0], "Front", 0.0, 90.0),
    ([1.0, 0.0, 0.0], "Right side", -90.0, 90.0),
    ([0.0, 1.0, 0.0], "Back", 180.0, 90.0),
    ([-1.0, 0.0, 0.0], "Left side", 90.0, 90.0),
];

/// The corners of the top, each with the turn that brings it to the front.
const TOP_CORNERS: [([f32; 3], f32); 4] =
    [([-1.0, -1.0, 1.0], 45.0), ([1.0, -1.0, 1.0], -45.0), ([1.0, 1.0, 1.0], -135.0), ([-1.0, 1.0, 1.0], 135.0)];

/// A side of the cube: the way it faces, and the turn and tilt (in degrees) that look straight at it.
type Side = ([f32; 3], &'static str, f32, f32);

/// What a click on the cube looks at.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Spot {
    Side(usize),
    Corner(usize),
}

/// The cube as the camera sees it.
struct Seen {
    cam: Camera,
    centre: Pos2,
}

impl Seen {
    /// Where a point of the cube is on the screen, and how near.
    fn place(&self, p: [f32; 3]) -> (Pos2, f32) {
        let (sin, cos) = self.cam.yaw.sin_cos();
        let (ts, tc) = self.cam.tilt.sin_cos();
        let (x, y) = (p[0] * cos - p[1] * sin, p[0] * sin + p[1] * cos);
        (pos2(self.centre.x + x * CUBE_HALF_SIDE, self.centre.y - (y * tc + p[2] * ts) * CUBE_HALF_SIDE), p[2] * tc - y * ts)
    }

    /// A side's four corners on the screen, when it can be seen.
    fn face(&self, n: [f32; 3]) -> Option<Vec<Pos2>> {
        if self.place(n).1 < 0.03 {
            return None;
        }
        let (u, v) = if n[2] != 0.0 { ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]) } else { ([-n[1], n[0], 0.0], [0.0, 0.0, 1.0]) };
        let at = |a: f32, b: f32| self.place([0, 1, 2].map(|k| n[k] + u[k] * a + v[k] * b)).0;
        Some(vec![at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)])
    }

    fn under(&self, p: Pos2) -> Option<Spot> {
        let corner = TOP_CORNERS.iter().position(|(c, _)| {
            let (at, near) = self.place(*c);
            near > 0.2 && (at - p).length() < 7.0
        });
        if let Some(k) = corner {
            return Some(Spot::Corner(k));
        }
        CUBE_SIDES.iter().position(|s| self.face(s.0).is_some_and(|f| inside(&f, p))).map(Spot::Side)
    }
}

impl View3d {
    /// The view's buttons and its cube, at the top right of the 3D view.
    pub(super) fn view_controls(&mut self, layout: &mut WindowLayout, ui: &mut Ui, rect: Rect) {
        let kept = layout.view_prefs();
        let choices = [
            (Icon::Pencil, tr("Show the drawing in the 3D view, and draw there"), layout.shown.drawing3d),
            (Icon::ViewFlat, tr("Without perspective"), layout.shown.flat),
        ];
        for (i, (icon, tip, on)) in choices.into_iter().enumerate() {
            let r = Rect::from_min_size(rect.right_top() + vec2(-193.0 + i as f32 * 27.0, 6.0), vec2(24.0, 24.0));
            let resp = ui.interact(r, ui.scope_id().with(("view3d-choice", i)), Sense::click()).on_hover_text(tip);
            if on {
                ui.painter().rect_filled(r, 6.0, theme::ACCENT_SOFT());
            }
            icons::paint(ui.painter(), r.shrink(1.0), icon, true);
            crate::ui::label_widget(&resp, tip);
            if resp.clicked() {
                let choice = if i == 0 { &mut layout.shown.drawing3d } else { &mut layout.shown.flat };
                *choice = !on;
            }
        }
        if layout.view_prefs() != kept {
            crate::ui::model::viewprefs::save(layout.view_prefs());
        }
        let buttons = [
            (Icon::ViewFit, tr("Fit view"), None),
            (Icon::ViewIso, tr("Angled view"), Some(Camera::iso())),
            (Icon::ViewZ, tr("View from above"), Some(Camera::look(0.0, 0.0))),
            (Icon::ViewX, tr("View along X"), Some(looking(layout, -90.0, 90.0))),
            (Icon::ViewY, tr("View along Y"), Some(looking(layout, 0.0, 90.0))),
        ];
        for (i, (icon, tip, cam)) in buttons.into_iter().enumerate() {
            let r = Rect::from_min_size(rect.right_top() + vec2(-133.0 + i as f32 * 25.0, 6.0), vec2(24.0, 24.0));
            let id = ui.scope_id().with(("view3d", i));
            let resp = ui.interact(r, id, Sense::click()).on_hover_text(tip);
            icons::paint(ui.painter(), r, icon, true);
            crate::ui::label_widget(&resp, tip);
            if resp.clicked() {
                match cam {
                    Some(c) => self.cam = c,
                    None => {
                        self.cam.zoom = 1.0;
                        self.cam.pan = egui::Vec2::ZERO;
                    }
                }
            }
        }
        if rect.height() > 220.0 {
            self.view_cube(layout, ui, pos2(rect.right() - 54.0, rect.top() + 84.0));
        }
    }

    fn view_cube(&mut self, layout: &WindowLayout, ui: &mut Ui, centre: Pos2) {
        let area = Rect::from_center_size(centre, vec2(84.0, 84.0));
        let resp = ui.interact(area, ui.scope_id().with("view-cube"), Sense::click_and_drag());
        crate::ui::label_widget(&resp, tr("View cube"));
        if resp.dragged() {
            self.turn_view(layout, resp.drag_delta() * 1.6);
        }
        let seen = Seen { cam: self.cam, centre };
        let under = resp.hover_pos().filter(|_| !resp.dragged()).and_then(|p| seen.under(p));
        let painter = ui.painter();
        for (k, (n, name, ..)) in CUBE_SIDES.iter().enumerate() {
            let Some(face) = seen.face(*n) else { continue };
            let near = seen.place(*n).1;
            let lit = under == Some(Spot::Side(k));
            let fill = if lit { theme::ACCENT } else { theme::BUTTON().lerp_to_gamma(Color32::from_gray(205), 0.25 + 0.45 * near) };
            let middle = seen.place(*n).0;
            painter.add(Shape::convex_polygon(face, fill, Stroke::new(1.0, theme::BACKDROP_TOP())));
            if near > 0.45 {
                let word = tr(name);
                // Off the middle of the cube, the side is narrower than it's long.
                let size = if word.chars().count() > 6 { 8.5 } else { 10.0 };
                painter.text(middle, Align2::CENTER_CENTER, word, FontId::proportional(size), Color32::from_gray(25));
            }
        }
        for (k, (c, _)) in TOP_CORNERS.iter().enumerate() {
            if under == Some(Spot::Corner(k)) {
                painter.circle_filled(seen.place(*c).0, 5.0, theme::ACCENT);
            }
        }
        if resp.clicked() {
            match resp.interact_pointer_pos().and_then(|p| seen.under(p)) {
                Some(Spot::Side(k)) => {
                    self.cam = Camera { zoom: self.cam.zoom, pan: self.cam.pan, ..looking(layout, CUBE_SIDES[k].2, CUBE_SIDES[k].3) }
                }
                Some(Spot::Corner(k)) => {
                    self.cam = Camera { zoom: self.cam.zoom, pan: self.cam.pan, ..Camera::look(TOP_CORNERS[k].1, 54.7356) }
                }
                None => {}
            }
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }

    /// Turns the 3D view as the pointer is dragged across it.
    pub(super) fn turn_view(&mut self, layout: &WindowLayout, by: egui::Vec2) {
        let most = if layout.shown.flat { 90f32 } else { 88f32 };
        self.cam.yaw -= by.x * 0.008;
        self.cam.tilt = (self.cam.tilt - by.y * 0.008).clamp(0.0, most.to_radians());
    }
}

impl WindowLayout {
    /// What the views show or leave out, all in one list; `rules` says whether the drawing's rules do.
    pub(crate) fn shown_menu(&mut self, ui: &mut Ui, view2d: &mut View2dState, rules: &mut bool) {
        let kept = self.view_prefs();
        let shown = &mut self.shown;
        let row = |ui: &mut Ui, icon: Icon, label: &str, on: &mut bool| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                icons::paint(ui.painter(), r, icon, *on);
                ui.checkbox(on, label);
            });
        };
        crate::ui::bold(ui, tr("Everywhere"));
        row(ui, Icon::ShowVectors, tr("Shapes"), &mut shown.vectors);
        row(ui, Icon::ShowPaths, tr("Toolpaths"), &mut shown.toolpaths);
        row(ui, Icon::Grid, tr("Grid"), &mut view2d.grid);
        row(ui, Icon::ReliefPicture, tr("Pictures"), &mut view2d.pictures_shown);
        row(ui, Icon::Move, tr("Guides"), &mut view2d.guides_shown);
        row(ui, Icon::Dimension, tr("Dimensions and rules"), rules);
        row(ui, Icon::SnapObjects, tr("Outlines of the 3D shapes"), &mut shown.model2d);
        ui.separator();
        crate::ui::bold(ui, tr("3D View"));
        row(ui, Icon::Pencil, tr("The drawing"), &mut shown.drawing3d);
        row(ui, Icon::ViewFit, tr("Edges of the material"), &mut shown.block);
        row(ui, Icon::ViewIso, tr("Zero of the job"), &mut shown.origin);
        row(ui, Icon::ZeroPlane, tr("Modeling plane"), &mut shown.modeling_plane);
        row(ui, Icon::Tools, tr("Tool"), &mut shown.tool);
        row(ui, Icon::Dome, tr("Shadows"), &mut shown.shadows);
        row(ui, Icon::ViewFlat, tr("Without perspective"), &mut shown.flat);
        row(ui, Icon::Pan, tr("What the mouse does"), &mut shown.live_help);
        if self.view_prefs() != kept {
            crate::ui::model::viewprefs::save(self.view_prefs());
        }
    }
}

/// Whether a point is inside a convex outline.
fn inside(outline: &[Pos2], p: Pos2) -> bool {
    let turn = |k: usize| {
        let (a, b) = (outline[k], outline[(k + 1) % outline.len()]);
        (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
    };
    let turns: Vec<f32> = (0..outline.len()).map(turn).collect();
    turns.iter().all(|t| *t >= 0.0) || turns.iter().all(|t| *t <= 0.0)
}

/// The view straight at a side. With perspective, a little from above: the top would not show.
fn looking(layout: &WindowLayout, yaw: f32, tilt: f32) -> Camera {
    Camera::look(yaw, if layout.shown.flat { tilt } else { tilt.min(85.0) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cube_shows_the_sides_turned_to_the_eye() {
        let centre = pos2(50.0, 50.0);
        let above = Seen { cam: Camera::look(0.0, 0.0), centre };
        assert_eq!(above.under(centre), Some(Spot::Side(0)), "the top, from above");
        let front = Seen { cam: Camera::look(0.0, 90.0), centre };
        assert_eq!(front.under(centre), Some(Spot::Side(1)));
        for (n, _, yaw, tilt) in CUBE_SIDES {
            let seen = Seen { cam: Camera::look(yaw, tilt), centre };
            assert!(seen.place(n).1 > 0.999, "looking straight at it: {n:?}");
        }
        for (c, yaw) in TOP_CORNERS {
            let seen = Seen { cam: Camera::look(yaw, 54.7356), centre };
            assert!((seen.place(c).0 - centre).length() < 0.1, "this corner is the nearest: {c:?}");
        }
        assert_eq!(above.under(pos2(5.0, 5.0)), None);
    }
}
