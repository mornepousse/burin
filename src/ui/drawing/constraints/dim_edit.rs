//! Dimensions: making one from what was clicked, and typing its value in the small box beside it.

use super::kind::Kind;
use super::solver::{solve, Pins};
use crate::geom::{self};
use crate::ui::app::*;
use crate::ui::drawing::types::{DimMode, Elem};
use crate::ui::icons::Icon;
use crate::ui::theme;
use crate::ui::worded_button;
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
    pub(super) anchor: Option<crate::ui::drawing::types::Elem>,
    /// The dimension the right-click menu is about.
    pub menu: Option<usize>,
}

impl App {
    /// Remembers which end of a dimension stays put when its value changes.
    /// The last thing picked for a rule stays put; the others move to meet it.
    fn anchor_dimension(&mut self, i: usize) {
        self.dim.anchor = self.doc.constraints.get(i).and_then(|c| c.items.last().copied());
    }

    /// Adds the dimension that suits what was clicked, then asks for its value.
    pub(crate) fn make_dimension(&mut self, picks: &[Elem], mode: DimMode) -> bool {
        let centre = |e: Elem| if let Elem::Round { v } = e { Elem::Centre { v } } else { e };
        let linear = match mode {
            DimMode::Smart => Kind::Distance,
            DimMode::Horizontal => Kind::DistanceX,
            DimMode::Vertical => Kind::DistanceY,
        };
        let is_line = |e: Elem| matches!(e, Elem::Seg { .. });
        let (kind, items) = match picks {
            [e] if is_line(*e) => (linear, vec![*e]),
            [e @ Elem::Round { .. }] => (Kind::Diameter, vec![*e]),
            [_] => {
                self.status = crate::i18n::tr("Pick a second point to measure to.").into();
                return false;
            }
            [a, b] if is_line(*a) && is_line(*b) => (Kind::Angle, vec![*a, *b]),
            [a, b] if is_line(*a) => (Kind::LineDistance, vec![centre(*b), *a]),
            [a, b] if is_line(*b) => (Kind::LineDistance, vec![centre(*a), *b]),
            [a, b] => (linear, vec![centre(*a), centre(*b)]),
            _ => return false,
        };
        if !self.add_constraint(kind, items) {
            return false;
        }
        let i = self.doc.constraints.len() - 1;
        self.open_dimension(i);
        self.dim.just_made = true;
        true
    }

    /// The right-click menu of a dimension on the drawing.
    pub(in crate::ui::drawing) fn dimension_menu(&mut self, ui: &mut egui::Ui, i: usize) {
        let Some(c) = self.doc.constraints.get(i) else { return };
        ui.set_min_width(220.0);
        ui.label(egui::RichText::new(c.kind.name()).strong());
        if worded_button(ui, true, Icon::Edit, crate::i18n::tr("Change the value...")).clicked() {
            self.open_dimension(i);
            ui.close();
        }
        if worded_button(ui, true, Icon::Trash, crate::i18n::tr("Remove this rule")).clicked() {
            self.remove_rule(i);
            ui.close();
        }
    }

    /// Makes the variables a sum names that the document doesn't have, so that the sum comes to
    /// `value`: one unknown is worked out (the sum taken as a straight line in it), others start at 0.
    fn create_missing_variables(&mut self, sum: &str, value: f64) {
        let mut made: Vec<String> = Vec::new();
        loop {
            let context = self.formula_context();
            match crate::formula::evaluate(sum, &context) {
                Err(crate::formula::FormulaError::Unknown(name)) if crate::formula::valid_name(&name) && !made.contains(&name) => {
                    let with = |v: f64| {
                        let mut c = context.clone();
                        c.variables.push(crate::formula::Variable { name: name.clone(), value: v });
                        crate::formula::evaluate(sum, &c).ok()
                    };
                    // The value of this one that gives `value`, if the others are known.
                    let found = match (with(0.0), with(1.0)) {
                        (Some(a), Some(b)) if (b - a).abs() > geom::NIL => (value - a) / (b - a),
                        _ => 0.0,
                    };
                    // Tidy: measuring leaves crumbs (10.000000000000002).
                    let found = (found * 1e6).round() / 1e6;
                    self.doc.variables.push(crate::formula::Variable { name: name.clone(), value: found });
                    made.push(name);
                }
                _ => break,
            }
        }
        if !made.is_empty() {
            self.dirty = true;
            self.status = tf!("New document variable: {}", made.join(", "));
        }
    }

