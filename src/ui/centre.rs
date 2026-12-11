//! The centre of the window: the 2D and 3D views, their top row, the faces and the floating windows.

use crate::project::Toolpath;
use crate::ui::icons::{self, Icon};
use crate::ui::theme::{self, CHROME, LINE};
use crate::ui::*;
use egui::{pos2, vec2, Rect, RichText, Sense, Stroke, Ui};

/// Space between two tiled views, in points.
const TILE_GAP: f32 = 4.0;
/// The room the two buttons of a two-sided job take after the view tools, in points.
const SIDE_BUTTONS_W: f32 = 7.0 + 2.0 * 27.0;

impl App {
    pub(super) fn centre(&mut self, ui: &mut Ui) {
        let whole = ui.max_rect();
        // In narrow windows the view tools get a row of their own.
        let two_rows = whole.width() < 700.0;
        let top = Rect::from_min_size(whole.min, vec2(whole.width(), if two_rows { 60.0 } else { 32.0 }));
        let view = Rect::from_min_max(pos2(whole.left() + 5.0, top.bottom()), whole.max);
        self.top_row(ui, top, view, two_rows);
        let Some(tiling) = self.layout.tiled else {
            if self.layout.view3d {
                self.view_3d(ui, view);
                self.layout.view_rect = view;
            } else {
                self.view_2d(ui, view);
            }
            return;
        };
        let (first, second) = tile_rects(view, tiling);
        let (r2, r3) = if self.layout.view3d { (second, first) } else { (first, second) };
        // A press in the other view makes it the one in use, as clicking a window does.
        if let Some(p) = ui.input(|i| if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None }) {
            if r3.contains(p) {
                self.layout.view3d = true;
            } else if r2.contains(p) {
                self.layout.view3d = false;
            }
        }
        self.view_2d(ui, r2);
        self.view_3d(ui, r3);
        if self.layout.view3d {
            self.layout.view_rect = r3;
        }
        // The view in use has its edge lit.
        let (on, off) = if self.layout.view3d { (r3, r2) } else { (r2, r3) };
        ui.painter().rect_stroke(off, 0.0, Stroke::new(1.0, LINE()), egui::StrokeKind::Inside);
        ui.painter().rect_stroke(on, 0.0, Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Inside);
    }

    /// Makes one side of a two-sided job the one worked on: only
    /// its shapes and toolpaths show, and what's drawn or made goes on it.
    pub(super) fn set_active_face(&mut self, face: u8) {
        if !self.work.doc.job.two_sided || self.work.doc.active_face == face {
            return;
        }
        self.work.doc.active_face = face;
        if self.work.doc.components.iter().any(|c| c.face.is_some()) {
            self.work.model_dirty = true;
            self.work.selection.component = self
                .work
                .selection
                .component
                .filter(|i| self.work.doc.components.get(*i).is_some_and(|c| self.work.doc.side().has_component(c)));
        }
        self.work.selection.shapes.clear();
        self.work.selection.handles_on = None;
        self.work.selection.toolpath = None;
        self.model3d.carve.sim = None;
        self.model3d.carve.floor = None;
        self.work.notices.status =
            if face == 0 { crate::i18n::tr("Working on the top side.") } else { crate::i18n::tr("Working on the bottom side.") }.into();
    }

    /// Swaps the two faces of a two-sided job: what's drawn and cut on the top goes to the bottom,
    /// and the other way round, on every two-sided sheet. Each face is drawn as seen from its own
    /// side, so nothing moves on the screen but the side it's on.
    pub(super) fn swap_faces(&mut self) {
        if !self.work.doc.job.two_sided {
            return;
        }
        self.work.checkpoint();
        let sheets: Vec<bool> = (0..self.work.doc.sheets().count()).map(|k| self.work.doc.sheets().job(k).two_sided).collect();
        let swaps = |sheet: u8| sheets.get(sheet as usize).copied().unwrap_or(false);
        for v in self.work.doc.vectors.iter_mut().filter(|v| swaps(v.sheet)) {
            v.each_mut(&mut |v| v.face = 1 - v.face.min(1));
        }
        for t in self.work.doc.toolpaths.iter_mut().filter(|t| swaps(t.sheet)) {
            t.face = 1 - t.face.min(1);
        }
        for c in &mut self.work.doc.components {
            c.face = c.face.map(|f| 1 - f.min(1));
        }
        self.work.model_dirty = true;
        self.work.selection.shapes.clear();
        self.work.selection.handles_on = None;
        self.work.selection.toolpath = None;
        self.model3d.carve.sim = None;
        self.model3d.carve.floor = None;
        self.work.dirty = true;
        self.work.notices.status = crate::i18n::tr("The two faces have been swapped.").into();
    }

    /// Change flip direction: the bottom side's shapes are drawn as seen once the block is turned
    /// over, so turning it the other way puts each of them half a turn round the job's middle,
    /// keeping it over the same spot of the material.
    pub(super) fn change_flip_direction(&mut self) {
        self.work.checkpoint();
        let (w, h) = (self.work.doc.job.width, self.work.doc.job.height);
        for v in self.work.doc.vectors.iter_mut().filter(|v| v.face == 1) {
            v.each_mut(&mut |v| {
                v.place(&|p| [w - p[0], h - p[1]]);
            });
        }
        self.work.doc.job.flip_around_y = !self.work.doc.job.flip_around_y;
        self.work.dirty = true;
    }

    /// The same key again goes back to one view, like a maximised window.
    pub(super) fn tile(&mut self, tiling: crate::ui::app::Tiling) {
        self.layout.tiled = if self.layout.tiled == Some(tiling) { None } else { Some(tiling) };
        self.drawing.view2d.auto_fit = true;
    }

    /// The layer drawn on and the others, in the view's bar.
    fn layer_menu(&mut self, ui: &mut Ui) {
        let name = self.work.doc.layers.get(self.work.doc.active_layer).map_or(String::new(), |l| l.name.clone());
        // One line, however long the name: the whole of it shows when asked for, and in the list.
        let shown = egui::ComboBox::from_id_salt("layer").selected_text(name.clone()).truncate().width(78.0).show_ui(ui, |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            for (i, l) in self.work.doc.layers.iter().enumerate() {
                ui.selectable_value(&mut self.work.doc.active_layer, i, l.name.as_str());
            }
        });
        shown.response.on_hover_text(name);
    }

    fn top_row(&mut self, ui: &mut Ui, top: Rect, view: Rect, two_rows: bool) {
        ui.painter().rect_filled(top, 0.0, CHROME());
        let layer_at = self.view_tabs_and_layer(ui, top);
        let (x, tools_y) = self.view_tools(ui, top, view, two_rows, layer_at);
        // A two-sided job adds two buttons: which way the block turns over, and which side is in use
        // ("Change flip direction" and "Toggle Top / Bottom Side").
        if self.work.doc.job.two_sided {
            self.side_buttons(ui, top, two_rows, x, tools_y);
        }
    }

    /// The 2D and 3D tabs, then the layer (or the level) new work goes on. Returns where the layer starts.
    fn view_tabs_and_layer(&mut self, ui: &mut Ui, top: Rect) -> egui::Pos2 {
        let tab_y = top.top() + 8.0;
        let two = Rect::from_min_size(pos2(top.left() + 12.0, tab_y), vec2(76.0, 22.0));
        let three = Rect::from_min_size(pos2(two.right() - 4.0, tab_y), vec2(66.0, 22.0));
        if side_tab(ui, two, crate::i18n::tr("2D View"), !self.layout.view3d).clicked() {
            self.layout.view3d = false;
        }
        if side_tab(ui, three, crate::i18n::tr("3D View"), self.layout.view3d).clicked() {
            self.layout.view3d = true;
        }
        let layer_at = pos2(three.right() + 42.0, top.top() + 6.0);
        ui.painter().line_segment([layer_at - vec2(5.0, -2.0), layer_at + vec2(-5.0, 22.0)], Stroke::new(1.0, LINE()));
        icons::paint(ui.painter(), Rect::from_min_size(layer_at, vec2(22.0, 22.0)), Icon::Layer, true);
        let mut layer_ui =
            ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(layer_at + vec2(22.0, 1.0), vec2(120.0, 24.0))));
        if self.layout.view3d && !self.work.doc.levels.is_empty() {
            self.model3d.level_menu(&mut self.work, &mut layer_ui);
        } else {
            self.layer_menu(&mut layer_ui);
        }
        layer_at
    }

    /// The view toolbar: each tool's icon, its hint, whether it can be used and is on, and the room it takes.
    fn view_tool_items(&self) -> [(Icon, &'static str, bool, bool, f32); 15] {
        let view3d = self.layout.view3d;
        [
            (Icon::Snap, crate::i18n::tr("Snap to grid"), true, self.drawing.view2d.snap, 27.0),
            (Icon::SnapShapes, crate::i18n::tr("Snap to shapes"), !view3d, self.drawing.view2d.snap_shapes, 27.0),
            (Icon::SnapObjects, crate::i18n::tr("Show model outlines in 2D"), true, self.layout.shown.model2d, 27.0),
            (Icon::Grid, crate::i18n::tr("Show grid"), true, self.drawing.view2d.grid, 34.0),
            (Icon::Pan, crate::i18n::tr("Pan"), !view3d, self.drawing.tool == Tool2::Pan, 27.0),
            (Icon::ZoomBox, crate::i18n::tr("Zoom to box"), !view3d, self.drawing.tool == Tool2::ZoomBox, 27.0),
            (Icon::ZoomFit, crate::i18n::tr("Zoom to job"), true, false, 27.0),
            (Icon::ZoomSel, crate::i18n::tr("Zoom to selection"), !view3d, false, 34.0),
            (Icon::ShowVectors, crate::i18n::tr("Show shapes"), true, self.layout.shown.vectors, 27.0),
            (Icon::ShowPaths, crate::i18n::tr("Show toolpaths"), true, self.layout.shown.toolpaths, 27.0),
            (Icon::Constraint, crate::i18n::tr("Show the drawing constraints"), true, self.drawing.rules.shown, 34.0),
            (Icon::ShowModel, crate::i18n::tr("Show the 3D model"), true, false, 27.0),
            (Icon::Eye, crate::i18n::tr("What's shown"), true, false, 36.0),
            // The view toolbar ends with Tile Vertical, then Tile Horizontal.
            (
                Icon::TileSide,
                crate::i18n::tr("Tile Windows Vertical"),
                true,
                self.layout.tiled == Some(crate::ui::app::Tiling::SideBySide),
                27.0,
            ),
            (
                Icon::TileStacked,
                crate::i18n::tr("Tile Windows Horizontal"),
                true,
                self.layout.tiled == Some(crate::ui::app::Tiling::Stacked),
                27.0,
            ),
        ]
    }

    /// The view tools, placed as in the pictures. Returns where the row of tools ends, and its height.
    fn view_tools(&mut self, ui: &mut Ui, top: Rect, view: Rect, two_rows: bool, layer_at: egui::Pos2) -> (f32, f32) {
        let (start, tools_y) = if two_rows {
            (top.left() + 12.0, top.top() + 33.0)
        } else {
            ((top.left() + top.width() * 0.482).max(layer_at.x + 138.0), top.top() + 4.0)
        };
        let items = self.view_tool_items();
        // In a narrow window the gaps between groups close up first, so every tool stays clear of
        // the panel on the right.
        let wanted: f32 = items.iter().map(|i| i.4).sum();
        // A two-sided job's buttons come after them, on the same row.
        let right = top.right() - 8.0 - if self.work.doc.job.two_sided && !two_rows { SIDE_BUTTONS_W } else { 0.0 };
        let start = if two_rows { start } else { start.min(right - wanted).max(layer_at.x + 138.0) };
        let room = right - start;
        let squeeze = if wanted > room { room / wanted } else { 1.0 };
        let mut x = start;
        // The view's own tools in blue, apart from the drawing and machining ones.
        icons::set_tint(Some(theme::HUE_BLUE()));
        for (i, (icon, tip, enabled, active, step)) in items.into_iter().enumerate() {
            let step = (step * squeeze).max(18.0);
            let rect = Rect::from_min_size(pos2(x, tools_y), vec2(step.min(24.0), 24.0));
            let resp = ui
                .interact(rect, ui.scope_id().with(("toolbar", i)), if enabled { Sense::click() } else { Sense::hover() })
                .on_hover_text(tip);
            if active {
                ui.painter().rect_filled(rect, 6.0, theme::ACCENT_SOFT());
            } else if enabled && resp.hovered() {
                ui.painter().rect_filled(rect, 6.0, theme::BUTTON());
            }
            icons::paint(ui.painter(), rect.shrink(1.0), icon, enabled);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, tip));
            if icon == Icon::Eye {
                icons::set_tint(None);
                egui::Popup::menu(&resp).width(270.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    self.layout.shown_menu(ui, &mut self.drawing.view2d.grid, &mut self.drawing.rules.shown);
                });
                icons::set_tint(Some(theme::HUE_BLUE()));
            }
            if resp.clicked() {
                self.view_tool_clicked(icon, view);
            }
            x += step;
        }
        icons::set_tint(None);
        (x, tools_y)
    }

    /// What a click on a view tool does.
    fn view_tool_clicked(&mut self, icon: Icon, view: Rect) {
        match icon {
            Icon::Snap => self.drawing.view2d.snap = !self.drawing.view2d.snap,
            Icon::SnapShapes => self.drawing.view2d.snap_shapes = !self.drawing.view2d.snap_shapes,
            Icon::SnapObjects => self.layout.shown.model2d = !self.layout.shown.model2d,
            Icon::Grid => self.drawing.view2d.grid = !self.drawing.view2d.grid,
            Icon::Pan => self.drawing.tool = if self.drawing.tool == Tool2::Pan { Tool2::Select } else { Tool2::Pan },
            Icon::ZoomBox => self.drawing.tool = if self.drawing.tool == Tool2::ZoomBox { Tool2::Select } else { Tool2::ZoomBox },
            Icon::ZoomFit => self.zoom_to_job(),
            Icon::ZoomSel => {
                let inner = Rect::from_min_max(view.min + vec2(25.0, 25.0), view.max - vec2(16.0, 16.0));
                self.drawing.view2d.fit_selection(&self.work, inner);
            }
            Icon::ShowVectors => self.layout.shown.vectors = !self.layout.shown.vectors,
            Icon::ShowPaths => self.layout.shown.toolpaths = !self.layout.shown.toolpaths,
            Icon::Constraint => self.drawing.rules.shown = !self.drawing.rules.shown,
            Icon::ShowModel => {
                self.layout.view3d = true;
                self.model3d.carve.sim = None;
                self.model3d.carve.anim = Anim::default();
                self.model3d.bump_surface();
            }
            Icon::TileSide => self.tile(crate::ui::app::Tiling::SideBySide),
            Icon::TileStacked => self.tile(crate::ui::app::Tiling::Stacked),
            _ => {}
        }
    }

    /// The two buttons of a two-sided job, after the view tools.
    fn side_buttons(&mut self, ui: &mut Ui, top: Rect, two_rows: bool, x: f32, tools_y: f32) {
        // When they don't fit after the tools, they go at the end of the row above.
        let (mut x, tools_y) = if x + SIDE_BUTTONS_W > top.right() - 4.0 && two_rows {
            (top.right() - SIDE_BUTTONS_W - 4.0, top.top() + 4.0)
        } else {
            (x, tools_y)
        };
        let flip = if self.work.doc.job.flip_around_y { Icon::FlipAroundY } else { Icon::FlipAroundX };
        let side = if self.work.doc.active_face == 0 { Icon::SideTop } else { Icon::SideBottom };
        for (i, (icon, tip)) in
            [(flip, crate::i18n::tr("Change flip direction")), (side, crate::i18n::tr("Toggle Top / Bottom Side"))].into_iter().enumerate()
        {
            let rect = Rect::from_min_size(pos2(x + 7.0, tools_y), vec2(24.0, 24.0));
            let resp = ui.interact(rect, ui.scope_id().with(("sides", i)), Sense::click()).on_hover_text(tip);
            if resp.hovered() {
                ui.painter().rect_filled(rect, 6.0, theme::BUTTON());
            }
            icons::paint(ui.painter(), rect.shrink(1.0), icon, true);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
            if resp.clicked() {
                if i == 0 {
                    self.change_flip_direction();
                } else {
                    self.set_active_face(1 - self.work.doc.active_face);
                }
            }
            x += 27.0;
        }
    }

    pub(super) fn windows(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.dim_editor(&ctx);
        self.keep_template_window(&ctx);
        self.op_windows(&ctx);
        self.recalc_window(&ctx);
        self.no_go_window(&ctx);
        self.inlay_window(&ctx);
        if self.machining.tool_list.open {
            self.machining.tool_list(&mut self.work, &ctx);
        }
        if self.machining.time_open {
            self.machining_time_window(&ctx);
        }
        if self.help.about_open {
            self.about_window(&ctx);
        }
        self.message_window(&ctx);
    }

    /// How long the visible toolpaths take, one by one and together.
    fn machining_time_window(&mut self, ctx: &egui::Context) {
        let mut open = true;
        egui::Window::new(crate::i18n::tr("Machining Time")).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            let mut total = 0.0;
            let rapid = self.work.doc.job.usual_rapid();
            for t in self.work.doc.toolpaths.iter().filter(|t| t.visible && self.work.doc.side().has_toolpath(t)) {
                let s = self.machining.toolpath_seconds(&self.work.doc, t, rapid);
                total += s;
                ui.label(tf!("{}: {}", t.op.name, duration(s)));
            }
            ui.separator();
            bold(ui, &tf!("Visible toolpaths: {}", duration(total)));
            // Optimised groups go in the file in a shorter order: the time that order takes.
            let chosen: Vec<&Toolpath> = self.work.doc.toolpaths.iter().filter(|t| t.visible && self.work.doc.side().has_toolpath(t)).collect();
            if let Some(list) = self.machining.tp_list.optimized_for_output(&self.work.doc, &chosen) {
                let optimised: f64 = list.iter().map(|t| self.machining.toolpath_seconds(&self.work.doc, t, rapid)).sum();
                bold(ui, &tf!("In the optimised order: {}", duration(optimised)));
                if total - optimised >= 1.0 {
                    ui.label(RichText::new(tf!("{} saved by the optimised groups.", duration(total - optimised))).color(theme::ACCENT));
                }
            }
            match self.machining.machines.in_use().filter(|_| self.machining.machines.rates(&self.work.doc).is_some()) {
                Some(m) => ui.label(RichText::new(tf!("An estimate for {}: its fast moves, fastest cut and acceleration, slowing down for each turn.", m.name)).size(11.5)),
                None => ui.label(RichText::new(crate::i18n::tr("An estimate: cutting and lifting count double, and fast moves go at 100 mm/s. For your machine's own speeds and acceleration, choose it in CNC machines.")).size(11.5)),
            };
        });
        self.machining.time_open = open;
    }

    /// The version, how the 3D view is drawn, the licence and where Burin lives.
    fn about_window(&mut self, ctx: &egui::Context) {
        let mut open = true;
        egui::Window::new(crate::i18n::tr("About Burin")).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            // The version, then how the 3D view is drawn.
            let drawing = crate::ui::startup::drawing_name(&crate::ui::startup::graphics_line(), crate::platform::WEB);
            ui.label(RichText::new(tf!("Burin {} ({})", env!("CARGO_PKG_VERSION"), drawing)).strong().size(16.0));
            ui.label(crate::i18n::tr("Design, model and cut for CNC carving."));
            ui.label(RichText::new(crate::i18n::tr("Free software under the GNU GPL, version 3 or later.")).color(theme::MUTED()));
            ui.hyperlink_to("burin.cc", "https://burin.cc");
            ui.add_space(4.0);
            ui.label(crate::i18n::tr("Check every machine file in a simulator or above the material before cutting."));
            ui.add_space(4.0);
            font_licences(ui);
        });
        self.help.about_open = open;
    }

    /// The message to read and close with OK, in the middle of the window.
    fn message_window(&mut self, ctx: &egui::Context) {
        if let Some(text) = self.work.notices.message.clone() {
            egui::Window::new("Burin").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(
                ctx,
                |ui| {
                    ui.label(text);
                    ui.vertical_centered(|ui| {
                        if primary(ui, "OK", 74.0).clicked() {
                            self.work.notices.message = None;
                        }
                    });
                },
            );
        }
    }
}

