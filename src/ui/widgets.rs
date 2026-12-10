//! The small reusable widgets: number fields, labelled rows, buttons and cards.

use crate::cam::toolpath;
use crate::geom;
use crate::ui::app::*;
use crate::ui::icons::{self, Icon};
use crate::ui::theme::{self, ACCENT, LINE, MUTED, TEXT};
use egui::{pos2, vec2, Align2, Color32, FontId, Frame, Margin, Rect, RichText, Sense, Stroke, TextEdit, Ui};

/// The most a typed whole number can be (a count). No count Burin asks for needs more than this; more
/// would only keep it busy for hours.
const LARGEST_COUNT: usize = 1000;

impl App {
    /// A section's title, which folds it away when clicked. Says whether what's under it is showing.
    pub(super) fn section_open(&mut self, ui: &mut Ui, title: &str) -> bool {
        let mut open = !self.folded.iter().any(|f| f == title);
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(rect, 6.0, theme::CARD());
        }
        // Each family in its own colour, its icons too, until the next section.
        let hue = theme::section_hue(title);
        icons::set_tint(hue);
        let colour = if resp.hovered() { TEXT() } else { hue.unwrap_or(theme::MUTED()) };
        let c = rect.left_center() + vec2(9.0, 0.0);
        let arrow = if open {
            vec![c + vec2(-4.0, -2.0), c + vec2(4.0, -2.0), c + vec2(0.0, 3.0)]
        } else {
            vec![c + vec2(-2.0, -4.0), c + vec2(3.0, 0.0), c + vec2(-2.0, 4.0)]
        };
        ui.painter().add(egui::Shape::convex_polygon(arrow, colour, Stroke::NONE));
        ui.painter().text(rect.left_center() + vec2(19.0, 0.0), Align2::LEFT_CENTER, title, FontId::proportional(12.5), colour);
        label_widget(&resp, title);
        if resp.clicked() {
            open = !open;
            self.folded.retain(|f| f != title);
            if !open {
                self.folded.push(title.to_string());
            }
            crate::ui::app::save_folded(&self.folded);
        }
        open
    }
}

/// How tall a drop-down list may be in a window of this height: never cut off short while there
/// is room, and never out of the window, whichever way it opens.
pub(super) fn list_height(window: f32) -> f32 {
    (window * 0.6).round().max(160.0)
}

/// Gives a painted control a name for screen readers and tests.
pub(super) fn label_widget(resp: &egui::Response, name: &str) {
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, resp.enabled(), name));
}

/// Dark, heavier text for headings. The built-in font has no bold, so it is drawn twice.
pub(super) fn bold(ui: &mut Ui, text: &str) -> egui::Response {
    bold_sized(ui, text, 12.5, TEXT())
}

pub(super) fn bold_sized(ui: &mut Ui, text: &str, size: f32, color: Color32) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(size), color);
    let (rect, resp) = ui.allocate_exact_size(galley.size() + vec2(1.0, 0.0), Sense::hover());
    ui.painter().galley(rect.min, galley.clone(), color);
    ui.painter().galley(rect.min + vec2(0.7, 0.0), galley, color);
    resp
}

/// A white box grouping related controls, as in the side panels of the pictures.
/// A group of controls, set off by a fine scribed line above it.
pub(super) fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let out = Frame::new().inner_margin(Margin { left: 2, right: 2, top: 8, bottom: 5 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui)
    });
    let r = out.response.rect;
    ui.painter().line_segment([r.left_top(), r.right_top()], Stroke::new(1.0, LINE()));
    out.inner
}

/// A number box that accepts typing and only changes the value on valid numbers.
/// A position on the sheet, shown and typed as a distance from `zero` (the job's origin).
pub(super) fn number_from(ui: &mut Ui, value: &mut f64, zero: f64, width: f32) -> bool {
    let mut shown = *value - zero;
    let changed = number(ui, &mut shown, width);
    if changed {
        *value = shown + zero;
    }
    changed
}

/// A number box. A sum typed in it is worked out as it's typed (`crate::formula`), with the answer
/// shown beside it.
pub(super) fn number(ui: &mut Ui, value: &mut f64, width: f32) -> bool {
    let mut none = String::new();
    number_box(ui, value, &mut none, false, width)
}

/// The same, keeping the sum it was typed as in `formula`, and showing it rather than its answer, so it
/// can be worked out again when the document's variables change. A plain number clears it.
pub(super) fn number_formula(ui: &mut Ui, value: &mut f64, formula: &mut String, width: f32) -> bool {
    number_box(ui, value, formula, true, width)
}

