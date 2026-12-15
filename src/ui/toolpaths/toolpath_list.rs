//! The right panel and its list of toolpaths: rows, sheet headers and the board layers card.

use crate::model3d::layers::{BoardLayers, Coat, LayerKind};
use crate::project::{Doc, Toolpath};
use crate::ui::app::{Machining, Model3d, ToolpathListState, Work};
use crate::ui::drawing::canvas::View2dState;
use crate::ui::icons::{self, Icon};
use crate::ui::theme::{self, ACCENT, LINE, MUTED, PANEL, TEXT};
use crate::ui::toolpaths::allowance::{allowance_on, allowance_short};
use crate::ui::toolpaths::tpgroups::header::toolpath_group_menu;
use crate::ui::toolpaths::tpgroups::{drop_toolpath, group_visible_toolpaths, tidy_toolpath_groups};
use crate::ui::*;
use egui::{pos2, vec2, Align2, FontId, Frame, Margin, Rect, RichText, Sense, Stroke, Ui};

impl Machining {
    /// The toolpaths of the side being worked on, each group under its own line.
    fn toolpath_rows(&mut self, work: &mut Work, model3d: &mut Model3d, ui: &mut Ui, clicked_edit: &mut Option<usize>) {
        let mut shown_groups: Vec<String> = Vec::new();
        for i in 0..work.doc.toolpaths.len() {
            if !work.doc.side().has_toolpath(&work.doc.toolpaths[i]) {
                continue;
            }
            if let Some(g) = work.doc.toolpaths[i].group.clone() {
                if shown_groups.contains(&g) {
                    continue;
                }
                shown_groups.push(g.clone());
                if self.tp_list.group_header(work, model3d, ui, &g) {
                    let members: Vec<usize> = (i..work.doc.toolpaths.len())
                        .filter(|k| {
                            work.doc.toolpaths[*k].group.as_ref() == Some(&g) && work.doc.side().has_toolpath(&work.doc.toolpaths[*k])
                        })
                        .collect();
                    for k in members {
                        self.toolpath_row(work, ui, k, 22.0, clicked_edit);
                    }
                }
                continue;
            }
            self.toolpath_row(work, ui, i, 4.0, clicked_edit);
        }
    }

