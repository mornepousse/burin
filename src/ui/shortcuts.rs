//! Keyboard shortcuts: the keys checked every frame and what each one does.

use crate::cam::toolpath;
use crate::ui::app::*;
use crate::ui::keys::Action;
use egui::Ui;

impl App {
    /// The component list takes the keys when a component is chosen and no shape is, standing in for
    /// a tree having the focus.
    pub(crate) fn component_list_in_use(&self) -> bool {
        self.left_tab == LeftTab::Modeling && self.selected.is_empty() && self.selected_comp.is_some_and(|i| i < self.doc.components.len())
    }

    /// Up and Down choose the component above or below the chosen one, and stop at the ends,
    /// with one component chosen.
    fn component_keys(&mut self, ctx: &egui::Context) {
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
    fn nudge(&mut self, ctx: &egui::Context) {
        use egui::Key;
        let arrows = [(Key::ArrowLeft, -1.0, 0.0), (Key::ArrowRight, 1.0, 0.0), (Key::ArrowDown, 0.0, -1.0), (Key::ArrowUp, 0.0, 1.0)];
        if self.nudging && !ctx.input(|i| arrows.iter().any(|(k, ..)| i.key_down(*k))) {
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
        let (mut dx, mut dy) = (0.0, 0.0);
        ctx.input(|i| {
            for (k, x, y) in arrows {
                if i.key_pressed(k) {
                    dx += x;
                    dy += y;
                }
            }
        });
        if dx == 0.0 && dy == 0.0 {
            return;
        }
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
        let step = match (cmd && shift, metric) {
            (true, true) => 0.1,
            (true, false) => 0.125,
            (false, true) => times,
            (false, false) => 0.05 * times,
        };
        // With the node tool and points picked, the points move rather than the shape.
        if self.tool == Tool2::Nodes && !self.live_picked_nodes().is_empty() {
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

    pub(crate) fn keyboard(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        // Keys pressed while choosing them don't do anything else.
        if self.prefs.open {
            return;
        }
        self.nudge(&ctx);
        self.component_keys(&ctx);
        if self.sculpt.is_some() {
            // While sculpting, the numbers choose the tool.
            self.sculpt_keys(&ctx);
            return;
        }
        if self.recalc.is_some() {
            return;
        }
        if ctx.egui_wants_keyboard_input() || self.screen != Screen::Work {
            return;
        }
        // Keys typed while dragging are a value, not shortcuts.
        if self.dragging_a_value() {
            return;
        }
        if self.drawing_here() && self.line_tool_keys(&ctx) {
            return;
        }
        // An action chosen in the command search counts as its key pressed.
        let forced = self.palette.action.take();
        let k = KeyPress { keys: self.keys, forced, ctx };
        // The order below is the order the keys are tried in: an earlier one can use up a key.
        if self.drawing_here() {
            self.group_keys(&k);
            self.piece_keys(&k);
            self.mirror_and_turn_keys(&k);
        }
        self.delete_keys(&k);
        if self.escape_and_enter_keys(&k) {
            return;
        }
        self.history_and_selection_keys(&k);
        self.file_keys(&k);
        self.clipboard_keys(&k);
        self.import_keys(&k);
        self.view_keys(&k);
        self.repeat_draw_key(&k);
        self.side_and_zoom_keys(&k);
        self.tab_keys(&k);
        self.panel_keys(&k);
        if self.drawing_here() {
            self.tool_switch_keys(&k);
            self.form_keys(&k);
            self.draw_shape_keys(&k);
        }
    }

    /// Whether a move, turn or scale is being dragged: the keys typed then are a value.
    fn dragging_a_value(&self) -> bool {
        matches!(
            self.view2d.drag,
            crate::ui::drawing::canvas::Drag::Move { .. }
                | crate::ui::drawing::canvas::Drag::Rotate { .. }
                | crate::ui::drawing::canvas::Drag::Scale { .. }
        )
    }

    /// Group, and the four ways to ungroup.
    fn group_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::Group) {
            self.group_selected();
        }
        // All the levels or one, and everything back on its own layer or staying on the group's.
        for (action, deep, own_layers) in [
            (Action::Ungroup, false, true),
            (Action::UngroupAll, true, true),
            (Action::UngroupStay, false, false),
            (Action::UngroupAllStay, true, false),
        ] {
            if k.fired(action) {
                self.ungroup_with(deep, own_layers);
            }
        }
    }

    /// Making, choosing, adjusting and releasing a piece.
    fn piece_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::MakePiece) {
            self.make_piece();
        }
        if k.fired(Action::SelectPiece) && self.selection_in_piece() {
            self.select_piece();
        }
        if k.fired(Action::AdjustPiece) && (self.selection_in_piece() || self.adjust_piece) {
            self.adjust_piece = !self.adjust_piece;
        }
        if k.fired(Action::ReleasePiece) {
            self.release_piece();
        }
    }