    /// Starts typing a new value for a dimension.
    pub(crate) fn open_dimension(&mut self, i: usize) {
        self.dim.just_made = false;
        if let Some(c) = self.doc.constraints.get(i) {
            self.dim.edit = Some(i);
            let shown = self.shown_value(c);
            self.dim.text =
                if c.formula.is_empty() { crate::cam::toolpath::trim((shown * 10_000.0).round() / 10_000.0) } else { c.formula.clone() };
            self.dim.focus = true;
        }
    }

    /// Sets a dimension's value as shown (an angle as seen at its corner); the drawing follows on
    /// the next frame.
    pub(crate) fn set_dimension(&mut self, i: usize, value: f64) -> bool {
        let Some(c) = self.doc.constraints.get(i).cloned() else { return false };
        let value = if c.kind == Kind::Angle && value.is_finite() && value >= 0.0 { self.rule_value(&c, value) } else { value };
        self.set_rule_value(i, value)
    }

    fn set_rule_value(&mut self, i: usize, value: f64) -> bool {
        let Some(kind) = self.doc.constraints.get(i).map(|c| c.kind) else { return false };
        let lowest = if kind == Kind::Angle { 0.0 } else { 1e-6 };
        if !value.is_finite() || value < lowest {
            self.status = crate::i18n::tr("A dimension needs a value above zero.").into();
            return false;
        }
        // Try it on a copy first: a value the other rules can't allow is simply refused.
        let mut trial = self.doc.clone();
        trial.constraints[i].value = value;
        let anchor = trial.constraints[i].items.last().copied();
        let saved = std::mem::replace(&mut self.dim.anchor, anchor);
        let pins = self.current_pins();
        self.dim.anchor = saved;
        if !solve(&mut trial, &pins) && !solve(&mut trial, &Pins::default()) {
            self.status =
                tf!("{} can't be {} with the other rules. Remove a rule to free it.", kind.name(), crate::cam::toolpath::trim(value));
            return false;
        }
        self.checkpoint();
        self.doc.constraints[i].value = value;
        self.rules.failed_print = None;
        self.anchor_dimension(i);
        true
    }

    /// Works out again the dimensions typed as sums, with `context`, and lets the drawing follow.
    /// Nothing changes when a sum breaks or the rules can't all be met; it says why.
    pub(crate) fn refresh_dimension_formulas(&mut self, context: &crate::formula::Context) -> Result<usize, String> {
        let mut trial = self.doc.clone();
        let mut changed = 0;
        // Angles typed as seen at their corner.
        let as_rule: Vec<(usize, f64)> = self
            .doc
            .constraints
            .iter()
            .enumerate()
            .filter(|(_, c)| c.kind == Kind::Angle)
            .filter_map(|(i, c)| self.angle_seen(c).map(|s| (i, s.1)))
            .collect();
        for (i, c) in trial.constraints.iter_mut().enumerate().filter(|(_, c)| !c.formula.is_empty() && c.kind.has_value()) {
            let v =
                crate::formula::evaluate(&c.formula, context).map_err(|e| format!("{} ({}): {}", c.kind.name(), c.formula, e.text()))?;
            let v = match as_rule.iter().find(|(k, _)| *k == i) {
                Some((_, sign)) => (sign * v).rem_euclid(180.0),
                None => v,
            };
            if (v - c.value).abs() > geom::NIL {
                c.value = v;
                changed += 1;
            }
        }
        if changed == 0 {
            return Ok(0);
        }
        let pins = self.current_pins();
        if !solve(&mut trial, &pins) && !solve(&mut trial, &Pins::default()) {
            return Err(crate::i18n::tr("With these values the drawing's rules can't all be met.").into());
        }
        self.doc.vectors = trial.vectors;
        self.doc.constraints = trial.constraints;
        Ok(changed)
    }

