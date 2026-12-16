//! The persona switch, the section rails and the left panel frame with its header and collapsed strip.

use crate::ui::drawing::measure::panel;
use crate::ui::drawing::pencil;
use crate::ui::icons::{self, Icon};
use crate::ui::theme::{self, ACCENT, CARD, CHROME, LINE, MUTED, PANEL, TEXT};
use crate::ui::*;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Frame, Rect, Sense, Stroke, StrokeKind, Ui};

/// In a panel narrower than this, in points, the tools stand closer to its sides.
const TOOLS_CLOSE_BELOW: f32 = 170.0;

impl WindowLayout {
    /// Shows one workspace and puts the other's panels away.
    pub(super) fn set_persona(&mut self, drawing: &mut DrawingBoard, machining: &mut Machining, persona: Persona) {
        if self.persona != persona {
            drawing.view2d.camera.auto_fit = true;
        }
        self.persona = persona;
        match persona {
            Persona::Design => self.left_open = true,
            Persona::Machining => machining.right_open = true,
            Persona::Both => {}
        }
    }

    /// Goes to the workspace that what was just opened belongs to: a toolpath's form, the
    /// preview or the material to Machining; a drawing form or the job's setup to Design.
    pub(super) fn follow_persona(&mut self, drawing: &mut DrawingBoard, machining: &mut Machining) {
        let right = match machining.right {
            RightMode::List => 0,
            RightMode::Op { .. } => 1,
            RightMode::Preview => 2,
            RightMode::Material(_) => 3,
            RightMode::Save => 4,
            RightMode::Machines => 5,
        };
        let left = match drawing.in_hand.form {
            LeftForm::Job { .. } => 2,
            LeftForm::Draw(_) | LeftForm::Xform(_) | LeftForm::Shape(_) | LeftForm::Trace(_) | LeftForm::Relief(_) => 1,
            _ => 0,
        };
        let (was_right, was_left) = (self.persona_seen.0, self.persona_seen.1);
        self.persona_seen = (right, left);
        if self.persona == Persona::Both {
            return;
        }
        if right != was_right && right != 0 {
            self.set_persona(drawing, machining, Persona::Machining);
        } else if left != was_left && left != 0 {
            self.set_persona(drawing, machining, Persona::Design);
        }
    }

