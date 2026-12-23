//! The pencil: draw a line by hand, as with a pen on paper. The line follows the pointer while the
//! button is held, shown smoothed as it will be kept, and is kept when the button is let go: smoothed
//! within the fidelity, sharp turns kept as corners. Ending near where it began (or holding Alt
//! when letting go) closes it; starting near an end of a selected open line carries that line on.
//! Its ends catch on points and lines, as the other drawing tools do.

use super::canvas::{Camera2d, PointerNow, View2dState};
use crate::bezier::Anchor;
use crate::geom::{Path, NEAR, P};
use crate::i18n::tr;
use crate::project::Prim;
use crate::ui::app::*;
use crate::ui::icons::Icon;
use crate::ui::theme::MUTED;
use egui::{vec2, Color32, Sense, Stroke, Ui};

/// Turns sharper than this (degrees) stay corners of the drawn line.
const PENCIL_CORNER: f64 = 70.0;

/// The longest the string the pen is pulled by can be set, in pixels on screen.
const LONGEST_STRING: f64 = 80.0;

/// The pencil: the line being drawn and how it is kept.
pub(crate) struct PencilState {
    /// The pencil: the line being drawn (world points), how closely the kept line follows the hand
    /// (in pixels), and how near (pixels) ends must be to close a line or carry one on.
    pub stroke: Vec<P>,
    pub fidelity: f64,
    close_px: f64,
    continue_px: f64,
    /// How far behind the hand the pen is pulled, as by a string (in pixels): a shaky hand then
    /// draws a steady line.
    pub string_px: f64,
}

impl Default for PencilState {
    fn default() -> Self {
        PencilState { stroke: Vec::new(), fidelity: 2.5, close_px: 12.0, continue_px: 12.0, string_px: 0.0 }
    }
}

impl PencilState {
    /// The stroke being drawn, as the curve it would be kept as: its anchors, and its line.
    fn pencil_fitted(&self, camera: &Camera2d) -> Option<(Vec<Anchor>, Path)> {
        if self.stroke.len() < 2 {
            return None;
        }
        let tol = (self.fidelity / camera.scale as f64).max(NEAR);
        let anchors = crate::bezier::fit(&self.stroke, false, tol, PENCIL_CORNER);
        let line = Path::open(crate::bezier::sample(&anchors, false));
        Some((anchors, line))
    }

    /// The selected open line with an end near `at`, and whether that end is its start.
    fn pencil_continues(&self, work: &Work, camera: &Camera2d, at: P) -> Option<(u64, usize, bool)> {
        let reach = self.continue_px / camera.scale as f64;
        let mut best: Option<(f64, u64, usize, bool)> = None;
        for v in work.chosen_vectors().filter(|v| work.doc.sight().can_pick(v)) {
            for (pi, p) in v.paths.iter().enumerate().filter(|(_, p)| !p.closed && p.pts.len() >= 2) {
                for (is_start, q) in [(true, p.pts[0]), (false, p.pts[p.pts.len() - 1])] {
                    let d = (q[0] - at[0]).hypot(q[1] - at[1]);
                    if d <= reach && best.is_none_or(|b| d < b.0) {
                        best = Some((d, v.id(), pi, is_start));
                    }
                }
            }
        }
        best.map(|(_, id, pi, s)| (id, pi, s))
    }

    pub(super) fn handle_pencil(&mut self, work: &mut Work, view2d: &View2dState, now: &PointerNow, alt: bool) {
        let down = now.response.is_pointer_button_down_on() && now.response.ctx.input(|i| i.pointer.primary_down());
        if down {
            let Some(p) = now.pointer else { return };
            let w = view2d.camera.to_world(p);
            if self.stroke.is_empty() {
                // It starts on a point or line it catches, else where the pen went down.
                let start = view2d.smart_snap(work, w).map_or(w, |h| h.at);
                self.stroke.push(start);
                return;
            }
            let last = self.stroke[self.stroke.len() - 1];
            let (far, string) = ((view2d.camera.to_screen(last) - p).length() as f64, self.string_px);
            if far >= string + 1.5 {
                // Pulled just near enough for the string to be straight.
                let k = 1.0 - string / far;
                self.stroke.push([last[0] + (w[0] - last[0]) * k, last[1] + (w[1] - last[1]) * k]);
            }
            now.response.ctx.request_repaint();
            return;
        }
        if !self.stroke.is_empty() {
            self.finish_pencil(work, view2d, alt);
        }
    }

