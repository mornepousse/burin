//! Dimensions: making one from what was clicked, and typing its value in the small box beside it.

use super::dim_parts::DimParts;
use super::RulesState;
use crate::formula::Context;
use crate::project::constraints::{
    dimension_for, first_dimension_scales, scale_to_dimension, solve, work_out_dimensions, DimMode, Edge, Kind, Pins,
};
use crate::project::Elem;
use crate::ui::app::*;
use crate::ui::drawing::canvas::View2dState;
use crate::ui::icons::Icon;
use crate::ui::{theme, worded_button};
use egui::{pos2, vec2};

/// The dimension being typed, and the one the right-click menu is about.
#[derive(Default)]
pub(crate) struct DimEdit {
    pub edit: Option<usize>,
    pub text: String,
    focus: bool,
    pub error: Option<String>,
    /// The dimension being typed was made a moment ago: cancelling it takes it away.
    pub(super) just_made: bool,
    pub(super) anchor: Option<Elem>,
    /// The dimension the right-click menu is about.
    pub menu: Option<usize>,
    /// The first size of a drawing stretches only what it measures, instead of scaling the drawing.
    pub stretch_only: bool,
}

impl DimEdit {
    /// Remembers which end of a dimension stays put when its value changes.
    /// The last thing picked for a rule stays put; the others move to meet it.
    fn anchor_dimension(&mut self, work: &Work, i: usize) {
        // The sheet stays put by itself, so a dimension from it moves the shape.
        self.anchor = work.doc.constraints.get(i).and_then(|c| c.items.iter().find(|e| e.on_sheet()).or(c.items.last()).copied());
    }

    /// Starts typing a new value for a dimension.
    pub(in crate::ui) fn open_dimension(&mut self, work: &Work, i: usize) {
        self.just_made = false;
        if let Some(c) = work.doc.constraints.get(i) {
            self.edit = Some(i);
            self.stretch_only = false;
            let shown = c.shown_value(&work.doc);
            self.text =
                if c.formula.is_empty() { crate::cam::toolpath::trim((shown * 10_000.0).round() / 10_000.0) } else { c.formula.clone() };
            self.focus = true;
        }
    }

    /// Works out again the dimensions typed as sums, with `context`, and lets the drawing follow.
    /// Nothing changes when a sum breaks or the rules can't all be met; it says why.
    pub(in crate::ui) fn refresh_dimension_formulas(
        &self,
        work: &mut Work,
        view2d: &View2dState,
        context: &Context,
    ) -> Result<usize, String> {
        let pins = self.current_pins(work, view2d);
        work_out_dimensions(&mut work.doc, context, &pins)
    }

    /// Shows the box: the value being typed, why it was refused, and its two buttons. Gives
    /// whether the value is to be set (true) or left (false), and where the box is.
    fn dim_editor_box(&mut self, work: &Work, ctx: &egui::Context, kind: Kind, at: egui::Pos2) -> (Option<bool>, Option<egui::Rect>) {
        let unit = if kind == Kind::Angle { crate::i18n::tr("degrees") } else { work.doc.job.unit() };
        let mut done: Option<bool> = None;
        let shown = egui::Window::new(crate::i18n::tr("Modify")).title_bar(false).resizable(false).fixed_pos(at).show(ctx, |ui| {
            crate::ui::bold(ui, kind.name());
            ui.horizontal(|ui| {
                let edit = ui.add(egui::TextEdit::singleline(&mut self.text).desired_width(70.0));
                if self.focus {
                    edit.request_focus();
                    self.focus = false;
                }
                if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    done = Some(true);
                }
                ui.label(unit);
            });
            if self.edit.is_some_and(|i| first_dimension_scales(&work.doc, i).is_some()) {
                let mut whole = !self.stretch_only;
                ui.checkbox(&mut whole, crate::i18n::tr("Scale the whole drawing"))
                    .on_hover_text(crate::i18n::tr("The drawing has no size yet: this first one scales all of it, keeping its shape. Untick to stretch only what is measured."));
                self.stretch_only = !whole;
            }
            if let Some(why) = &self.error {
                ui.set_max_width(210.0);
                ui.colored_label(theme::ERROR, why);
            }
            ui.horizontal(|ui| {
                if ui.button(crate::i18n::tr("Set Value")).clicked() {
                    done = Some(true);
                }
                if ui.button(crate::i18n::tr("Keep As Is")).clicked() {
                    done = Some(false);
                }
            });
        });
        (done, shown.map(|w| w.response.rect))
    }
}