    /// The two workspace buttons, at the far left as in Affinity.
    pub(super) fn persona_switch(&mut self, drawing: &mut DrawingBoard, machining: &mut Machining, ui: &mut Ui) {
        let both = [
            (Persona::Design, Icon::Curve, crate::i18n::tr("Design"), crate::i18n::tr("Draw and model: shapes, text, 3D")),
            (Persona::Machining, Icon::TpPocket, crate::i18n::tr("Machining"), crate::i18n::tr("Toolpaths, preview and machine files")),
        ];
        let (outer, _) = ui.allocate_exact_size(vec2(0.0, 26.0), Sense::hover());
        let mut x = outer.left();
        let mut rects = Vec::new();
        for (_, _, label, _) in both {
            let w = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(12.5), TEXT()).size().x + 34.0;
            rects.push(Rect::from_min_size(pos2(x, outer.top()), vec2(w, 26.0)));
            x += w;
        }
        let whole = Rect::from_min_max(rects[0].min, rects[rects.len() - 1].max);
        ui.allocate_rect(whole, Sense::hover());
        ui.painter().rect(whole, 7.0, CARD(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
        for ((persona, icon, label, tip), r) in both.into_iter().zip(rects) {
            let resp = ui.interact(r, ui.scope_id().with(("persona", label)), Sense::click()).on_hover_text(tip);
            let on = self.persona == persona;
            // Each workspace in its own colour: drawing in the logo's orange, machining in the gold of its top.
            let hue = if persona == Persona::Machining { theme::HUE_AMBER() } else { theme::HUE_ORANGE() };
            if on {
                ui.painter().rect_filled(r.shrink(2.0), 5.0, theme::hue_soft(hue));
                ui.painter().rect_stroke(r.shrink(2.0), 5.0, Stroke::new(1.0, hue.gamma_multiply(0.6)), StrokeKind::Inside);
            } else if resp.hovered() {
                ui.painter().rect_filled(r.shrink(2.0), 5.0, LINE());
            }
            icons::set_tint(Some(hue));
            icons::paint(ui.painter(), Rect::from_center_size(pos2(r.left() + 15.0, r.center().y), vec2(18.0, 18.0)), icon, true);
            icons::set_tint(None);
            ui.painter().text(
                pos2(r.left() + 27.0, r.center().y),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(12.5),
                if on && !theme::light() { Color32::WHITE } else { TEXT() },
            );
            label_widget(&resp, label);
            if resp.clicked() {
                self.set_persona(drawing, machining, persona);
            }
        }
    }

    /// The sections of the left panel as a strip of icons along the window's edge, as drawing
    /// programs such as Affinity keep theirs, rather than tabs under the panel. Clicking the open
    /// one folds the panel away; any other opens it there. Burin's own.
    fn section_rail(&mut self, drawing: &mut DrawingBoard, machining: &mut Machining, ui: &mut Ui) {
        if self.persona == Persona::Machining {
            machining_rail(self, machining, ui);
            return;
        }
        egui::Panel::left("rail").exact_size(RAIL_W).resizable(false).frame(Frame::new().fill(CHROME())).show(ui, |ui| {
            let whole = ui.max_rect();
            let specs = [
                (LeftTab::Drawing, Icon::Curve, crate::i18n::tr("Draw"), theme::HUE_ORANGE()),
                (LeftTab::Modeling, Icon::Dome, crate::i18n::tr("3D Model"), theme::HUE_AMBER()),
                (LeftTab::Clipart, Icon::ImportModel, crate::i18n::tr("Library"), theme::HUE_VIOLET()),
                (LeftTab::Layers, Icon::Layer, crate::i18n::tr("Layers"), theme::HUE_BLUE()),
                (LeftTab::Make, Icon::Make, crate::i18n::tr("Make"), theme::HUE_GREEN()),
            ];
            let mut y = whole.top() + 8.0;
            for (tab, icon, label, hue) in specs {
                let r = Rect::from_min_size(pos2(whole.left() + 4.0, y), vec2(RAIL_W - 8.0, RAIL_W - 8.0));
                let resp = ui.interact(r, ui.make_persistent_id(("rail", label)), Sense::click());
                let active = self.left_open && self.left_tab == tab;
                if active {
                    ui.painter().rect_filled(r, 8.0, theme::hue_soft(hue));
                    ui.painter().line_segment(
                        [pos2(whole.left() + 1.0, r.top() + 6.0), pos2(whole.left() + 1.0, r.bottom() - 6.0)],
                        Stroke::new(3.0, hue),
                    );
                } else if resp.hovered() {
                    ui.painter().rect_filled(r, 8.0, theme::BUTTON());
                }
                icons::set_tint(Some(hue));
                icons::paint(ui.painter(), r.shrink(7.0), icon, true);
                icons::set_tint(None);
                label_widget(&resp, label);
                let resp = resp.on_hover_text(label);
                if resp.clicked() {
                    if active {
                        self.left_open = false;
                    } else {
                        self.left_open = true;
                        self.left_tab = tab;
                        drawing.in_hand.close_form();
                    }
                }
                y += RAIL_W - 4.0;
            }
        });
    }

    pub(super) fn collapsed_strip(&mut self, drawing: &mut DrawingBoard, machining: &mut Machining, ui: &mut Ui, left: bool) {
        let panel = if left { egui::Panel::left("left_strip") } else { egui::Panel::right("right_strip") };
        let label = if left { crate::i18n::tr("Draw") } else { crate::i18n::tr("Toolpaths") };
        panel.exact_size(22.0).resizable(false).frame(Frame::new().fill(CHROME())).show(ui, |ui| {
            let r = ui.max_rect();
            let tab = Rect::from_min_size(r.min + vec2(1.0, 6.0), vec2(20.0, 70.0));
            let resp = ui.interact(tab, ui.scope_id().with("open"), Sense::click());
            ui.painter().rect(tab, 4.0, CARD(), Stroke::NONE, StrokeKind::Inside);
            let galley = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(12.0), TEXT());
            let at = tab.left_top() + vec2(16.0, 6.0);
            ui.painter().add(egui::epaint::TextShape::new(at, galley, TEXT()).with_angle(std::f32::consts::FRAC_PI_2));
            label_widget(&resp, label);
            if resp.clicked() {
                if left {
                    self.left_open = true;
                } else {
                    machining.right_open = true;
                }
                drawing.view2d.camera.auto_fit = true;
            }
        });
    }