    /// Mirroring and the quarter turns: these belong to the select tool, with nothing being drawn or dragged.
    fn mirror_and_turn_keys(&mut self, k: &KeyPress) {
        if self.tool != Tool2::Select
            || !matches!(self.left, LeftForm::None)
            || !matches!(self.view2d.drag, crate::ui::drawing::canvas::Drag::None)
        {
            return;
        }
        for (action, across, about_job, copy) in [
            (Action::MirrorX, true, false, false),
            (Action::MirrorXJob, true, true, false),
            (Action::MirrorXCopy, true, false, true),
            (Action::MirrorXJobCopy, true, true, true),
            (Action::MirrorY, false, false, false),
            (Action::MirrorYJob, false, true, false),
            (Action::MirrorYCopy, false, false, true),
            (Action::MirrorYJobCopy, false, true, true),
        ] {
            if k.fired(action) {
                self.mirror(across, None, about_job, copy);
            }
        }
        if k.fired(Action::TurnLeft) {
            self.turn_selected(45.0);
        }
        if k.fired(Action::TurnRight) {
            self.turn_selected(-45.0);
        }
    }

    fn delete_keys(&mut self, k: &KeyPress) {
        if (k.fired(Action::Delete) || k.fired(Action::DeleteAgain)) && self.tool == Tool2::Nodes && !self.live_picked_nodes().is_empty() {
            // With the node tool and points picked, Delete takes the points, not the shape.
            self.delete_picked_nodes();
        } else if k.fired(Action::Delete) || k.fired(Action::DeleteAgain) {
            // A chosen rule goes first, and the shapes stay; with no shape chosen, the component goes.
            match self.rules.selected.filter(|_| matches!(&self.left, LeftForm::Xform(f) if f.kind == Xform::Constraints)) {
                Some(i) => self.remove_rule(i),
                None if self.component_list_in_use() => self.delete_component(),
                None if self.delete_picture() => {}
                None => self.delete_selected(),
            }
        }
    }

    /// Escape backs out of the tool in hand, Enter finishes a line. True when nothing after it should be tried.
    fn escape_and_enter_keys(&mut self, k: &KeyPress) -> bool {
        use egui::Key;
        if k.pressed(Key::Escape) && self.dim.edit.is_some() {
            // The dimension's box answers Escape itself: the tool behind it stays.
        } else if k.pressed(Key::Escape) && self.tool == Tool2::Pencil {
            // Escape drops a line being drawn, then leaves the pencil.
            if self.pencil.stroke.is_empty() {
                self.tool = Tool2::Select;
            } else {
                self.pencil.stroke.clear();
            }
            return true;
        }
        if k.pressed(Key::Escape) && self.tool == Tool2::Measure && self.measure.pending {
            // A measure begun is dropped first; the next Escape leaves the tool.
            self.measure.line = None;
            self.measure.pending = false;
            self.measure.press = None;
        } else if k.pressed(Key::Escape) {
            // Only the select tool's own Escape drops the selection: anywhere else it just ends that tool.
            if self.tool == Tool2::Select && matches!(self.left, LeftForm::None) {
                self.selected.clear();
            }
            if let LeftForm::Draw(f) = &mut self.left {
                f.points.clear();
            }
            self.rules.picks.clear();
            self.close_left_form();
            self.tool = Tool2::Select;
            self.handles_on = None;
        }
        if k.pressed(Key::Enter) && matches!(&self.left, LeftForm::Draw(f) if !f.points.is_empty()) {
            self.finish_line(false);
        }
        false
    }