    /// One toolpath's line in the list, set in by `indent`.
    fn toolpath_row(&mut self, work: &mut Work, ui: &mut Ui, i: usize, indent: f32, clicked_edit: &mut Option<usize>) {
        if i >= work.doc.toolpaths.len() {
            return;
        }
        let row = ui
            .horizontal(|ui| {
                ui.add_space(indent);
                ui.checkbox(&mut work.doc.toolpaths[i].visible, "");
                let kind = work.doc.toolpaths[i].op.kind;
                let (r, kind_resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                icons::paint(ui.painter(), r, crate::ui::toolpaths::op_cards::op_icon(kind), true);
                label_widget(&kind_resp, kind.title());
                kind_resp.on_hover_text(kind.title());
                self.toolpath_name(work, ui, i, clicked_edit);
                allowance_badge(&work.doc, ui, i);
                tool_badge(&work.doc, ui, i);
            })
            .response;
        self.tp_list.toolpath_row_drop(ui, &row, i, indent);
    }

    /// A toolpath's name in its line: clicked to select it, dragged to move it, its menu.
    fn toolpath_name(&self, work: &mut Work, ui: &mut Ui, i: usize, clicked_edit: &mut Option<usize>) {
        let name = work.doc.toolpaths[i].op.name.clone();
        let selected = work.selection.toolpath == Some(i);
        let behind = self.stale.behind.contains(&i);
        let colour = if behind {
            theme::ERROR
        } else if selected {
            ACCENT
        } else {
            TEXT()
        };
        let galley = ui.painter().layout_no_wrap(name.clone(), FontId::proportional(13.5), colour);
        // Dragged by its name, it moves in the list (and into or out of a group).
        let (rect, resp) = ui.allocate_exact_size(galley.size() + vec2(6.0, 2.0), Sense::click_and_drag());
        if resp.drag_started() {
            egui::DragAndDrop::set_payload(ui.ctx(), i);
        }
        if resp.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        if selected {
            ui.painter().rect_filled(rect, 3.0, theme::ACCENT_SOFT());
        }
        ui.painter().galley(rect.min + vec2(3.0, 1.0), galley, TEXT());
        label_widget(&resp, &name);
        let resp = if behind {
            resp.on_hover_text(crate::i18n::tr("Its shapes have changed since it was calculated. Use Recalculate when you're ready."))
        } else {
            resp
        };
        if resp.clicked() {
            work.selection.toolpath = Some(i);
        }
        if resp.double_clicked() {
            *clicked_edit = Some(i);
        }
        resp.context_menu(|ui| toolpath_group_menu(work, ui, i));
    }
}

impl View2dState {
    /// A sheet's line in the toolpath list: its name and how many toolpaths it has, open when it's
    /// the sheet shown; a click shows it. True when it's the one shown.
    fn sheet_header(&mut self, work: &mut Work, model3d: &mut Model3d, ui: &mut Ui, k: usize) -> bool {
        let active = k == work.doc.active_sheet as usize;
        let count = work.doc.toolpaths.iter().filter(|t| t.sheet as usize == k).count();
        let name = work.doc.sheets().name(k);
        let resp = ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(14.0, 20.0), Sense::hover());
            let c = r.center();
            let pts = if active {
                vec![c + vec2(-4.0, -2.0), c + vec2(4.0, -2.0), c + vec2(0.0, 3.0)]
            } else {
                vec![c + vec2(-2.0, -4.0), c + vec2(3.0, 0.0), c + vec2(-2.0, 4.0)]
            };
            ui.painter().add(egui::Shape::convex_polygon(pts, if active { ACCENT } else { MUTED() }, Stroke::NONE));
            let label =
                ui.add(egui::Label::new(RichText::new(&name).strong().color(if active { ACCENT } else { TEXT() })).sense(Sense::click()));
            ui.label(RichText::new(format!("({count})")).size(12.0).color(MUTED()));
            label
        });
        let clicked = resp.inner.on_hover_text(crate::i18n::tr("Show this sheet and its toolpaths")).clicked();
        if clicked && !active {
            self.show_sheet(work, model3d, k);
        }
        active
    }
}

impl ToolpathListState {
    /// Another toolpath dragged over this line: where it would go, and its drop.
    fn toolpath_row_drop(&mut self, ui: &Ui, row: &egui::Response, i: usize, indent: f32) {
        // Another toolpath dragged over it: a line where it would go, above or below.
        if let Some(src) = row.dnd_hover_payload::<usize>() {
            if *src != i {
                let below = ui.input(|inp| inp.pointer.hover_pos()).is_some_and(|p| p.y > row.rect.center().y);
                let y = if below { row.rect.bottom() } else { row.rect.top() };
                ui.painter().line_segment([pos2(row.rect.left() + indent, y), pos2(row.rect.right(), y)], Stroke::new(2.0, ACCENT));
            }
        }
        if let Some(src) = row.dnd_release_payload::<usize>() {
            let below = ui.input(|inp| inp.pointer.interact_pos()).is_some_and(|p| p.y > row.rect.center().y);
            self.drop = Some((*src, crate::ui::toolpaths::tpgroups::TpDrop::Row { target: i, after: below }));
        }
    }
}