impl RulesState {
    /// Adds the dimension that suits what was clicked, then asks for its value.
    pub(in crate::ui) fn make_dimension(&mut self, work: &mut Work, picks: &[Elem], mode: DimMode) -> bool {
        let Some((kind, items)) = dimension_for(picks, mode) else {
            if picks.len() == 1 {
                work.notices.status = crate::i18n::tr("Pick a second point to measure to.").into();
            }
            return false;
        };
        if !self.add_constraint(work, kind, &items) {
            return false;
        }
        let i = work.doc.constraints.len() - 1;
        // A reference follows the drawing: there is no value to type.
        if work.doc.constraints[i].driven {
            return true;
        }
        self.dim.open_dimension(work, i);
        self.dim.just_made = true;
        true
    }

    /// The right-click menu of a dimension on the drawing.
    pub(in crate::ui::drawing) fn dimension_menu(&mut self, work: &mut Work, ui: &mut egui::Ui, i: usize) {
        let Some(c) = work.doc.constraints.get(i) else { return };
        ui.set_min_width(220.0);
        ui.label(egui::RichText::new(c.kind.name()).strong());
        if worded_button(ui, !c.driven, Icon::Edit, crate::i18n::tr("Change the value...")).clicked() {
            self.dim.open_dimension(work, i);
            ui.close();
        }
        if worded_button(ui, true, Icon::Trash, crate::i18n::tr("Remove this rule")).clicked() {
            self.remove_rule(work, i);
            ui.close();
        }
        self.edge_choices(work, ui, i);
    }

    /// For each circle a distance reaches: whether it meets its centre, near edge or far edge.
    fn edge_choices(&self, work: &mut Work, ui: &mut egui::Ui, i: usize) {
        let Some(c) = work.doc.constraints.get(i).cloned() else { return };
        for at in 0..c.items.len() {
            if !c.meets_a_circle(&work.doc, at) {
                continue;
            }
            ui.separator();
            let shape = work.doc.vectors.label(c.items[at].vector());
            ui.label(egui::RichText::new(tf!("Measured to {}:", shape)).size(11.5).color(theme::MUTED()));
            let now = c.edges.get(at).copied().unwrap_or_default();
            ui.horizontal(|ui| {
                for (edge, name) in [
                    (Edge::Centre, crate::i18n::tr("Centre")),
                    (Edge::Near, crate::i18n::tr("Near edge")),
                    (Edge::Far, crate::i18n::tr("Far edge")),
                ] {
                    if ui.selectable_label(now == edge, name).clicked() && now != edge {
                        self.set_edge(work, i, at, edge);
                    }
                }
            });
        }
    }

    /// Makes a distance meet a circle elsewhere: the drawing stays as it is, the value is read again.
    pub(in crate::ui) fn set_edge(&self, work: &mut Work, i: usize, at: usize, edge: Edge) {
        let Some(c) = work.doc.constraints.get(i) else { return };
        let mut changed = c.clone();
        changed.edges.resize(changed.items.len(), Edge::Centre);
        changed.edges[at] = edge;
        if changed.edges.iter().all(|e| *e == Edge::Centre) {
            changed.edges.clear();
        }
        changed.value = changed.measured(&work.doc);
        if !changed.driven && changed.value <= 0.0 {
            work.notices.status = crate::i18n::tr("The circles overlap there: a distance to that edge would be below zero.").into();
            return;
        }
        changed.formula.clear();
        work.checkpoint();
        work.doc.constraints[i] = changed;
    }

    /// Sets a dimension's value as shown (an angle as seen at its corner); the drawing follows on
    /// the next frame.
    pub(in crate::ui) fn set_dimension(&mut self, work: &mut Work, view2d: &View2dState, i: usize, value: f64) -> bool {
        let Some(c) = work.doc.constraints.get(i).cloned() else { return false };
        let value = if c.kind == Kind::Angle && value.is_finite() && value >= 0.0 { c.rule_value(&work.doc, value) } else { value };
        self.set_rule_value(work, view2d, i, value)
    }

    fn set_rule_value(&mut self, work: &mut Work, view2d: &View2dState, i: usize, value: f64) -> bool {
        let Some(kind) = work.doc.constraints.get(i).map(|c| c.kind) else { return false };
        if work.doc.constraints[i].driven {
            work.notices.status =
                crate::i18n::tr("A reference dimension follows the drawing. Remove one of the rules that set it to change it.").into();
            return false;
        }
        let lowest = if kind == Kind::Angle { 0.0 } else { 1e-6 };
        if !value.is_finite() || value < lowest {
            work.notices.status = crate::i18n::tr("A dimension needs a value above zero.").into();
            return false;
        }
        // The first size of a drawing that has none scales it whole, as CAD programs do.
        if !self.dim.stretch_only {
            if let Some(group) = first_dimension_scales(&work.doc, i) {
                let mut scaled = work.doc.clone();
                if let Some(factor) = scale_to_dimension(&mut scaled, &group, i, value) {
                    work.checkpoint();
                    work.doc = scaled;
                    self.failed_print = None;
                    self.dim.anchor_dimension(work, i);
                    work.notices.status = tn!(
                        group.len(),
                        "The first size scaled the drawing ({} shape) by {}.",
                        "The first size scaled the drawing ({} shapes) by {}.",
                        group.len(),
                        crate::cam::toolpath::trim((factor * 1000.0).round() / 1000.0)
                    );
                    return true;
                }
            }
        }
        // Try it on a copy first: a value the other rules can't allow is simply refused.
        let mut trial = work.doc.clone();
        trial.constraints[i].value = value;
        let items = &trial.constraints[i].items;
        let anchor = items.iter().find(|e| e.on_sheet()).or(items.last()).copied();
        let saved = std::mem::replace(&mut self.dim.anchor, anchor);
        let pins = self.dim.current_pins(work, view2d);
        self.dim.anchor = saved;
        if !solve(&mut trial, &pins) && !solve(&mut trial, &Pins::default()) {
            work.notices.status =
                tf!("{} can't be {} with the other rules. Remove a rule to free it.", kind.name(), crate::cam::toolpath::trim(value));
            return false;
        }
        work.checkpoint();
        work.doc.constraints[i].value = value;
        self.failed_print = None;
        self.dim.anchor_dimension(work, i);
        true
    }