    /// The small box for typing a dimension's value, next to its label.
    pub(crate) fn dim_editor(&mut self, ctx: &egui::Context) {
        let Some(i) = self.dim.edit else { return };
        let Some(c) = self.doc.constraints.get(i) else {
            self.dim.edit = None;
            return;
        };
        let kind = c.kind;
        let at = self.dim_parts(c).map_or(pos2(400.0, 300.0), |p| p.label + vec2(14.0, 12.0));
        // Escape, or a click away from the box, leaves it as it was (and drops a dimension just made).
        let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        // The click that made the dimension isn't a click away from its box.
        let fresh = self.dim.focus;
        let (mut done, box_rect) = self.dim_editor_box(ctx, kind, at);
        // A click away is one on the drawing, outside the box (not on a panel's buttons).
        let view = self.view_rect;
        let clicked_away = !fresh
            && box_rect.is_some_and(|rect| {
                ctx.input(|i| {
                    i.pointer.primary_clicked() && i.pointer.interact_pos().is_some_and(|p| !rect.contains(p) && view.contains(p))
                })
            });
        if done.is_none() && (escape || clicked_away) {
            if self.dim.just_made {
                // Made a moment ago: gone again, as if it never was.
                self.dim.edit = None;
                self.dim.error = None;
                self.dim.just_made = false;
                self.do_undo();
                self.status = crate::i18n::tr("Dimension cancelled.").into();
            } else {
                done = Some(false);
            }
        }
        match done {
            Some(true) => self.take_typed_dimension(i),
            Some(false) => {
                self.dim.edit = None;
                self.dim.error = None;
                self.dim.just_made = false;
            }
            None => {}
        }
    }

    /// Shows the box: the value being typed, why it was refused, and its two buttons. Gives
    /// whether the value is to be set (true) or left (false), and where the box is.
    fn dim_editor_box(&mut self, ctx: &egui::Context, kind: Kind, at: egui::Pos2) -> (Option<bool>, Option<egui::Rect>) {
        let unit = if kind == Kind::Angle { crate::i18n::tr("degrees") } else { self.doc.job.unit() };
        let mut done: Option<bool> = None;
        let shown = egui::Window::new(crate::i18n::tr("Modify")).title_bar(false).resizable(false).fixed_pos(at).show(ctx, |ui| {
            crate::ui::bold(ui, kind.name());
            ui.horizontal(|ui| {
                let edit = ui.add(egui::TextEdit::singleline(&mut self.dim.text).desired_width(70.0));
                if self.dim.focus {
                    edit.request_focus();
                    self.dim.focus = false;
                }
                if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    done = Some(true);
                }
                ui.label(unit);
            });
            if let Some(why) = &self.dim.error {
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

    /// Sets dimension `i` to what was typed: a number, or a sum (with the document's variables),
    /// which the dimension keeps. Says why in the box when it can't.
    fn take_typed_dimension(&mut self, i: usize) {
        let typed = self.dim.text.trim().to_string();
        let sum = crate::formula::is_formula(&typed);
        // A variable named that the document doesn't have yet is made, with the value that
        // leaves the dimension as it is.
        if sum {
            let current = self.doc.constraints.get(i).map_or(0.0, |c| self.shown_value(c));
            self.create_missing_variables(&typed, current);
        }
        let value = if sum {
            crate::formula::evaluate(&typed, &self.formula_context()).map_err(|e| e.text())
        } else {
            typed.replace(',', ".").parse::<f64>().map_err(|_| crate::i18n::tr("Type a number, for example 4 or 12.5.").to_string())
        };
        match value {
            Ok(v) if self.set_dimension(i, v) => {
                if let Some(c) = self.doc.constraints.get_mut(i) {
                    c.formula = if sum { typed } else { String::new() };
                }
                self.dim.edit = None;
                self.dim.error = None;
                self.dim.just_made = false;
            }
            Ok(_) => self.dim.error = Some(self.status.clone()),
            Err(why) => self.dim.error = Some(why),
        }
    }
}
