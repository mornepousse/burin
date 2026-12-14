//! The window listing the drawing's rules: what each ties, its value, removing it.

use super::{relation_icon, RulesState};
use crate::geom::{self};
use crate::project::constraints::Kind;
use crate::project::Doc;
use crate::ui::app::*;
use crate::ui::dialog::FitsTheScreen;
use crate::ui::icons::{self, Icon};
use crate::ui::{theme, worded_button};
use egui::{vec2, Color32};

/// What the person did in the list during this frame.
#[derive(Default)]
struct ListSaid {
    /// The row under the pointer.
    hover: Option<usize>,
    /// The rule whose bin was clicked.
    remove: Option<usize>,
    /// A value was typed.
    changed: bool,
}

impl RulesState {
    /// How defined the drawing is, in words.
    pub(in crate::ui) fn definition_text(&self, doc: &Doc) -> Option<(String, Color32)> {
        if doc.constraints.is_empty() {
            return None;
        }
        if self.conflict {
            return Some((crate::i18n::tr("Over defined: the rules disagree").into(), theme::ERROR));
        }
        let open = self.defined.values().filter(|fully| !**fully).count();
        Some(if open == 0 && !self.defined.is_empty() {
            (crate::i18n::tr("Fully defined").into(), Color32::from_rgb(120, 214, 140))
        } else {
            (
                tn!(open, "Under defined: {open} shape can still move", "Under defined: {open} shapes can still move"),
                Color32::from_rgb(120, 170, 250),
            )
        })
    }