impl App {
    /// The toolpaths' panel. Returns where it is, if it's open.
    pub(crate) fn right_panel(&mut self, ui: &mut Ui) -> Option<Rect> {
        if self.layout.persona == Persona::Design {
            return None;
        }
        // In Machining the toolpath panel sits on the left, by the strip that opens it again.
        let on_left = self.layout.persona == Persona::Machining;
        if !self.machining.right_open {
            if !on_left {
                self.layout.collapsed_strip(&mut self.drawing, &mut self.machining, ui, false);
            }
            return None;
        }
        let wide = self.layout.panel_width(&self.drawing, &self.machining, PanelSide::Right, ui.ctx().content_rect().width());
        let panel = if on_left { egui::Panel::left("toolpaths-left") } else { egui::Panel::right("right") };
        let panel = panel.exact_size(wide).resizable(false).frame(Frame::new().fill(PANEL())).show(ui, |ui| {
            let whole = ui.max_rect();
            let header = Rect::from_min_size(whole.min, vec2(whole.width(), 22.0));
            self.layout.panel_header(&mut self.drawing, &mut self.machining, ui, header, crate::i18n::tr("Toolpaths"), false);
            let body = Rect::from_min_max(pos2(whole.left(), header.bottom()), whole.max);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body));
            match self.machining.right.clone() {
                RightMode::List => {
                    self.toolpath_ops(&mut child);
                    self.toolpath_list(&mut child);
                }
                RightMode::Op { op, editing, tab, error } => self.op_form(&mut child, *op, editing, tab, error),
                RightMode::Save => {
                    self.machining.save_form(&mut self.work, &mut self.model3d, &mut child);
                    self.toolpath_list(&mut child);
                }
                RightMode::Preview => {
                    self.preview_panel(&mut child);
                    self.toolpath_list(&mut child);
                }
                RightMode::Material(backup) => self.machining.material_form(&mut self.work, &mut self.model3d, &mut child, backup),
                RightMode::Machines => self.machining.machine_files.machines_panel(&mut self.work, &mut child),
            }
            icons::set_tint(None);
        });
        Some(panel.response.rect)
    }

    fn toolpath_list(&mut self, ui: &mut Ui) {
        let rect = ui.available_rect_before_wrap();
        ui.painter().line_segment([rect.left_top(), rect.right_top()], Stroke::new(3.0, LINE()));
        let width = rect.width();
        ui.add_space(6.0);
        Frame::new().inner_margin(Margin { left: 12, right: 2, top: 2, bottom: 2 }).show(ui, |ui| {
            ui.set_width(width - 14.0);
            toolpath_list_head(&mut self.work, ui);
            let r = ui.available_rect_before_wrap();
            ui.painter().line_segment([r.left_top(), r.right_top() - vec2(0.0, 0.0)], Stroke::new(1.0, LINE()));
            ui.add_space(4.0);
            if self.work.doc.sheets().count() < 2 && !self.work.doc.toolpaths.iter().any(|t| self.work.doc.side().has_toolpath(t)) {
                let rest = ui.available_rect_before_wrap();
                ui.painter().text(
                    rest.center(),
                    Align2::CENTER_CENTER,
                    crate::i18n::tr("No Toolpaths Created Yet"),
                    FontId::proportional(13.5),
                    MUTED(),
                );
                return;
            }
            let mut clicked_edit = None;
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                self.toolpath_sheets(ui, &mut clicked_edit);
            });
            if let Some((src, drop)) = self.machining.tp_list.drop.take() {
                drop_toolpath(&mut self.work, &mut self.model3d, src, drop);
            }
            if let Some(i) = clicked_edit {
                self.work.selection.toolpath = Some(i);
                self.machining.edit_toolpath(&mut self.work);
            }
        });
    }

    /// The toolpaths under their sheets, and the room under the list where one can be dropped.
    fn toolpath_sheets(&mut self, ui: &mut Ui, clicked_edit: &mut Option<usize>) {
        // Several sheets: a line for each, named after it, the one shown open with its toolpaths.
        let sheets = self.work.doc.sheets().count();
        for k in 0..sheets {
            if sheets > 1 && !self.drawing.view2d.sheet_header(&mut self.work, &mut self.model3d, ui, k) {
                continue;
            }
            if sheets > 1 && k != self.work.doc.active_sheet as usize {
                continue;
            }
            if sheets > 1 && !self.work.doc.toolpaths.iter().any(|t| self.work.doc.side().has_toolpath(t)) {
                ui.label(RichText::new(crate::i18n::tr("No Toolpaths Created Yet")).size(12.0).color(MUTED()));
            }
            self.machining.toolpath_rows(&mut self.work, &mut self.model3d, ui, clicked_edit);
        }
        // Dropped under the list: last, in no group.
        let rest = ui.allocate_response(vec2(ui.available_width(), ui.available_height().max(30.0)), Sense::hover());
        if rest.dnd_hover_payload::<usize>().is_some() {
            let y = rest.rect.top() + 1.0;
            ui.painter().line_segment([pos2(rest.rect.left() + 4.0, y), pos2(rest.rect.right(), y)], Stroke::new(2.0, ACCENT));
        }
        if let Some(src) = rest.dnd_release_payload::<usize>() {
            self.machining.tp_list.drop = Some((*src, crate::ui::toolpaths::tpgroups::TpDrop::End));
        }
    }
}