    /// Keeps the line drawn.
    pub(in crate::ui) fn finish_pencil(&mut self, work: &mut Work, view2d: &View2dState, alt: bool) {
        let mut stroke = std::mem::take(&mut self.stroke);
        if stroke.len() < 2 {
            return;
        }
        // The end catches too.
        if let Some(end) = stroke.last_mut() {
            if let Some(hit) = view2d.smart_snap(work, *end) {
                *end = hit.at;
            }
        }
        let length: f64 = stroke.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum();
        if length * (view2d.camera.scale as f64) < 3.0 {
            return;
        }
        let close_reach = self.close_px / view2d.camera.scale as f64;
        let (start, end) = (stroke[0], stroke[stroke.len() - 1]);
        let ends_meet = (start[0] - end[0]).hypot(start[1] - end[1]) <= close_reach && length > close_reach * 4.0;
        let tol = (self.fidelity / view2d.camera.scale as f64).max(NEAR);
        let continues = self.pencil_continues(work, &view2d.camera, start);
        work.checkpoint();
        if let Some(line) = continues {
            // Carried on from the selected line's end: the old line as it was, then the new part.
            let added = crate::bezier::fit(&stroke, false, tol, PENCIL_CORNER);
            carry_line_on(work, line, added, close_reach, alt);
            return;
        }
        let closed = alt || ends_meet;
        if closed && ends_meet {
            // Shut exactly where it began.
            // A stroke kept this far has two points or more.
            if let Some(last) = stroke.last_mut() {
                *last = start;
            }
            stroke.pop();
        }
        let anchors = crate::bezier::fit(&stroke, closed, tol, PENCIL_CORNER);
        let prim = Prim::Bezier { closed: closed && anchors.len() >= 2, anchors };
        let id = work.doc.add_vector(prim.paths(), prim);
        work.selection.shapes = vec![id];
        work.notices.status = if closed { tr("Closed shape drawn.").into() } else { tr("Line drawn.").into() };
    }
}

/// Carries the selected line on from its end with the part just drawn, and closes it when asked
/// or when its ends meet.
fn carry_line_on(work: &mut Work, (id, pi, from_start): (u64, usize, bool), added: Vec<Anchor>, close_reach: f64, alt: bool) {
    if let Some(v) = work.doc.vectors.iter_mut().find(|v| v.id() == id) {
        match v.curve_mut() {
            Some((anchors, closed)) if pi == 0 && !*closed => {
                if from_start {
                    anchors.reverse();
                    for a in anchors.iter_mut() {
                        std::mem::swap(&mut a.back, &mut a.on);
                    }
                }
                // The joint is a corner: the new part may leave in any direction.
                if let (Some(last), Some(first)) = (anchors.last_mut(), added.first()) {
                    last.on = first.on;
                    last.smooth = false;
                }
                anchors.extend(added.into_iter().skip(1));
                let (s, e) = (anchors[0].at, anchors[anchors.len() - 1].at);
                if alt || ((s[0] - e[0]).hypot(s[1] - e[1]) <= close_reach && anchors.len() > 2) {
                    // The line carried on has anchors, read just above.
                    if let Some(last) = anchors.pop() {
                        anchors[0].back = last.back;
                    }
                    *closed = true;
                }
                v.paths = v.prim().paths();
            }
            _ => {
                let line = crate::bezier::sample(&added, false);
                let old = &mut v.paths[pi];
                if from_start {
                    old.pts.reverse();
                }
                old.pts.extend(line.into_iter().skip(1));
                let (s, e) = (old.pts[0], old.pts[old.pts.len() - 1]);
                if alt || ((s[0] - e[0]).hypot(s[1] - e[1]) <= close_reach && old.pts.len() > 3) {
                    old.pts.pop();
                    old.closed = true;
                }
                v.forget_drawn_as();
            }
        }
    }
    work.selection.shapes = vec![id];
    work.notices.status = tr("Line carried on.").into();
}

/// The line being drawn, smoothed; and where it began, ringed when letting go there would close it.
pub(super) fn paint_pencil(board: &DrawingBoard, work: &Work, painter: &egui::Painter) {
    if board.in_hand.tool != Tool2::Pencil {
        return;
    }
    let accent = crate::ui::theme::ACCENT;
    if let Some((anchors, path)) = board.pencil.pencil_fitted(&board.view2d.camera) {
        let pts: Vec<egui::Pos2> = path.pts.iter().map(|q| board.view2d.camera.to_screen(*q)).collect();
        painter.add(egui::Shape::line(pts, Stroke::new(2.0, accent)));
        // The string, from the pen to the hand.
        if let (Some(pen), Some(hand)) = (board.pencil.stroke.last(), board.view2d.cursor.filter(|_| board.pencil.string_px > 0.0)) {
            let (pen, hand) = (board.view2d.camera.to_screen(*pen), board.view2d.camera.to_screen(hand));
            painter.line_segment([pen, hand], Stroke::new(1.0, accent.gamma_multiply(0.5)));
            painter.circle_filled(pen, 3.0, accent);
        }
        // Its anchors as they will be.
        for a in &anchors {
            let at = board.view2d.camera.to_screen(a.at);
            painter.rect_filled(egui::Rect::from_center_size(at, vec2(5.0, 5.0)), 0.0, Color32::WHITE);
            painter.rect_stroke(egui::Rect::from_center_size(at, vec2(5.0, 5.0)), 0.0, Stroke::new(1.0, accent), egui::StrokeKind::Middle);
        }
        let (start, end) = (board.pencil.stroke[0], board.pencil.stroke[board.pencil.stroke.len() - 1]);
        let close_reach = board.pencil.close_px / board.view2d.camera.scale as f64;
        if (start[0] - end[0]).hypot(start[1] - end[1]) <= close_reach && board.pencil.stroke.len() > 8 {
            painter.circle_stroke(board.view2d.camera.to_screen(start), board.pencil.close_px as f32, Stroke::new(1.5, accent));
        }
    } else if let Some(w) = board.view2d.cursor {
        // Before drawing: a small pen point, and a ring on a selected line's end it would carry on.
        let at = board.view2d.camera.to_screen(w);
        painter.circle_filled(at, 2.0, accent);
        if let Some((id, pi, from_start)) = board.pencil.pencil_continues(work, &board.view2d.camera, w) {
            if let Some(p) = work.doc.vectors.iter().find(|v| v.id() == id).and_then(|v| v.paths.get(pi)) {
                let end = if from_start { p.pts[0] } else { p.pts[p.pts.len() - 1] };
                painter.circle_stroke(board.view2d.camera.to_screen(end), 7.0, Stroke::new(1.5, Color32::from_rgb(40, 150, 90)));
            }
        }
    }
}

