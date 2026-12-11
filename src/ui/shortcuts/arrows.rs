//! The arrow keys: moving the selection, and going through the list of components.

use super::*;
use crate::cam::toolpath;
use crate::project::Units;
use crate::ui::drawing::nodes;
use crate::ui::drawing::nodes::picks;
use egui::Key;

/// The arrow keys, and the way each one moves the selection: across, then up.
const ARROWS: [(Key, f64, f64); 4] =
    [(Key::ArrowLeft, -1.0, 0.0), (Key::ArrowRight, 1.0, 0.0), (Key::ArrowDown, 0.0, -1.0), (Key::ArrowUp, 0.0, 1.0)];

impl App {
    /// The component list takes the keys when a component is chosen and no shape is, standing in for
    /// a tree having the focus.
    pub(super) fn component_list_in_use(&self) -> bool {
        self.layout.left_tab == LeftTab::Modeling
            && self.work.selection.shapes.is_empty()
            && self.work.selection.component.is_some_and(|i| i < self.work.doc.components.len())
    }

    /// Up and Down choose the component above or below the chosen one, and stop at the ends,
    /// with one component chosen.
    pub(super) fn component_keys(&mut self, ctx: &egui::Context) {
        if !self.component_list_in_use()
            || self.machining.recalc.is_some()
            || ctx.egui_wants_keyboard_input()
            || self.layout.screen != Screen::Work
        {
            return;
        }
        let step = ctx.input(|i| i.key_pressed(egui::Key::ArrowDown) as i32 - i.key_pressed(egui::Key::ArrowUp) as i32);
        if let Some(i) = self.work.selection.component.filter(|_| step != 0) {
            // In the order of the list: level after level.
            let mut order: Vec<usize> = (0..self.work.doc.components.len()).collect();
            order.sort_by_key(|i| crate::model3d::levels::level_of(&self.work.doc.components[*i], &self.work.doc.levels));
            let to = order.iter().position(|o| *o == i).and_then(|at| at.checked_add_signed(step as isize));
            if let Some(j) = to.and_then(|at| order.get(at)) {
                self.work.selection.component = Some(*j);
            }
        }
    }

    /// The arrow keys move the selection: Shift ten times as far, Ctrl a hundred, Alt a tenth,
    /// and Ctrl with Shift a fixed distance.
    pub(super) fn nudge(&mut self, ctx: &egui::Context) {
        if self.drawing.nudging && !ctx.input(|i| ARROWS.iter().any(|(k, ..)| i.key_down(*k))) {
            self.drawing.nudging = false;
            ctx.request_repaint();
        }
        if self.work.selection.shapes.is_empty()
            || !self.layout.drawing_here()
            || self.machining.recalc.is_some()
            || ctx.egui_wants_keyboard_input()
        {
            return;
        }
        // While a line is drawn the arrows are the line's.
        if self.drawing.line_points().is_some_and(|p| !p.is_empty()) {
            return;
        }
        let (dx, dy) = arrows_pressed(ctx);
        if dx == 0.0 && dy == 0.0 {
            return;
        }
        let step = self.nudge_step(ctx);
        // With the node tool and points picked, the points move rather than the shape.
        if self.drawing.tool == Tool2::Nodes && !picks::live_picked_nodes(&self.work).is_empty() {
            self.nudge_points(ctx, dx, dy, step);
            return;
        }
        if !self.drawing.nudging {
            self.work.checkpoint();
            self.drawing.nudging = true;
        }
        self.work.translate_selected(dx * step, dy * step);
        // A key let go within this same frame wouldn't bring another one, and the move would never end.
        ctx.request_repaint();
        self.work.notices.status = tf!(
            "Moved the selection by {} {}. Shift: x10, Ctrl: x100, Alt: x0.1, Ctrl+Shift: fixed.",
            toolpath::trim(step),
            self.work.doc.job.unit()
        );
    }

    /// How far one press of an arrow moves, with the keys held beside it, in the job's unit.
    fn nudge_step(&self, ctx: &egui::Context) -> f64 {
        let (cmd, shift, alt) = ctx.input(|i| (i.modifiers.command, i.modifiers.shift, i.modifiers.alt));
        let times = if cmd {
            100.0
        } else if shift {
            10.0
        } else if alt {
            0.1
        } else {
            1.0
        };
        let metric = self.work.doc.job.units == Units::Mm;
        match (cmd && shift, metric) {
            (true, true) => 0.1,
            (true, false) => 0.125,
            (false, true) => times,
            (false, false) => 0.05 * times,
        }
    }

    /// The arrows move the points picked with the node tool, rather than their shapes.
    fn nudge_points(&mut self, ctx: &egui::Context, dx: f64, dy: f64, step: f64) {
        let keep = self.drawing.nudging;
        if keep {
            // One step to undo for the whole run of key presses.
            picks::move_picked_nodes(&mut self.work, [dx * step, dy * step]);
        } else {
            nodes::nudge_picked_nodes(&mut self.work, [dx * step, dy * step]);
            self.drawing.nudging = true;
        }
        ctx.request_repaint();
        self.work.notices.status = tf!("Moved the picked points by {} {}.", toolpath::trim(step), self.work.doc.job.unit());
    }
}

/// How far the arrows pressed in this frame ask to move, in steps: across and up.
fn arrows_pressed(ctx: &egui::Context) -> (f64, f64) {
    let (mut dx, mut dy) = (0.0, 0.0);
    ctx.input(|i| {
        for (k, x, y) in ARROWS {
            if i.key_pressed(k) {
                dx += x;
                dy += y;
            }
        }
    });
    (dx, dy)
}