/// A typed whole number, or a sum worked out and rounded to one (never below zero).
pub(super) fn whole_number(text: &str) -> Option<usize> {
    let typed = text.trim();
    if let Ok(v) = typed.parse::<usize>() {
        return Some(v.min(LARGEST_COUNT));
    }
    let v = crate::formula::evaluate(typed, &crate::formula::context()).ok()?;
    (v.is_finite() && v >= 0.0).then(|| (v.round().min(LARGEST_COUNT as f64)) as usize)
}

/// A typed number, or a sum worked out ("8*3" is 24).
pub(super) fn typed_value(text: &str) -> Option<f64> {
    let typed = text.trim();
    typed
        .parse::<f64>()
        .ok()
        .or_else(|| crate::formula::evaluate(typed, &crate::formula::context()).ok())
        .filter(|v| v.is_finite() && v.abs() <= geom::FARTHEST)
}

pub(super) fn count_box(ui: &mut Ui, value: &mut usize, width: f32) -> bool {
    let id = ui.next_auto_id();
    let mut text: String = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| value.to_string());
    let resp = ui.add(TextEdit::singleline(&mut text).id(id).desired_width(width).margin(vec2(3.0, 1.0)));
    let mut changed = false;
    if resp.has_focus() {
        // A whole number, or a sum worked out and rounded ("8*3" is 24), as in the other boxes.
        if let Some(v) = whole_number(&text) {
            changed = v != *value;
            *value = v;
        }
        ui.data_mut(|d| d.insert_temp(id, text));
    } else {
        ui.data_mut(|d| d.remove::<String>(id));
    }
    changed
}

/// Like `labelled`, for a position on the sheet: shown and typed as a distance from `zero`.
pub(super) fn labelled_from(ui: &mut Ui, label: &str, label_w: f32, value: &mut f64, zero: f64, width: f32, unit: &str) -> bool {
    let mut shown = *value - zero;
    let changed = labelled(ui, label, label_w, &mut shown, width, unit);
    if changed {
        *value = shown + zero;
    }
    changed
}

/// A labelled number box that keeps the sum it was typed as.
pub(super) fn labelled_formula(
    ui: &mut Ui,
    label: &str,
    label_w: f32,
    value: &mut f64,
    formula: &mut String,
    width: f32,
    unit: &str,
) -> bool {
    ui.horizontal(|ui| {
        let needs = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(12.5), TEXT()).size().x + 2.0;
        let (r, _) = ui.allocate_exact_size(vec2(label_w.max(needs), 18.0), Sense::hover());
        ui.painter().text(r.right_center() - vec2(1.0, 0.0), Align2::RIGHT_CENTER, label, FontId::proportional(12.5), TEXT());
        let changed = number_formula(ui, value, formula, width);
        if !unit.is_empty() {
            ui.add(egui::Label::new(unit).wrap_mode(egui::TextWrapMode::Extend));
        }
        changed
    })
    .inner
}

pub(super) fn labelled(ui: &mut Ui, label: &str, label_w: f32, value: &mut f64, width: f32, unit: &str) -> bool {
    ui.horizontal(|ui| {
        // A wording longer than its place takes the room it needs, rather than running out of the panel.
        let needs = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(12.5), TEXT()).size().x + 2.0;
        let (r, _) = ui.allocate_exact_size(vec2(label_w.max(needs), 18.0), Sense::hover());
        ui.painter().text(r.right_center() - vec2(1.0, 0.0), Align2::RIGHT_CENTER, label, FontId::proportional(12.5), TEXT());
        let changed = number(ui, value, width);
        if !unit.is_empty() {
            ui.add(egui::Label::new(unit).wrap_mode(egui::TextWrapMode::Extend));
        }
        changed
    })
    .inner
}

pub(super) fn icon_button(ui: &mut Ui, icon: Icon, tip: &str, enabled: bool, active: bool) -> egui::Response {
    icon_button_saying(ui, icon, tip, tip, enabled, active)
}

/// The same, with more to say when the pointer rests on it than what it's called.
pub(super) fn icon_button_saying(ui: &mut Ui, icon: Icon, name: &str, tip: &str, enabled: bool, active: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), if enabled { Sense::click() } else { Sense::hover() });
    if resp.clicked() {
        crate::ui::crash::note(name);
    }
    if active {
        ui.painter().rect_filled(rect, 7.0, theme::ACCENT_SOFT());
    } else if enabled && resp.hovered() {
        ui.painter().rect_filled(rect, 7.0, theme::BUTTON());
    }
    icons::paint(ui.painter(), rect.shrink(2.0), icon, enabled);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, name));
    resp.on_hover_text(tip)
}