    fn history_and_selection_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::Undo) {
            self.do_undo();
        }
        if k.fired(Action::Redo) || k.fired(Action::RedoAgain) {
            self.do_redo();
        }
        if k.fired(Action::SelectAll) {
            self.select_all();
        }
        if k.fired(Action::SelectSimilar) {
            let tol = self.default_similar_tolerance();
            self.select_similar(tol);
        }
    }

    fn file_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::Save) {
            self.dialog_save(false);
        }
        if k.fired(Action::SaveAs) {
            self.dialog_save(true);
        }
        if k.fired(Action::Open) {
            self.leave_for(Leave::Open);
        }
        if k.fired(Action::New) {
            self.leave_for(Leave::New);
        }
    }

    fn clipboard_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::Copy) {
            self.copy_selected();
        }
        if k.fired(Action::Cut) {
            self.copy_selected();
            self.delete_selected();
        }
        if k.fired(Action::Paste) {
            let text = k.ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Paste(t) = e { Some(t.clone()) } else { None }));
            self.paste_from(text);
        }
    }

    fn import_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::Import) {
            self.dialog_import();
        }
        if k.fired(Action::IncrementSave) {
            self.increment_and_save();
        }
    }

    /// Redraw, and the 2D and 3D views.
    fn view_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::Refresh) {
            k.ctx.request_repaint();
        }
        if k.fired(Action::View2d) {
            self.view3d = false;
        }
        if k.fired(Action::View3d) {
            self.view3d = true;
        }
    }

    /// Space opens the last drawing form again; with a line being drawn it finishes the line
    /// instead, which is handled by the line tool.
    fn repeat_draw_key(&mut self, k: &KeyPress) {
        if self.drawing_here()
            && matches!(self.left, LeftForm::None)
            && matches!(self.view2d.drag, crate::ui::drawing::canvas::Drag::None)
            && k.pressed(egui::Key::Space)
        {
            if let Some(kind) = self.last_draw {
                self.start_draw(kind);
            }
        }
    }

    /// The side of the job shown, tiling the windows, and zooming to the job.
    fn side_and_zoom_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::TopSide) {
            self.set_active_face(0);
        }
        if k.fired(Action::BottomSide) {
            self.set_active_face(1);
        }
        if k.fired(Action::MultiSided) && self.doc.job.two_sided {
            self.carve.multi_sided = !self.carve.multi_sided;
        }
        if k.fired(Action::TileSideBySide) {
            self.tile(crate::ui::app::Tiling::SideBySide);
        }
        if k.fired(Action::TileStacked) {
            self.tile(crate::ui::app::Tiling::Stacked);
        }
        if k.fired(Action::ZoomFit) || k.fired(Action::ZoomFitAgain) {
            self.zoom_to_job();
        }
    }

    /// The tabs of the left panel.
    fn tab_keys(&mut self, k: &KeyPress) {
        let tab = if k.fired(Action::DrawingOrModeling) {
            Some(if self.left_tab == LeftTab::Modeling { LeftTab::Drawing } else { LeftTab::Modeling })
        } else if k.fired(Action::DrawingTab) {
            Some(LeftTab::Drawing)
        } else if k.fired(Action::LayersTab) {
            Some(LeftTab::Layers)
        } else {
            None
        };
        if let Some(tab) = tab {
            self.left_tab = tab;
            self.left_open = true;
            self.close_left_form();
            if self.persona == Persona::Machining {
                self.set_persona(Persona::Design);
            }
        }
    }

    fn panel_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::LeftPanel) {
            if self.persona == Persona::Machining {
                self.set_persona(Persona::Design);
            } else {
                self.left_open = !self.left_open;
            }
            self.view2d.auto_fit = true;
        }
        if k.fired(Action::RightPanel) {
            if self.persona == Persona::Design {
                self.set_persona(Persona::Machining);
            } else {
                self.right_open = !self.right_open;
            }
            self.view2d.auto_fit = true;
        }
    }

    /// Switching to the zoom box, node or measure tool.
    fn tool_switch_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::ZoomBox) && !self.view3d {
            self.tool = if self.tool == Tool2::ZoomBox { Tool2::Select } else { Tool2::ZoomBox };
        }
        if k.fired(Action::NodesOrSelect) && !self.form_to_nodes() {
            self.tool = if self.tool == Tool2::Nodes { Tool2::Select } else { Tool2::Nodes };
            self.left = LeftForm::None;
        }
        if k.fired(Action::Measure) {
            self.tool = Tool2::Measure;
            self.left = LeftForm::None;
        }
    }

    /// Opening the move, size, rotate, join and align forms, centring and editing a shape.
    fn form_keys(&mut self, k: &KeyPress) {
        for (action, form) in [
            (Action::MoveForm, Xform::Move),
            (Action::SizeForm, Xform::Scale),
            (Action::RotateForm, Xform::Rotate),
            (Action::JoinForm, Xform::Join),
            (Action::AlignForm, Xform::Align),
        ] {
            if k.fired(action) {
                self.start_xform(form);
            }
        }
        if k.fired(Action::CentreOnMaterial) {
            self.align_selected(Some(0), Some(0));
        }
        if k.fired(Action::EditShape) {
            self.edit_selected_shape();
        }
    }

    /// Starting to draw each kind of shape.
    fn draw_shape_keys(&mut self, k: &KeyPress) {
        for (action, kind) in [
            (Action::DrawLines, DrawKind::Polyline),
            (Action::DrawCircle, DrawKind::Circle),
            (Action::DrawEllipse, DrawKind::Ellipse),
            (Action::DrawRect, DrawKind::Rect),
            (Action::DrawPolygon, DrawKind::Polygon),
            (Action::DrawStar, DrawKind::Star),
            (Action::DrawArc, DrawKind::Arc),
            (Action::DrawCurve, DrawKind::Curve),
            (Action::DrawSpiral, DrawKind::Spiral),
            (Action::DrawText, DrawKind::Text),
        ] {
            if k.fired(action) {
                self.start_draw(kind);
            }
        }
    }
}

/// What a shortcut check needs: the context, the keys as the person set them, and an action
/// chosen in the command search (which counts as its key pressed).
struct KeyPress {
    ctx: egui::Context,
    keys: crate::ui::keys::Keys,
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