/// The list's head: showing or hiding them all, the title, and the buttons that move and group.
fn toolpath_list_head(work: &mut Work, ui: &mut Ui) {
    ui.horizontal(|ui| {
        let side = |d: &Doc, t: &Toolpath| d.side().has_toolpath(t);
        let all = work.doc.toolpaths.iter().any(|t| side(&work.doc, t))
            && work.doc.toolpaths.iter().filter(|t| side(&work.doc, t)).all(|t| t.visible);
        let mut toggle = all;
        if ui.checkbox(&mut toggle, "").on_hover_text(crate::i18n::tr("Show or hide all toolpaths")).changed() {
            let doc = &mut work.doc;
            let (two, face) = (doc.job.two_sided, doc.active_face);
            for t in doc.toolpaths.iter_mut().filter(|t| !two || t.face == face) {
                t.visible = toggle;
            }
        }
        // A two-sided job lists one side's toolpaths, and says which.
        let title = match (work.doc.job.two_sided, work.doc.active_face) {
            (false, _) => crate::i18n::tr("Toolpaths").to_string(),
            (true, 0) => crate::i18n::tr("Toolpaths (Top)").to_string(),
            (true, _) => crate::i18n::tr("Toolpaths (Bottom)").to_string(),
        };
        let r = bold_sized(ui, &title, 13.5, TEXT());
        label_widget(&r, &title);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let some = work.selection.toolpath.is_some_and(|i| i > 0);
            if icon_button(ui, Icon::Up, crate::i18n::tr("Move toolpath up"), some, false).clicked() {
                if let Some(i) = work.selection.toolpath {
                    work.checkpoint();
                    work.doc.toolpaths.swap(i, i - 1);
                    work.selection.toolpath = Some(i - 1);
                    tidy_toolpath_groups(work);
                }
            }
            // Only toolpaths with the same tool make a group.
            let any = work.doc.toolpaths.iter().any(|t| t.visible && work.doc.side().has_toolpath(t))
                && work.doc.toolpath_groups().visible_share_a_tool();
            let resp = icon_button(ui, Icon::TpGroup, crate::i18n::tr("Group the visible toolpaths"), any, false);
            if !any {
                resp.on_disabled_hover_text(crate::i18n::tr("The visible toolpaths must all use the same tool to make a group."));
            } else if resp.clicked() {
                group_visible_toolpaths(work);
            }
        });
    });
}

/// Its allowance, when it leaves some (or cuts past the line), in plain sight.
fn allowance_badge(doc: &Doc, ui: &mut Ui, i: usize) {
    // Its allowance, when it leaves some (or cuts past the line), in plain sight.
    let op = &doc.toolpaths[i].op;
    if let Some(on) = allowance_on(op).filter(|_| op.allowance.abs() > crate::geom::NIL) {
        let unit = doc.job.unit();
        let badge = ui.label(RichText::new(allowance_short(op.allowance, unit)).size(11.5).color(ACCENT));
        badge.on_hover_text(tf!("Allowance: {}", allowance_says(op.allowance, on, unit)));
    }
}

/// Its tool, the row of the tool list it uses, after its name, cut to the room left.
fn tool_badge(doc: &Doc, ui: &mut Ui, i: usize) {
    let tool = &doc.toolpaths[i].op.tool;
    let name = if tool.name.trim().is_empty() { tool.label() } else { tool.name.trim().to_string() };
    let room = ui.available_width();
    if room < 24.0 {
        return;
    }
    let mut job = egui::text::LayoutJob::simple_singleline(name.clone(), FontId::proportional(11.5), MUTED());
    job.wrap = egui::text::TextWrapping::truncate_at_width(room);
    let galley = ui.painter().layout_job(job);
    let (rect, resp) = ui.allocate_exact_size(galley.size(), Sense::hover());
    ui.painter().galley(rect.min, galley, MUTED());
    let others = doc.toolpaths_using(tool.id).saturating_sub(1);
    let hover = if others == 0 {
        tf!("Tool: {}", name)
    } else {
        tn!(others, "Tool: {} (also used by {} other toolpath)", "Tool: {} (also used by {} other toolpaths)", name, others)
    };
    resp.on_hover_text(hover);
}