/// A row of tool icons at a 30 pixel pitch.
pub(super) fn icon_row(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.add_space(5.0);
        ui.spacing_mut().item_spacing = vec2(4.0, 2.0);
        add(ui);
    });
}

pub(super) fn title_card(ui: &mut Ui, icon: Icon, title: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
        icons::paint(ui.painter(), r, icon, true);
        ui.add_space(4.0);
        // A long title gives way rather than pushing the form wider than its panel.
        ui.add(egui::Label::new(RichText::new(title).size(15.0).strong().color(TEXT())).truncate());
    });
}

/// The button that does the job of a form: filled in amber, one to a form.
pub(super) fn primary(ui: &mut Ui, label: &str, width: f32) -> egui::Response {
    ui.add_sized([width, 24.0], egui::Button::new(RichText::new(label).color(theme::ON_ACCENT).strong()).fill(ACCENT))
}

/// A wide button.
pub(super) fn wide(ui: &mut Ui, label: &str, width: f32) -> egui::Response {
    ui.add_sized([width, 22.0], egui::Button::new(label))
}

/// A small muted heading in capitals, for a row of controls.
pub(super) fn small_caps(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text.to_uppercase()).size(10.5).color(MUTED()).strong());
}

/// A small heading with its icon, so a section says what it is about at a glance.
pub(super) fn icon_caps(ui: &mut Ui, icon: Icon, text: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
        icons::paint(ui.painter(), r, icon, true);
        small_caps(ui, text);
    });
}

/// A small button with an icon before its words.
pub(super) fn worded_button(ui: &mut Ui, enabled: bool, icon: Icon, label: &str) -> egui::Response {
    let font = FontId::proportional(12.0);
    let colour = if enabled { TEXT() } else { MUTED() };
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, colour);
    let (r, resp) =
        ui.allocate_exact_size(vec2(16.0 + 14.0 + galley.size().x + 6.0, 22.0), if enabled { Sense::click() } else { Sense::hover() });
    let fill = if enabled && resp.hovered() { theme::BUTTON_HOVER() } else { theme::BUTTON() };
    ui.painter().rect_filled(r, 6.0, fill);
    icons::paint(ui.painter(), Rect::from_min_size(r.min + vec2(5.0, 3.0), vec2(16.0, 16.0)), icon, enabled);
    ui.painter().galley(pos2(r.min.x + 25.0, r.center().y - galley.size().y / 2.0), galley, colour);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    resp
}

fn number_box(ui: &mut Ui, value: &mut f64, formula: &mut String, keep: bool, width: f32) -> bool {
    let id = ui.next_auto_id();
    let resting = if keep && !formula.is_empty() { formula.clone() } else { toolpath::trim(*value) };
    let mut text: String = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or(resting);
    let resp = ui.add(TextEdit::singleline(&mut text).id(id).desired_width(width).margin(vec2(3.0, 1.0)));
    // Reached with Tab (or a click), the whole number is chosen: typing replaces it.
    if resp.gained_focus() {
        let mut state = TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::select_all_str(&text)));
        TextEdit::store_state(ui.ctx(), id, state);
    }
    let context = crate::formula::context();
    let unit = if context.metric { "mm" } else { "in" };
    let mut changed = false;
    if resp.has_focus() {
        let typed = text.trim();
        if crate::formula::is_formula(typed) {
            match crate::formula::evaluate(typed, &context).and_then(|v| {
                if v.abs() <= geom::FARTHEST {
                    Ok(v)
                } else {
                    Err(crate::formula::FormulaError::TooBig)
                }
            }) {
                Ok(v) => {
                    if v != *value {
                        *value = v;
                        changed = true;
                    }
                    if keep && formula.as_str() != typed {
                        *formula = typed.to_string();
                        changed = true;
                    }
                    resp.show_tooltip_text(crate::formula::shown(typed, v, unit, context.metric));
                }
                Err(e) => resp.show_tooltip_text(e.text()),
            }
        } else if let Ok(v) = typed.parse::<f64>() {
            // A number past ten kilometres is a typing slip: it would leave the work going for hours.
            if v.abs() > geom::FARTHEST {
                resp.show_tooltip_text(crate::i18n::tr("That number is too big."));
            } else if v.is_finite() && v != *value {
                *value = v;
                changed = true;
            }
            if keep && !formula.is_empty() {
                formula.clear();
                changed = true;
            }
        }
        ui.data_mut(|d| d.insert_temp(id, text));
    } else {
        ui.data_mut(|d| d.remove::<String>(id));
        if keep && !formula.is_empty() {
            resp.on_hover_text(crate::formula::shown(formula, *value, unit, context.metric));
        }
    }
    changed
}