    /// Sets dimension `i` to what was typed: a number, or a sum (with the document's variables),
    /// which the dimension keeps. Says why in the box when it can't.
    fn take_typed_dimension(&mut self, work: &mut Work, view2d: &View2dState, i: usize) {
        let typed = self.dim.text.trim().to_string();
        let sum = crate::formula::is_formula(&typed);
        // A variable named that the document doesn't have yet is made, with the value that
        // leaves the dimension as it is.
        if sum {
            let current = work.doc.constraints.get(i).map_or(0.0, |c| c.shown_value(&work.doc));
            create_missing_variables(work, &typed, current);
        }
        let value = if sum {
            crate::formula::evaluate(&typed, &work.doc.variables.context(&work.doc.job)).map_err(|e| e.text())
        } else {
            typed.replace(',', ".").parse::<f64>().map_err(|_| crate::i18n::tr("Type a number, for example 4 or 12.5.").to_string())
        };
        match value {
            Ok(v) if self.set_dimension(work, view2d, i, v) => {
                if let Some(c) = work.doc.constraints.get_mut(i) {
                    c.formula = if sum { typed } else { String::new() };
                }
                self.dim.edit = None;
                self.dim.error = None;
                self.dim.just_made = false;
            }
            Ok(_) => self.dim.error = Some(work.notices.status.clone()),
            Err(why) => self.dim.error = Some(why),
        }
    }
}

impl App {
    /// The small box for typing a dimension's value, next to its label.
    pub(crate) fn dim_editor(&mut self, ctx: &egui::Context) {
        let Some(i) = self.drawing.rules.dim.edit else { return };
        let Some(c) = self.work.doc.constraints.get(i) else {
            self.drawing.rules.dim.edit = None;
            return;
        };
        let kind = c.kind;
        let at = DimParts::of(&self.drawing.view2d.camera, &self.work.doc, c).map_or(pos2(400.0, 300.0), |p| p.label + vec2(14.0, 12.0));
        // Escape, or a click away from the box, leaves it as it was (and drops a dimension just made).
        let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        // The click that made the dimension isn't a click away from its box.
        let fresh = self.drawing.rules.dim.focus;
        let (mut done, box_rect) = self.drawing.rules.dim.dim_editor_box(&self.work, ctx, kind, at);
        // A click away is one on the drawing, outside the box (not on a panel's buttons).
        let view = self.layout.view_rect;
        let clicked_away = !fresh
            && box_rect.is_some_and(|rect| {
                ctx.input(|i| {
                    i.pointer.primary_clicked() && i.pointer.interact_pos().is_some_and(|p| !rect.contains(p) && view.contains(p))
                })
            });
        if done.is_none() && (escape || clicked_away) {
            if self.drawing.rules.dim.just_made {
                // Made a moment ago: gone again, as if it never was.
                self.drawing.rules.dim.edit = None;
                self.drawing.rules.dim.error = None;
                self.drawing.rules.dim.just_made = false;
                self.do_undo();
                self.work.notices.status = crate::i18n::tr("Dimension cancelled.").into();
            } else {
                done = Some(false);
            }
        }
        match done {
            Some(true) => self.drawing.rules.take_typed_dimension(&mut self.work, &self.drawing.view2d, i),
            Some(false) => {
                self.drawing.rules.dim.edit = None;
                self.drawing.rules.dim.error = None;
                self.drawing.rules.dim.just_made = false;
            }
            None => {}
        }
    }
}

/// Makes the variables a sum names that the document doesn't have, so that the sum comes to `value`.
fn create_missing_variables(work: &mut Work, sum: &str, value: f64) {
    let made = work.doc.variables.create_missing(&work.doc.job, sum, value);
    if !made.is_empty() {
        work.dirty = true;
        work.notices.status = tf!("New document variable: {}", made.join(", "));
    }
}
