//! The arrow keys: moving the selection, and going through the list of components.

use super::*;
use crate::cam::toolpath;
use egui::Key;

/// The arrow keys, and the way each one moves the selection: across, then up.
const ARROWS: [(Key, f64, f64); 4] =
    [(Key::ArrowLeft, -1.0, 0.0), (Key::ArrowRight, 1.0, 0.0), (Key::ArrowDown, 0.0, -1.0), (Key::ArrowUp, 0.0, 1.0)];

impl App {
    /// The component list takes the keys when a component is chosen and no shape is, standing in for
    /// a tree having the focus.
    pub(super) fn component_list_in_use(&self) -> bool {
        self.left_tab == LeftTab::Modeling && self.selected.is_empty() && self.selected_comp.is_some_and(|i| i < self.doc.components.len())
    }

    /// Up and Down choose the component above or below the chosen one, and stop at the ends,
    /// with one component chosen.
    pub(super) fn component_keys(&mut self, ctx: &egui::Context) {
        if !self.component_list_in_use() || self.recalc.is_some() || ctx.egui_wants_keyboard_input() || self.screen != Screen::Work {
            return;
        }
        let step = ctx.input(|i| i.key_pressed(egui::Key::ArrowDown) as i32 - i.key_pressed(egui::Key::ArrowUp) as i32);
        if let Some(i) = self.selected_comp.filter(|_| step != 0) {
            // In the order of the list: level after level.
            let mut order: Vec<usize> = (0..self.doc.components.len()).collect();
            order.sort_by_key(|i| crate::model3d::levels::level_of(&self.doc.components[*i], &self.doc.levels));
            let to = order.iter().position(|o| *o == i).and_then(|at| at.checked_add_signed(step as isize));
            if let Some(j) = to.and_then(|at| order.get(at)) {
                self.selected_comp = Some(*j);
            }
        }
    }

    /// The arrow keys move the selection: Shift ten times as far, Ctrl a hundred, Alt a tenth,
    /// and Ctrl with Shift a fixed distance.
    pub(super) fn nudge(&mut self, ctx: &egui::Context) {
        if self.nudging && !ctx.input(|i| ARROWS.iter().any(|(k, ..)| i.key_down(*k))) {
            self.nudging = false;
            ctx.request_repaint();
        }
        if self.selected.is_empty() || !self.drawing_here() || self.recalc.is_some() || ctx.egui_wants_keyboard_input() {
            return;
        }
        // While a line is drawn the arrows are the line's.
        if self.line_points().is_some_and(|p| !p.is_empty()) {
            return;
        }
        let (dx, dy) = arrows_pressed(ctx);
        if dx == 0.0 && dy == 0.0 {
            return;
        }
        let step = self.nudge_step(ctx);
        // With the node tool and points picked, the points move rather than the shape.
        if self.tool == Tool2::Nodes && !self.live_picked_nodes().is_empty() {
            self.nudge_points(ctx, dx, dy, step);
            return;
        }
        if !self.nudging {
            self.checkpoint();
            self.nudging = true;
        }
        self.translate_selected(dx * step, dy * step);
        // A key let go within this same frame wouldn't bring another one, and the move would never end.
        ctx.request_repaint();
        self.status = tf!(
            "Moved the selection by {} {}. Shift: x10, Ctrl: x100, Alt: x0.1, Ctrl+Shift: fixed.",
            toolpath::trim(step),
            self.doc.job.unit()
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
        let metric = self.doc.job.units == Units::Mm;
        match (cmd && shift, metric) {
            (true, true) => 0.1,
            (true, false) => 0.125,
            (false, true) => times,
            (false, false) => 0.05 * times,
        }
    }

    /// The arrows move the points picked with the node tool, rather than their shapes.
    fn nudge_points(&mut self, ctx: &egui::Context, dx: f64, dy: f64, step: f64) {
        let keep = self.nudging;
        if keep {
            // One step to undo for the whole run of key presses.
            let picked = self.live_picked_nodes();
            for v in self.doc.vectors.iter_mut() {
                let mine: Vec<usize> = picked.iter().filter(|n| n.0 == v.id).map(|n| n.1).collect();
                if let Prim::Bezier { anchors, closed } = &mut v.prim {
                    for k in mine {
                        let a = anchors[k];
                        crate::bezier::drag(&mut anchors[k], 0, [a.at[0] + dx * step, a.at[1] + dy * step], false);
                    }
                    crate::bezier::refresh_smart(anchors, *closed);
                    v.paths = v.prim.paths();
                }
            }
        } else {
            self.nudge_picked_nodes([dx * step, dy * step]);
            self.nudging = true;
        }
        ctx.request_repaint();
        self.status = tf!("Moved the picked points by {} {}.", toolpath::trim(step), self.doc.job.unit());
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