/// How faded the pictures on the sheet are, to draw over them.
fn fade_pictures(work: &mut Work, ui: &mut Ui) {
    let Some(mut fade) = work.doc.bitmaps.iter().find(|b| b.visible).map(|b| b.fade) else { return };
    ui.add_space(4.0);
    ui.label(egui::RichText::new(tr("Pictures on the sheet")).strong());
    ui.horizontal(|ui| {
        ui.label(tr("Bright"));
        if ui.add(egui::Slider::new(&mut fade, 0.0..=1.0).show_value(false)).changed() {
            for b in work.doc.bitmaps.iter_mut().filter(|b| b.visible) {
                b.fade = fade;
            }
            work.dirty = true;
        }
        ui.label(tr("Faded"));
    });
}

pub(in crate::ui) fn pencil_panel(board: &mut DrawingBoard, work: &mut Work, ui: &mut Ui) {
    let closing = crate::ui::head_with_close(ui, |ui| {
        let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
        crate::ui::icons::paint(ui.painter(), r, Icon::Pencil, true);
        crate::ui::bold_sized(ui, tr("Pencil"), 15.0, crate::ui::theme::TEXT());
    });
    ui.label(
        egui::RichText::new(tr("Hold the button down and draw. The line is smoothed when you let go; sharp turns stay corners."))
            .color(MUTED()),
    );
    ui.add_space(4.0);
    ui.label(egui::RichText::new(tr("Fidelity")).strong());
    ui.horizontal(|ui| {
        ui.label(tr("Accurate"));
        ui.add(egui::Slider::new(&mut board.pencil.fidelity, 0.5..=10.0).show_value(false));
        ui.label(tr("Smoother"));
    });
    ui.add_space(4.0);
    ui.label(egui::RichText::new(tr("Steady hand")).strong())
        .on_hover_text(tr("The pen follows the pointer at the end of a string: the longer it is, the steadier the line."));
    ui.horizontal(|ui| {
        ui.label(tr("Off"));
        ui.add(egui::Slider::new(&mut board.pencil.string_px, 0.0..=LONGEST_STRING).show_value(false));
        ui.label(tr("Steadier"));
    });
    fade_pictures(work, ui);
    ui.add_space(4.0);
    // Each distance on the line of its wording, the two boxes one under the other.
    ui.label(egui::RichText::new(tr("Near the ends")).strong())
        .on_hover_text(tr("Within so many pixels of an end, the line closes, or the selected line carries on."));
    if crate::ui::labelled(ui, tr("Close the line"), crate::ui::theme::LABEL_AUTO, &mut board.pencil.close_px, 40.0, tr("pixels")) {
        board.pencil.close_px = board.pencil.close_px.clamp(0.0, 60.0);
    }
    if crate::ui::labelled(ui, tr("Carry the line on"), crate::ui::theme::LABEL_AUTO, &mut board.pencil.continue_px, 40.0, tr("pixels")) {
        board.pencil.continue_px = board.pencil.continue_px.clamp(0.0, 60.0);
    }
    ui.add_space(4.0);
    ui.label(
        egui::RichText::new(tr(
            "Alt when letting go closes the line. Start on the end of a selected open line to carry it on. Escape leaves the pencil.",
        ))
        .size(12.0)
        .color(MUTED()),
    );
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.add_space((ui.available_width() - 80.0).max(0.0));
        if crate::ui::wide(ui, tr("Close"), 74.0).clicked() || closing {
            board.pencil.stroke.clear();
            board.in_hand.tool = Tool2::Select;
        }
    });
}