    pub(super) fn panel_header(
        &mut self,
        drawing: &mut DrawingBoard,
        machining: &mut Machining,
        ui: &Ui,
        rect: Rect,
        title: &str,
        left: bool,
    ) {
        // In a panel too narrow for it, the title gives way: the strip of icons shows which tab it is.
        let galley = ui.painter().layout_no_wrap(title.to_string(), FontId::proportional(12.5), TEXT());
        if galley.size().x + 12.0 < rect.width() - 36.0 {
            ui.painter().galley(pos2(rect.left() + 12.0, rect.center().y - galley.size().y / 2.0), galley, TEXT());
        }
        let b = Rect::from_center_size(pos2(rect.right() - 26.0, rect.center().y), vec2(16.0, 16.0));
        let name = if left {
            crate::i18n::tr("Hide left panel")
        } else if self.persona == Persona::Machining {
            crate::i18n::tr("Hide the toolpath panel")
        } else {
            crate::i18n::tr("Hide right panel")
        };
        let resp = ui.interact(b, ui.scope_id().with(name), Sense::click()).on_hover_text(name);
        icons::paint(ui.painter(), b, Icon::Collapse, true);
        icons::paint(ui.painter(), Rect::from_center_size(pos2(rect.right() - 9.0, rect.center().y), vec2(12.0, 12.0)), Icon::Pin, true);
        label_widget(&resp, name);
        if resp.clicked() {
            if left {
                self.left_open = false;
            } else {
                machining.right_open = false;
            }
            drawing.view2d.camera.auto_fit = true;
        }
    }
}

impl App {
    /// The left panel, after its strip of icons. Returns where it is, if it's open.
    pub(super) fn left_panel(&mut self, ui: &mut Ui) -> Option<Rect> {
        self.layout.section_rail(&mut self.drawing, &mut self.machining, ui);
        if self.layout.persona == Persona::Machining || !self.layout.left_open {
            return None;
        }
        let wide = self.layout.panel_width(&self.drawing, &self.machining, PanelSide::Left, ui.ctx().content_rect().width());
        let job_open = matches!(self.drawing.in_hand.form, LeftForm::Job { .. });
        let panel = egui::Panel::left("left").exact_size(wide).resizable(false).frame(Frame::new().fill(PANEL())).show(ui, |ui| {
            let whole = ui.max_rect();
            if job_open {
                self.layout.paint_ornament(ui, whole, whole.top() + 660.0);
                let inner = whole.shrink2(vec2(10.0, 8.0));
                let mut body = ui.new_child(egui::UiBuilder::new().max_rect(inner));
                self.job_setup(&mut body);
                return;
            }
            let header = Rect::from_min_size(whole.min, vec2(whole.width(), 22.0));
            let body = Rect::from_min_max(pos2(whole.left(), header.bottom()), whole.max);
            let title = left_title(self.layout.left_tab);
            self.layout.panel_header(&mut self.drawing, &mut self.machining, ui, header, title, true);
            let side = if body.width() < TOOLS_CLOSE_BELOW { 6.0 } else { 10.0 };
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body.shrink2(vec2(side, 6.0))));
            egui::ScrollArea::vertical().auto_shrink(false).show(&mut child, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                let form_open = matches!(
                    self.drawing.in_hand.form,
                    LeftForm::Draw(_) | LeftForm::Xform(_) | LeftForm::Shape(_) | LeftForm::Trace(_) | LeftForm::Relief(_)
                );
                if form_open {
                    self.left_form(ui);
                } else if self.drawing.in_hand.tool == Tool2::Measure
                    && self.layout.drawing_here()
                    && self.layout.left_tab == LeftTab::Drawing
                {
                    panel::measure_panel(&mut self.drawing, &mut self.work, ui);
                } else if self.drawing.in_hand.tool == Tool2::Pencil
                    && self.layout.drawing_here()
                    && self.layout.left_tab == LeftTab::Drawing
                {
                    pencil::pencil_panel(&mut self.drawing, &mut self.work, ui);
                } else if self.drawing.in_hand.tool == Tool2::Nodes
                    && self.layout.drawing_here()
                    && self.layout.left_tab == LeftTab::Drawing
                {
                    self.drawing.nodes_panel(&mut self.work, &self.shape_windows.curve_fit, ui);
                } else {
                    match self.layout.left_tab {
                        LeftTab::Drawing => self.drawing_tab(ui),
                        LeftTab::Modeling => self.modeling_tab(ui),
                        LeftTab::Clipart => self.clipart_tab(ui),
                        LeftTab::Layers => self.layers_tab(ui),
                        LeftTab::Make => {
                            if let Some(placed) = self.shape_windows.make_tab(ui, &mut self.work) {
                                self.machining.cut_out_placed(&mut self.work, &mut self.drawing, &placed);
                            }
                        }
                    }
                }
            });
            icons::set_tint(None);
        });
        Some(panel.response.rect)
    }
}

