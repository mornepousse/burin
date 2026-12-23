//! The centre of the window: the 2D and 3D views, their top row, the faces and the floating windows.

use crate::project::{Doc, Toolpath};
use crate::ui::app::Tiling;
use crate::ui::dialog::FitsTheScreen;
use crate::ui::drawing::canvas::View2dState;
use crate::ui::faces;
use crate::ui::icons::{self, Icon};
use crate::ui::theme::{self, CHROME, LINE};
use crate::ui::*;
use egui::{pos2, vec2, Rect, RichText, Sense, Stroke, Ui};

/// Space between two tiled views, in points.
const TILE_GAP: f32 = 4.0;
/// The room the two buttons of a two-sided job take after the view tools, in points.
const SIDE_BUTTONS_W: f32 = 7.0 + 2.0 * 27.0;

impl Machining {
    /// How long the visible toolpaths take, one by one and together.
    fn machining_time_window(&mut self, doc: &Doc, ctx: &egui::Context) {
        let mut open = true;
        egui::Window::new(crate::i18n::tr("Machining Time")).open(&mut open).collapsible(false).resizable(false).show_fitting(ctx, |ui| {
            let mut total = 0.0;
            let rapid = doc.job.usual_rapid();
            for t in doc.toolpaths.iter().filter(|t| t.visible && doc.side().has_toolpath(t)) {
                let s = self.machine_files.toolpath_seconds(doc, t, rapid);
                total += s;
                ui.label(tf!("{}: {}", t.op.name, duration(s)));
            }
            ui.separator();
            bold(ui, &tf!("Visible toolpaths: {}", duration(total)));
            // Optimised groups go in the file in a shorter order: the time that order takes.
            let chosen: Vec<&Toolpath> = doc.toolpaths.iter().filter(|t| t.visible && doc.side().has_toolpath(t)).collect();
            if let Some(list) = self.machine_files.optimized_for_output(doc, &chosen) {
                let optimised: f64 = list.iter().map(|t| self.machine_files.toolpath_seconds(doc, t, rapid)).sum();
                bold(ui, &tf!("In the optimised order: {}", duration(optimised)));
                if total - optimised >= 1.0 {
                    ui.label(RichText::new(tf!("{} saved by the optimised groups.", duration(total - optimised))).color(theme::ACCENT));
                }
            }
            match self.machine_files.machines.in_use().filter(|_| self.machine_files.machines.rates(doc).is_some()) {
                Some(m) => ui.label(RichText::new(tf!("An estimate for {}: its fast moves, fastest cut and acceleration, slowing down for each turn.", m.name)).size(11.5)),
                None => ui.label(RichText::new(crate::i18n::tr("An estimate: cutting and lifting count double, and fast moves go at 100 mm/s. For your machine's own speeds and acceleration, choose it in CNC machines.")).size(11.5)),
            };
        });
        self.time_open = open;
    }
}

impl WindowLayout {
    /// The same key again goes back to one view, like a maximised window.
    pub(super) fn tile(&mut self, view2d: &mut View2dState, tiling: Tiling) {
        self.tiled = if self.tiled == Some(tiling) { None } else { Some(tiling) };
        view2d.camera.auto_fit = true;
    }

