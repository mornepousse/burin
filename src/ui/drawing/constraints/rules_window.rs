//! The window listing the drawing's rules: what each ties, its value, removing it.

use super::constraint::Constraint;
use super::kind::{relation_icon, Kind};
use crate::geom::{self};
use crate::ui::app::*;
use crate::ui::drawing::types::Elem;
use crate::ui::icons::{self, Icon};
use crate::ui::theme;
use crate::ui::worded_button;
use egui::{vec2, Color32};

impl App {
    /// How defined the drawing is, in words.
    pub(crate) fn definition_text(&self) -> Option<(String, Color32)> {
        if self.doc.constraints.is_empty() {
            return None;
        }
        if self.rules.conflict {
            return Some((crate::i18n::tr("Over defined: the rules disagree").into(), theme::ERROR));
        }
        let open = self.rules.defined.values().filter(|fully| !**fully).count();
        Some(if open == 0 && !self.rules.defined.is_empty() {
            (crate::i18n::tr("Fully defined").into(), Color32::from_rgb(120, 214, 140))
        } else {
            (tf!("Under defined: {open} shape(s) can still move"), Color32::from_rgb(120, 170, 250))
        })
    }

    /// A shape's short name, as the rules list gives it: its kind and its number among those of
    /// that kind ("Rectangle 1", "Circle 2", "Line 3").
    pub(crate) fn shape_label(&self, id: u64) -> String {
        let kind_of = |v: &Vector| -> &'static str {
            match &v.prim {
                Prim::Circle { .. } => crate::i18n::tr("Circle"),
                Prim::Ellipse { .. } => crate::i18n::tr("Ellipse"),
                Prim::Rect { .. } => crate::i18n::tr("Rectangle"),
                Prim::Polygon { .. } => crate::i18n::tr("Polygon"),
                Prim::Star { .. } => crate::i18n::tr("Star"),
                Prim::Arc { .. } => crate::i18n::tr("Arc"),
                Prim::Text { .. } => crate::i18n::tr("Text"),
                Prim::Bezier { .. } => crate::i18n::tr("Curve"),
                _ if v.paths.first().is_some_and(|p| p.closed) => crate::i18n::tr("Shape"),
                _ => crate::i18n::tr("Line"),
            }
        };
        let Some(v) = self.doc.vectors.iter().find(|v| v.id == id) else { return "?".into() };
        let kind = kind_of(v);
        let number = self.doc.vectors.iter().take_while(|w| w.id != id).filter(|w| kind_of(w) == kind).count() + 1;
        format!("{kind} {number}")
    }

    /// What a rule ties, in words: "Rectangle 1, side 2 · Circle 1, centre".
    fn rule_targets(&self, c: &Constraint) -> String {
        let part = |e: &Elem| -> String {
            let shape = self.shape_label(e.vector());
            match e {
                Elem::Node { node, .. } => tf!("{}, point {}", shape, node + 1),
                Elem::Seg { seg, .. } => {
                    // A line of one side is just the line.
                    let sides = self
                        .doc
                        .vectors
                        .iter()
                        .find(|v| v.id == e.vector())
                        .map_or(0, |v| v.paths.first().map_or(0, |p| p.segments().count()));
                    if sides <= 1 {
                        shape
                    } else {
                        tf!("{}, side {}", shape, seg + 1)
                    }
                }
                Elem::Centre { .. } => tf!("{}, centre", shape),
                Elem::Round { .. } => shape,
            }
        };
        c.items.iter().map(part).collect::<Vec<_>>().join(" · ")
    }

    /// The rules of the drawing in their own window: what each ties, their values, removing them.
    pub(crate) fn rules_window(&mut self, ctx: &egui::Context) {
        if !self.rules.open {
            return;
        }
        let mut open = true;
        let view = self.view_rect;
        let _ = view;
        let at = self.beside_card(ctx);
        let title = tf!("Rules in this drawing ({})", self.doc.constraints.iter().filter(|c| c.kind != Kind::Keep).count());
        egui::Window::new(title)
            .id(egui::Id::unique("rules-window"))
            .open(&mut open)
            .collapsible(true)
            .resizable(true)
            .default_width(300.0)
            .pivot(egui::Align2::RIGHT_TOP)
            .default_pos(at)
            .show(ctx, |ui| {
                self.rules_list(ui);
            });
        if !open {
            self.rules.open = false;
            self.rules.hover = None;
        }
    }

    fn rules_list(&mut self, ui: &mut egui::Ui) {
        let unit = self.doc.job.unit();
        let mut list_hover = None;
        let mut remove = None;
        let mut changed = false;
        if self.rules.conflict {
            ui.colored_label(theme::ERROR, crate::i18n::tr("These rules can't all be met."));
        }
        if self.doc.constraints.is_empty() {
            ui.label(
                egui::RichText::new(crate::i18n::tr("None yet. Pick a rule above, then click on the drawing."))
                    .size(11.5)
                    .color(theme::MUTED()),
            );
        }
        // Dimensions first: those are the numbers worth reaching for.
        let mut order: Vec<usize> = (0..self.doc.constraints.len()).filter(|i| self.doc.constraints[*i].kind != Kind::Keep).collect();
        order.sort_by_key(|i| !self.doc.constraints[*i].kind.has_value());
        if !order.is_empty() {
            egui::Frame::new().fill(theme::INPUT()).corner_radius(6).inner_margin(egui::Margin::symmetric(4, 3)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::ScrollArea::vertical().max_height(420.0).id_salt("rule_list").show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    let mut heading: Option<bool> = None;
                    for i in order {
                        // The measures first, then the relations, each under its heading.
                        let valued = self.doc.constraints[i].kind.has_value();
                        if heading != Some(valued) {
                            heading = Some(valued);
                            let title = if valued { crate::i18n::tr("Measures") } else { crate::i18n::tr("Relations") };
                            ui.label(egui::RichText::new(title).size(11.0).strong().color(theme::MUTED()));
                        }
                        let on = self.rules.selected == Some(i) || self.rules.hover == Some(i);
                        let row = egui::Frame::new()
                            .fill(if on { theme::ACCENT_SOFT() } else { Color32::TRANSPARENT })
                            .corner_radius(4)
                            .inner_margin(egui::Margin::symmetric(3, 1))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    let kind = self.doc.constraints[i].kind;
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    let (r, _) = ui.allocate_exact_size(vec2(16.0, 18.0), egui::Sense::hover());
                                    icons::paint(ui.painter(), r, relation_icon(kind), true);
                                    if ui.add(egui::Label::new(kind.name()).sense(egui::Sense::click())).clicked() {
                                        self.rules.selected = if self.rules.selected == Some(i) { None } else { Some(i) };
                                    }
                                    if kind.has_value() {
                                        // Shown as seen (an angle at its corner), kept as the rule counts it.
                                        let rule = self.doc.constraints[i].clone();
                                        let mut shown = self.shown_value(&rule);
                                        let mut formula = rule.formula.clone();
                                        if crate::ui::number_formula(ui, &mut shown, &mut formula, 48.0) {
                                            let value = self.rule_value(&rule, shown);
                                            let c = &mut self.doc.constraints[i];
                                            c.value = value;
                                            c.formula = formula;
                                            changed = true;
                                            self.dim.anchor = self.doc.constraints[i].items.last().copied();
                                        }
                                        ui.label(egui::RichText::new(if kind == Kind::Angle { "deg" } else { unit }).color(theme::MUTED()));
                                    }
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        let (r, response) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::click());
                                        icons::paint(ui.painter(), r.shrink(1.0), Icon::Trash, response.hovered());
                                        crate::ui::label_widget(&response, &tf!("Remove rule {}", i + 1));
                                        if response.on_hover_text(crate::i18n::tr("Remove this rule")).clicked() {
                                            remove = Some(i);
                                        }
                                    });
                                });
                                // What it ties, under its name.
                                let targets = self.rule_targets(&self.doc.constraints[i]);
                                ui.horizontal(|ui| {
                                    ui.add_space(20.0);
                                    ui.add(egui::Label::new(egui::RichText::new(targets).size(11.0).color(theme::MUTED())).wrap());
                                });
                            });
                        if ui.rect_contains_pointer(row.response.rect) {
                            list_hover = Some(i);
                        }
                    }
                });
            });
        }
        if !self.doc.constraints.is_empty() && worded_button(ui, true, Icon::Trash, crate::i18n::tr("Remove All Rules")).clicked() {
            self.checkpoint();
            self.doc.constraints.clear();
            self.rules.selected = None;
        }
        self.rules.hover = list_hover;
        if let Some(i) = remove {
            self.remove_rule(i);
        }
        if changed {
            self.rules.failed_print = None;
            for c in &mut self.doc.constraints {
                if c.kind.has_value() && c.kind != Kind::Angle {
                    c.value = c.value.max(geom::NEAR);
                }
            }
        }
    }
}