/// The board as layers in the carve preview: plain, a painted top, or plies, each layer's
/// thickness and colour. Burin's own extra.
pub(super) fn board_layers_card(doc: &mut Doc, ui: &mut Ui) {
    let unit = doc.job.unit();
    let thickness = doc.job.thickness();
    let layers = &mut doc.job.layers;
    board_kind_pills(ui, layers, thickness);
    if layers.kind == LayerKind::Plain {
        return;
    }
    if layers.kind == LayerKind::Backlit {
        backlit_fields(ui, layers, unit);
        return;
    }
    explain(
        ui,
        if layers.kind == LayerKind::Painted { Pic::BoardPainted } else { Pic::BoardLaminated },
        if layers.kind == LayerKind::Painted {
            crate::i18n::tr("Coats on top of the board, from the top down: the carving shows the wood wherever it cuts through them. Burin's own extra.")
        } else {
            crate::i18n::tr("Layers that repeat all the way down, from the top: each cut shows the layer it reaches. Burin's own extra.")
        },
    );
    coat_rows(ui, layers, thickness, unit);
}

/// What the board is made of: one material, painted, plies, or lit from behind.
fn board_kind_pills(ui: &mut Ui, layers: &mut BoardLayers, thickness: f64) {
    let chosen = match layers.kind {
        LayerKind::Plain => 0,
        LayerKind::Painted => 1,
        LayerKind::Laminated => 2,
        LayerKind::Backlit => 3,
    };
    ui.label(RichText::new(crate::i18n::tr("The board")).size(12.0).color(MUTED()));
    if let Some(k) = pictured_pills(
        ui,
        &[
            (Some(Pic::BoardPlain), crate::i18n::tr("one material")),
            (Some(Pic::BoardPainted), crate::i18n::tr("painted")),
            (Some(Pic::BoardLaminated), crate::i18n::tr("plies")),
            (Some(Pic::BoardBacklit), crate::i18n::tr("lit from behind")),
        ],
        chosen,
    ) {
        *layers = match k {
            1 if layers.kind != LayerKind::Painted => BoardLayers::painted(thickness),
            2 if layers.kind != LayerKind::Laminated => BoardLayers::laminated(thickness),
            3 if layers.kind != LayerKind::Backlit => BoardLayers::backlit(thickness),
            0 => BoardLayers::default(),
            _ => layers.clone(),
        };
    }
}

/// A board lit from behind: the lamp and how much light gets through.
fn backlit_fields(ui: &mut Ui, layers: &mut BoardLayers, unit: &str) {
    explain(
        ui,
        Pic::BoardBacklit,
        crate::i18n::tr("A lamp behind the board, as a lithophane is seen: thin spots glow, thick ones stay dark. Burin's own extra."),
    );
    if let Some(lamp) = layers.coats.first_mut() {
        ui.horizontal(|ui| {
            ui.label(crate::i18n::tr("Lamp"));
            ui.color_edit_button_srgb(&mut lamp.colour);
        });
        ui.label(crate::i18n::tr("Half the light gets through"));
        ui.horizontal(|ui| {
            crate::ui::number(ui, &mut lamp.thickness, 54.0);
            lamp.thickness = lamp.thickness.max(0.0);
            ui.label(unit);
        });
    }
}

/// The board's layers from the top down, each with its colour and thickness.
fn coat_rows(ui: &mut Ui, layers: &mut BoardLayers, thickness: f64, unit: &str) {
    let mut gone = None;
    for (i, coat) in layers.coats.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.color_edit_button_srgb(&mut coat.colour);
            crate::ui::number(ui, &mut coat.thickness, 54.0);
            coat.thickness = coat.thickness.max(0.0);
            ui.label(unit);
            if ui.small_button("×").on_hover_text(crate::i18n::tr("Remove this layer")).clicked() {
                gone = Some(i);
            }
        });
    }
    if let Some(i) = gone.filter(|_| layers.coats.len() > 1) {
        layers.coats.remove(i);
    }
    if worded_button(ui, true, Icon::Layer, crate::i18n::tr("Add a layer")).clicked() {
        let last = layers.coats.last().copied().unwrap_or(Coat { thickness: thickness / 20.0, colour: [200, 200, 200] });
        layers.coats.push(Coat { colour: last.colour.map(|v| 255 - v), ..last });
    }
}