    /// The 2D and 3D tabs, then the layer (or the level) new work goes on. Returns where the layer starts.
    fn view_tabs_and_layer(&mut self, work: &mut Work, model3d: &mut Model3d, ui: &mut Ui, top: Rect) -> egui::Pos2 {
        let tab_y = top.top() + 8.0;
        let two = Rect::from_min_size(pos2(top.left() + 12.0, tab_y), vec2(76.0, 22.0));
        let three = Rect::from_min_size(pos2(two.right() - 4.0, tab_y), vec2(66.0, 22.0));
        if side_tab(ui, two, crate::i18n::tr("2D View"), !self.view3d).clicked() {
            self.view3d = false;
        }
        if side_tab(ui, three, crate::i18n::tr("3D View"), self.view3d).clicked() {
            self.view3d = true;
        }
        let layer_at = pos2(three.right() + 42.0, top.top() + 6.0);
        ui.painter().line_segment([layer_at - vec2(5.0, -2.0), layer_at + vec2(-5.0, 22.0)], Stroke::new(1.0, LINE()));
        icons::paint(ui.painter(), Rect::from_min_size(layer_at, vec2(22.0, 22.0)), Icon::Layer, true);
        let mut layer_ui =
            ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(layer_at + vec2(22.0, 1.0), vec2(120.0, 24.0))));
        if self.view3d && !work.doc.levels.is_empty() {
            model3d.level_menu(work, &mut layer_ui);
        } else {
            layer_menu(&mut work.doc, &mut layer_ui);
        }
        layer_at
    }
}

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

    fn top_row(&mut self, ui: &mut Ui, top: Rect, view: Rect, two_rows: bool) {
        ui.painter().rect_filled(top, 0.0, CHROME());
        let layer_at = self.layout.view_tabs_and_layer(&mut self.work, &mut self.model3d, ui, top);
        let (x, tools_y) = self.view_tools(ui, top, view, two_rows, layer_at);
        // A two-sided job adds two buttons: which way the block turns over, and which side is in use
        // ("Change flip direction" and "Toggle Top / Bottom Side").
        if self.work.doc.job.two_sided {
            side_buttons(&mut self.work, &mut self.model3d, ui, top, two_rows, x, tools_y);
        }
    }

    /// The view tools, placed as in the pictures. Returns where the row of tools ends, and its height.
    fn view_tools(&mut self, ui: &Ui, top: Rect, view: Rect, two_rows: bool, layer_at: egui::Pos2) -> (f32, f32) {
        let (start, tools_y) = if two_rows {
            (top.left() + 12.0, top.top() + 33.0)
        } else {
            ((top.left() + top.width() * 0.482).max(layer_at.x + 138.0), top.top() + 4.0)
        };
        let items = view_tool_items(&self.layout, &self.drawing);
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
                .on_hover_text(hover_tip(icon, tip));
            if active {
                ui.painter().rect_filled(rect, 6.0, theme::ACCENT_SOFT());
            } else if enabled && resp.hovered() {
                ui.painter().rect_filled(rect, 6.0, theme::BUTTON());
            }
            icons::paint(ui.painter(), rect.shrink(1.0), icon, enabled);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, tip));
            if icon == Icon::Grid {
                icons::set_tint(None);
                let (units, unit) = (self.work.doc.job.units, self.work.doc.job.unit());
                egui::Popup::menu(&resp).width(250.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    crate::ui::drawing::canvas::grid_menu(&mut self.drawing.view2d, ui, units, unit);
                });
                icons::set_tint(Some(theme::HUE_BLUE()));
            }
            if icon == Icon::Eye {
                icons::set_tint(None);
                egui::Popup::menu(&resp).width(270.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    self.layout.shown_menu(ui, &mut self.drawing.view2d, &mut self.drawing.rules.shown);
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
            Icon::Pan => self.drawing.in_hand.tool = if self.drawing.in_hand.tool == Tool2::Pan { Tool2::Select } else { Tool2::Pan },
            Icon::ZoomBox => {
                self.drawing.in_hand.tool = if self.drawing.in_hand.tool == Tool2::ZoomBox { Tool2::Select } else { Tool2::ZoomBox }
            }
            Icon::ZoomFit => self.layout.zoom_to_job(&mut self.drawing, &mut self.model3d),
            Icon::ZoomSel => {
                let inner = Rect::from_min_max(view.min + vec2(25.0, 25.0), view.max - vec2(16.0, 16.0));
                self.drawing.view2d.camera.fit_selection(&self.work, inner);
            }
            Icon::ShowVectors => self.layout.shown.vectors = !self.layout.shown.vectors,
            Icon::ShowPaths => self.layout.shown.toolpaths = !self.layout.shown.toolpaths,
            Icon::Constraint => self.drawing.rules.shown = !self.drawing.rules.shown,
            Icon::ShowModel => {
                self.layout.view3d = true;
                self.model3d.view.carve.sim = None;
                self.model3d.view.carve.anim = Anim::default();
                self.model3d.view.bump_surface();
            }
            Icon::TileSide => self.layout.tile(&mut self.drawing.view2d, Tiling::SideBySide),
            Icon::TileStacked => self.layout.tile(&mut self.drawing.view2d, Tiling::Stacked),
            _ => {}
        }
    }

    pub(super) fn windows(&mut self, ui: &Ui) {
        let ctx = ui.ctx().clone();
        self.dim_editor(&ctx);
        self.files.keep_template_window(&mut self.work, &ctx);
        self.op_windows(&ctx);
        let made = self.machining.recalc_window(&mut self.work, &mut self.model3d, &ctx);
        self.show_worked_out(made);
        self.machining.no_go_window(&mut self.work, &self.layout, &ctx);
        self.inlay_window(&ctx);
        if self.machining.tool_list.open {
            self.machining.tool_list(&mut self.work, &ctx);
        }
        if self.machining.time_open {
            self.machining.machining_time_window(&self.work.doc, &ctx);
        }
        if self.help.about_open {
            self.help.about_window(&ctx);
        }
        self.work.notices.message_window(&ctx);
    }
}

