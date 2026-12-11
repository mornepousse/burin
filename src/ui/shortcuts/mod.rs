//! Keyboard shortcuts: the keys checked every frame and what each one does.

use crate::ui::app::*;
use crate::ui::drawing::canvas::View2dState;
use crate::ui::keys::{Action, Keys};
use egui::Ui;

mod arrows;
mod editing_keys;
mod view_keys;

/// What a shortcut check needs: the context, the keys as the person set them, and an action
/// chosen in the command search (which counts as its key pressed).
struct KeyPress {
    ctx: egui::Context,
    keys: Keys,
    forced: Option<Action>,
}

impl KeyPress {
    fn fired(&self, action: Action) -> bool {
        self.forced == Some(action) || self.ctx.input(|i| self.keys.fired(action, i))
    }

    fn pressed(&self, key: egui::Key) -> bool {
        self.ctx.input(|i| i.key_pressed(key))
    }
}

impl View2dState {
    /// Whether a move, turn or scale is being dragged: the keys typed then are a value.
    fn dragging_a_value(&self) -> bool {
        matches!(
            self.drag,
            crate::ui::drawing::types::Drag::Move { .. }
                | crate::ui::drawing::types::Drag::Rotate { .. }
                | crate::ui::drawing::types::Drag::Scale { .. }
        )
    }
}

impl App {
    pub(super) fn keyboard(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        // Keys pressed while choosing them don't do anything else.
        if self.help.prefs.open {
            return;
        }
        self.nudge(&ctx);
        self.component_keys(&ctx);
        if self.model3d.sculpt.is_some() {
            // While sculpting, the numbers choose the tool.
            self.model3d.sculpt_keys(&ctx);
            return;
        }
        if self.machining.recalc.is_some() {
            return;
        }
        if ctx.egui_wants_keyboard_input() || self.layout.screen != Screen::Work {
            return;
        }
        // Keys typed while dragging are a value, not shortcuts.
        if self.drawing.view2d.dragging_a_value() {
            return;
        }
        if self.layout.drawing_here() && self.drawing.in_hand.line_tool_keys(&mut self.work, &mut self.drawing.view2d, &ctx) {
            return;
        }
        // An action chosen in the command search counts as its key pressed.
        let forced = self.help.palette.action.take();
        let k = KeyPress { keys: self.help.keys, forced, ctx };
        // The order below is the order the keys are tried in: an earlier one can use up a key.
        if self.layout.drawing_here() {
            editing_keys::group_keys(&mut self.work, &mut self.drawing.rules, &k);
            editing_keys::piece_keys(&mut self.work, &mut self.drawing.rules, &k);
            editing_keys::mirror_and_turn_keys(&self.drawing, &mut self.work, &k);
        }
        self.delete_keys(&k);
        if editing_keys::escape_and_enter_keys(&mut self.drawing, &mut self.work, &k) {
            return;
        }
        self.history_and_selection_keys(&k);
        self.file_keys(&k);
        self.clipboard.clipboard_keys(&mut self.work, &mut self.layout, &k);
        self.import_keys(&k);
        view_keys::view_keys(&mut self.layout, &k);
        self.repeat_draw_key(&k);
        self.side_and_zoom_keys(&k);
        self.layout.tab_keys(&mut self.drawing, &mut self.machining, &k);
        self.layout.panel_keys(&mut self.drawing, &mut self.machining, &k);
        if self.layout.drawing_here() {
            self.drawing.in_hand.tool_switch_keys(&mut self.work, self.layout.view3d, &k);
            self.form_keys(&k);
            self.draw_shape_keys(&k);
        }
    }
}