/// A flat tab: the chosen one is lifted onto a card with an accent underline.
pub(super) fn side_tab(ui: &Ui, rect: Rect, label: &str, active: bool) -> egui::Response {
    let resp = ui.interact(rect, ui.make_persistent_id(("tab", label)), Sense::click());
    if active {
        ui.painter().rect_filled(rect, CornerRadius { nw: 5, ne: 5, sw: 0, se: 0 }, CARD());
        ui.painter().line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(2.0, ACCENT));
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius { nw: 5, ne: 5, sw: 0, se: 0 }, theme::BUTTON());
    }
    let colour = if active || resp.hovered() { TEXT() } else { MUTED() };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, FontId::proportional(12.5), colour);
    label_widget(&resp, label);
    resp
}

/// The icon for a group of keyboard shortcuts.
pub(super) fn section_icon(section: &str) -> Icon {
    match section {
        "Files" => Icon::Doc,
        "Shapes" => Icon::Circle,
        "Editing" => Icon::Edit,
        "Groups" => Icon::Group,
        "Pieces" => Icon::MakePiece,
        "Mirror and turn" => Icon::Mirror,
        "Tools" => Icon::Tools,
        _ => Icon::ViewFit,
    }
}

/// The same strip in Machining, for the toolpath panel that sits on the left there: the list,
/// the preview, the CNC machines and saving machine files.
fn machining_rail(layout: &mut WindowLayout, machining: &mut Machining, ui: &mut Ui) {
    egui::Panel::left("rail").exact_size(RAIL_W).resizable(false).frame(Frame::new().fill(CHROME())).show(ui, |ui| {
        let whole = ui.max_rect();
        let specs = [
            (0, Icon::TpPocket, crate::i18n::tr("Toolpath list"), theme::HUE_AMBER()),
            (1, Icon::Preview, crate::i18n::tr("Toolpath preview"), theme::HUE_BLUE()),
            (3, Icon::Machine, crate::i18n::tr("CNC machines"), theme::HUE_VIOLET()),
            (2, Icon::SaveTp, crate::i18n::tr("Machine files"), theme::HUE_GREEN()),
        ];
        let showing = match machining.right {
            RightMode::Preview => 1,
            RightMode::Save => 2,
            RightMode::Machines => 3,
            _ => 0,
        };
        let mut y = whole.top() + 8.0;
        for (which, icon, label, hue) in specs {
            let r = Rect::from_min_size(pos2(whole.left() + 4.0, y), vec2(RAIL_W - 8.0, RAIL_W - 8.0));
            let resp = ui.interact(r, ui.make_persistent_id(("rail-machining", label)), Sense::click());
            let active = machining.right_open && showing == which;
            if active {
                ui.painter().rect_filled(r, 8.0, theme::hue_soft(hue));
                ui.painter().line_segment(
                    [pos2(whole.left() + 1.0, r.top() + 6.0), pos2(whole.left() + 1.0, r.bottom() - 6.0)],
                    Stroke::new(3.0, hue),
                );
            } else if resp.hovered() {
                ui.painter().rect_filled(r, 8.0, theme::BUTTON());
            }
            icons::set_tint(Some(hue));
            icons::paint(ui.painter(), r.shrink(7.0), icon, true);
            icons::set_tint(None);
            label_widget(&resp, label);
            let resp = resp.on_hover_text(label);
            if resp.clicked() {
                if active {
                    machining.right_open = false;
                } else {
                    machining.right_open = true;
                    match which {
                        1 => {
                            machining.right = RightMode::Preview;
                            layout.view3d = true;
                        }
                        2 => machining.right = RightMode::Save,
                        3 => machining.right = RightMode::Machines,
                        // Back to the list, unless a form is half filled in.
                        _ if !matches!(machining.right, RightMode::Op { .. } | RightMode::Material(_)) => machining.right = RightMode::List,
                        _ => {}
                    }
                }
            }
            y += RAIL_W - 4.0;
        }
    });
}

/// The left panel's title for each of its tabs.
fn left_title(tab: LeftTab) -> &'static str {
    match tab {
        LeftTab::Drawing => crate::i18n::tr("Draw"),
        LeftTab::Modeling => crate::i18n::tr("3D Model"),
        LeftTab::Clipart => crate::i18n::tr("Library"),
        LeftTab::Layers => crate::i18n::tr("Layers"),
        LeftTab::Make => crate::i18n::tr("Make"),
    }
}
