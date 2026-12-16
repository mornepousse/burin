//! The number box: a text field that takes a number or a sum and keeps the value in step.

use super::width_for;
use crate::geom;
use egui::{vec2, TextEdit, Ui};

/// The state of the focused number box that a typed number or sum is taken into.
struct TypedBox<'a> {
    /// The value as the box shows it when not being typed in.
    number: &'a str,
    value: &'a mut f64,
    /// The sum kept beside the value, when `keep` says to.
    formula: &'a mut String,
    keep: bool,
    context: &'a crate::formula::Context,
    unit: &'a str,
}

pub(super) fn number_box(ui: &mut Ui, value: &mut f64, formula: &mut String, keep: bool, width: f32) -> bool {
    let id = ui.next_auto_id();
    let context = crate::formula::context();
    let number = crate::lengths::shown(*value, context.metric);
    let resting = if keep && !formula.is_empty() { formula.clone() } else { number.clone() };
    let mut text: String = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or(resting);
    let fits = width_for(ui, &text, width);
    let resp = ui.add(TextEdit::singleline(&mut text).id(id).desired_width(fits).margin(vec2(3.0, 1.0)));
    // Reached with Tab (or a click), the whole number is chosen: typing replaces it.
    if resp.gained_focus() {
        select_whole_number(ui, id, &text);
    }
    let unit = if context.metric { "mm" } else { crate::i18n::tr("inches") };
    let mut changed = false;
    if resp.has_focus() {
        changed = TypedBox { number: &number, value, formula, keep, context: &context, unit }.take(&resp, &text);
        ui.data_mut(|d| d.insert_temp(id, text));
    } else {
        ui.data_mut(|d| d.remove::<String>(id));
        if keep && !formula.is_empty() {
            resp.on_hover_text(crate::formula::shown(formula, *value, unit, context.metric));
        }
    }
    changed
}

/// Chooses the whole text of the number box with this id.
fn select_whole_number(ui: &Ui, id: egui::Id, text: &str) {
    let mut state = TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
    state.cursor.set_char_range(Some(egui::text::CCursorRange::select_all_str(text)));
    TextEdit::store_state(ui.ctx(), id, state);
}

impl TypedBox<'_> {
    /// What is typed in the focused box, a sum or a number, taken into the value (and the sum kept, with `keep`).
    /// Says whether either changed; a sum's result or a mistake shows as a tooltip.
    fn take(&mut self, resp: &egui::Response, text: &str) -> bool {
        let mut changed = false;
        let typed = text.trim();
        if crate::formula::is_formula(typed) {
            match crate::formula::evaluate(typed, self.context).and_then(|v| {
                if v.abs() <= geom::FARTHEST {
                    Ok(v)
                } else {
                    Err(crate::formula::FormulaError::TooBig)
                }
            }) {
                Ok(v) => {
                    if v != *self.value {
                        *self.value = v;
                        changed = true;
                    }
                    if self.keep && self.formula.as_str() != typed {
                        *self.formula = typed.to_string();
                        changed = true;
                    }
                    resp.show_tooltip_text(crate::formula::shown(typed, v, self.unit, self.context.metric));
                }
                Err(e) => resp.show_tooltip_text(e.text()),
            }
        } else if let Ok(v) = typed.parse::<f64>() {
            // A number past ten kilometres is a typing slip: it would leave the work going for hours.
            if v.abs() > geom::FARTHEST {
                resp.show_tooltip_text(crate::i18n::tr("That number is too big."));
            } else if v.is_finite() && v != *self.value && typed != self.number {
                // The number left as it shows keeps the value it stands for, not rounded to it.
                *self.value = v;
                changed = true;
            }
            if self.keep && !self.formula.is_empty() {
                self.formula.clear();
                changed = true;
            }
        }
        changed
    }
}