/// Where Burin's fonts come from and their licences, which must go with them.
fn font_licences(ui: &mut egui::Ui) {
    ui.collapsing(crate::i18n::tr("Licences of the fonts"), |ui| {
        egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
            for text in [
                include_str!("../../assets/fonts/single-line/LICENCES.txt"),
                include_str!("../../assets/fonts/HERSHEY-NOTICE.txt"),
                include_str!("../../assets/fonts/NOTO-OFL.txt"),
            ] {
                ui.label(RichText::new(text).monospace().size(10.0));
                ui.separator();
            }
        });
    });
}

/// The two halves of the view area, the first one for the view in use, with a small gap between.
fn tile_rects(view: Rect, tiling: crate::ui::app::Tiling) -> (Rect, Rect) {
    let gap = TILE_GAP / 2.0;
    match tiling {
        crate::ui::app::Tiling::SideBySide => {
            let mid = view.center().x;
            (Rect::from_min_max(view.min, pos2(mid - gap, view.bottom())), Rect::from_min_max(pos2(mid + gap, view.top()), view.max))
        }
        crate::ui::app::Tiling::Stacked => {
            let mid = view.center().y;
            (Rect::from_min_max(view.min, pos2(view.right(), mid - gap)), Rect::from_min_max(pos2(view.left(), mid + gap), view.max))
        }
    }
}