    fn rules_list(&mut self, work: &mut Work, ui: &mut egui::Ui) {
        let unit = work.doc.job.unit();
        let mut said = ListSaid::default();
        if self.conflict {
            ui.colored_label(theme::ERROR, crate::i18n::tr("These rules can't all be met."));
        }
        if work.doc.constraints.is_empty() {
            ui.label(
                egui::RichText::new(crate::i18n::tr("None yet. Pick a rule above, then click on the drawing."))
                    .size(11.5)
                    .color(theme::MUTED()),
            );
        }
        // Dimensions first: those are the numbers worth reaching for.
        let mut order: Vec<usize> = (0..work.doc.constraints.len()).filter(|i| work.doc.constraints[*i].kind != Kind::Keep).collect();
        order.sort_by_key(|i| !work.doc.constraints[*i].kind.has_value());
        if !order.is_empty() {
            egui::Frame::new().fill(theme::INPUT()).corner_radius(6).inner_margin(egui::Margin::symmetric(4, 3)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::ScrollArea::vertical().max_height(420.0).id_salt("rule_list").show(ui, |ui| {
                    self.rule_rows(work, ui, order, unit, &mut said);
                });
            });
        }
        if !work.doc.constraints.is_empty() && worded_button(ui, true, Icon::Trash, crate::i18n::tr("Remove All Rules")).clicked() {
            work.checkpoint();
            work.doc.constraints.clear();
            self.selected = None;
        }
        self.hover = said.hover;
        if let Some(i) = said.remove {
            self.remove_rule(work, i);
        }
        if said.changed {
            self.failed_print = None;
            for c in &mut work.doc.constraints {
                if c.kind.has_value() && c.kind != Kind::Angle {
                    c.value = c.value.max(geom::NEAR);
                }
            }
        }
    }

    /// The rows of the list: the measures first, then the relations, each under its heading.
    fn rule_rows(&mut self, work: &mut Work, ui: &mut egui::Ui, order: Vec<usize>, unit: &str, said: &mut ListSaid) {
        ui.spacing_mut().item_spacing.y = 1.0;
        let mut heading: Option<bool> = None;
        for i in order {
            // The measures first, then the relations, each under its heading.
            let valued = work.doc.constraints[i].kind.has_value();
            if heading != Some(valued) {
                heading = Some(valued);
                let title = if valued { crate::i18n::tr("Measures") } else { crate::i18n::tr("Relations") };
                ui.label(egui::RichText::new(title).size(11.0).strong().color(theme::MUTED()));
            }
            let on = self.selected == Some(i) || self.hover == Some(i);
            let row = egui::Frame::new()
                .fill(if on { theme::ACCENT_SOFT() } else { Color32::TRANSPARENT })
                .corner_radius(4)
                .inner_margin(egui::Margin::symmetric(3, 1))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| self.rule_row(work, ui, i, unit, said));
                    // What it ties, under its name.
                    let targets = work.doc.constraints[i].targets(&work.doc);
                    ui.horizontal(|ui| {
                        ui.add_space(20.0);
                        ui.add(egui::Label::new(egui::RichText::new(targets).size(11.0).color(theme::MUTED())).wrap());
                    });
                });
            if ui.rect_contains_pointer(row.response.rect) {
                said.hover = Some(i);
            }
        }
    }

    /// One rule's line: its picture and name (a click chooses it), its value when it has one, and its bin.
    fn rule_row(&mut self, work: &mut Work, ui: &mut egui::Ui, i: usize, unit: &str, said: &mut ListSaid) {
        let kind = work.doc.constraints[i].kind;
        ui.spacing_mut().item_spacing.x = 4.0;
        let (r, _) = ui.allocate_exact_size(vec2(16.0, 18.0), egui::Sense::hover());
        icons::paint(ui.painter(), r, relation_icon(kind), true);
        if ui.add(egui::Label::new(kind.name()).sense(egui::Sense::click())).clicked() {
            self.selected = if self.selected == Some(i) { None } else { Some(i) };
        }
        if kind.has_value() && work.doc.constraints[i].driven {
            let shown = work.doc.constraints[i].shown_value(&work.doc);
            ui.label(format!("({})", crate::cam::toolpath::trim((shown * 10_000.0).round() / 10_000.0)))
                .on_hover_text(crate::i18n::tr("A reference: the other rules set it, and it follows the drawing."));
            ui.label(egui::RichText::new(if kind == Kind::Angle { "deg" } else { unit }).color(theme::MUTED()));
        } else if kind.has_value() {
            // Shown as seen (an angle at its corner), kept as the rule counts it.
            let rule = work.doc.constraints[i].clone();
            let mut shown = rule.shown_value(&work.doc);
            let mut formula = rule.formula.clone();
            if crate::ui::number_formula(ui, &mut shown, &mut formula, 48.0) {
                let value = rule.rule_value(&work.doc, shown);
                let c = &mut work.doc.constraints[i];
                c.value = value;
                c.formula = formula;
                said.changed = true;
                self.dim.anchor = work.doc.constraints[i].items.last().copied();
            }
            ui.label(egui::RichText::new(if kind == Kind::Angle { "deg" } else { unit }).color(theme::MUTED()));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (r, response) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::click());
            icons::paint(ui.painter(), r.shrink(1.0), Icon::Trash, response.hovered());
            crate::ui::label_widget(&response, &tf!("Remove rule {}", i + 1));
            if response.on_hover_text(crate::i18n::tr("Remove this rule")).clicked() {
                said.remove = Some(i);
            }
        });
    }

    /// The rules of the drawing in their own window: what each ties, their values, removing them.
    pub(in crate::ui) fn rules_window(&mut self, work: &mut Work, layout: &WindowLayout, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        let mut open = true;
        let view = layout.view_rect;
        let _ = view;
        let at = layout.beside_card(ctx);
        let title = tf!("Rules in this drawing ({})", work.doc.constraints.iter().filter(|c| c.kind != Kind::Keep).count());
        egui::Window::new(title)
            .id(egui::Id::unique("rules-window"))
            .open(&mut open)
            .collapsible(true)
            .resizable(true)
            .default_width(300.0)
            .pivot(egui::Align2::RIGHT_TOP)
            .default_pos(at)
            .show_fitting(ctx, |ui| {
                self.rules_list(work, ui);
            });
        if !open {
            self.open = false;
            self.hover = None;
        }
    }
}