/// The two halves of the view area, the first one for the view in use, with a small gap between.
fn tile_rects(view: Rect, tiling: Tiling) -> (Rect, Rect) {
    let gap = TILE_GAP / 2.0;
    match tiling {
        Tiling::SideBySide => {
            let mid = view.center().x;
            (Rect::from_min_max(view.min, pos2(mid - gap, view.bottom())), Rect::from_min_max(pos2(mid + gap, view.top()), view.max))
        }
        Tiling::Stacked => {
            let mid = view.center().y;
            (Rect::from_min_max(view.min, pos2(view.right(), mid - gap)), Rect::from_min_max(pos2(view.left(), mid + gap), view.max))
        }
    }
}

/// The layer drawn on and the others, in the view's bar.
fn layer_menu(doc: &mut Doc, ui: &mut Ui) {
    let name = doc.layers.get(doc.active_layer).map_or(String::new(), |l| l.name.clone());
    // One line, however long the name: the whole of it shows when asked for, and in the list.
    let shown = egui::ComboBox::from_id_salt("layer").selected_text(name.clone()).truncate().width(78.0).show_ui(ui, |ui| {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        for (i, l) in doc.layers.iter().enumerate() {
            ui.selectable_value(&mut doc.active_layer, i, l.name.as_str());
        }
    });
    shown.response.on_hover_text(name);
}

/// What the pointer over a view tool says, when it says more than the tool's name.
fn hover_tip(icon: Icon, name: &'static str) -> &'static str {
    match icon {
        Icon::Snap => crate::i18n::tr("Snap to grid (hold Alt to move freely)"),
        Icon::Grid => crate::i18n::tr("Grid: show it, snap to it, its spacing"),
        _ => name,
    }
}

/// The view toolbar: each tool's icon, its hint, whether it can be used and is on, and the room it takes.
fn view_tool_items(layout: &WindowLayout, drawing: &DrawingBoard) -> [(Icon, &'static str, bool, bool, f32); 15] {
    let view3d = layout.view3d;
    [
        (Icon::Snap, crate::i18n::tr("Snap to grid"), true, drawing.view2d.snap, 27.0),
        (Icon::SnapShapes, crate::i18n::tr("Snap to shapes"), !view3d, drawing.view2d.snap_shapes, 27.0),
        (Icon::SnapObjects, crate::i18n::tr("Show model outlines in 2D"), true, layout.shown.model2d, 27.0),
        (Icon::Grid, crate::i18n::tr("Grid settings"), true, drawing.view2d.grid, 34.0),
        (Icon::Pan, crate::i18n::tr("Pan"), !view3d, drawing.in_hand.tool == Tool2::Pan, 27.0),
        (Icon::ZoomBox, crate::i18n::tr("Zoom to box"), !view3d, drawing.in_hand.tool == Tool2::ZoomBox, 27.0),
        (Icon::ZoomFit, crate::i18n::tr("Zoom to job"), true, false, 27.0),
        (Icon::ZoomSel, crate::i18n::tr("Zoom to selection"), !view3d, false, 34.0),
        (Icon::ShowVectors, crate::i18n::tr("Show shapes"), true, layout.shown.vectors, 27.0),
        (Icon::ShowPaths, crate::i18n::tr("Show toolpaths"), true, layout.shown.toolpaths, 27.0),
        (Icon::Constraint, crate::i18n::tr("Show the drawing constraints"), true, drawing.rules.shown, 34.0),
        (Icon::ShowModel, crate::i18n::tr("Show the 3D model"), true, false, 27.0),
        (Icon::Eye, crate::i18n::tr("What's shown"), true, false, 36.0),
        // The view toolbar ends with Tile Vertical, then Tile Horizontal.
        (Icon::TileSide, crate::i18n::tr("Tile Windows Vertical"), true, layout.tiled == Some(Tiling::SideBySide), 27.0),
        (Icon::TileStacked, crate::i18n::tr("Tile Windows Horizontal"), true, layout.tiled == Some(Tiling::Stacked), 27.0),
    ]
}

/// The two buttons of a two-sided job, after the view tools.
fn side_buttons(work: &mut Work, model3d: &mut Model3d, ui: &Ui, top: Rect, two_rows: bool, x: f32, tools_y: f32) {
    // When they don't fit after the tools, they go at the end of the row above.
    let (mut x, tools_y) = if x + SIDE_BUTTONS_W > top.right() - 4.0 && two_rows {
        (top.right() - SIDE_BUTTONS_W - 4.0, top.top() + 4.0)
    } else {
        (x, tools_y)
    };
    let flip = if work.doc.job.flip_around_y { Icon::FlipAroundY } else { Icon::FlipAroundX };
    let side = if work.doc.active_face == 0 { Icon::SideTop } else { Icon::SideBottom };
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
                faces::change_flip_direction(work);
            } else {
                faces::set_active_face(work, model3d, 1 - work.doc.active_face);
            }
        }
        x += 27.0;
    }
}
