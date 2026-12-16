//! The small reusable widgets: number fields, labelled rows, buttons and cards.

use crate::geom;
use crate::ui::app::*;
use crate::ui::icons::{self, Icon};
use crate::ui::theme::{self, ACCENT, LINE, MUTED, TEXT};
use egui::{pos2, vec2, Align2, Color32, FontId, Frame, Margin, Rect, RichText, Sense, Stroke, TextEdit, Ui};

/// The most a typed whole number can be (a count). No count Burin asks for needs more than this; more
/// would only keep it busy for hours.
const LARGEST_COUNT: usize = 1000;
/// The side of a tool's icon button, in points.
const ICON_SIDE: f32 = 28.0;
/// The space between two of them, in points.
const ICON_GAP: f32 = 3.0;
/// In less room than this, in points, the sections show their icons without their title's words.
const ICONS_ALONE_BELOW: f32 = 150.0;
/// The room a slider's value takes after it, with the spaces, in points.
const SLIDER_VALUE_W: f32 = 70.0;
/// How tall a section's title is without its words, in points.
const NARROW_TITLE_H: f32 = 12.0;

impl WindowLayout {
    /// A section's title, which folds it away when clicked. Says whether what's under it is showing.
    pub(super) fn section_open(&mut self, ui: &mut Ui, title: &str) -> bool {
        let mut open = !self.folded.iter().any(|f| f == title);
        let narrow = ui.available_width() < ICONS_ALONE_BELOW;
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), if narrow { NARROW_TITLE_H } else { 22.0 }), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(rect, 6.0, theme::CARD());
        }
        // Each family in its own colour, its icons too, until the next section.
        let hue = theme::section_hue(title);
        icons::set_tint(hue);
        let colour = if resp.hovered() { TEXT() } else { hue.unwrap_or(theme::MUTED()) };
        let c = rect.left_center() + vec2(if narrow { 6.0 } else { 9.0 }, 0.0);
        let arrow = if open {
            vec![c + vec2(-4.0, -2.0), c + vec2(4.0, -2.0), c + vec2(0.0, 3.0)]
        } else {
            vec![c + vec2(-2.0, -4.0), c + vec2(3.0, 0.0), c + vec2(-2.0, 4.0)]
        };
        ui.painter().add(egui::Shape::convex_polygon(arrow, colour, Stroke::NONE));
        let resp = if narrow {
            // No room for the words: a line in the section's colour, which says its name under the pointer.
            ui.painter().line_segment([c + vec2(9.0, 0.0), rect.right_center() - vec2(2.0, 0.0)], Stroke::new(1.5, colour));
            resp.on_hover_text(title)
        } else {
            ui.painter().text(rect.left_center() + vec2(19.0, 0.0), Align2::LEFT_CENTER, title, FontId::proportional(12.5), colour);
            resp
        };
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
    // Longer than a side panel is wide, it's cut short with three dots, and whole under the pointer.
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), FontId::proportional(size), color);
    if in_side_panel(ui) {
        job.wrap = egui::text::TextWrapping::truncate_at_width((ui.available_width() - 1.0).max(40.0));
    }
    let galley = ui.painter().layout_job(job);
    let cut = galley.elided;
    let (rect, resp) = ui.allocate_exact_size(galley.size() + vec2(1.0, 0.0), Sense::hover());
    ui.painter().galley(rect.min, galley.clone(), color);
    ui.painter().galley(rect.min + vec2(0.7, 0.0), galley, color);
    if cut {
        resp.on_hover_text(text)
    } else {
        resp
    }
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
    let fits = width_for(ui, &text, width);
    let resp = ui.add(TextEdit::singleline(&mut text).id(id).desired_width(fits).margin(vec2(3.0, 1.0)));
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
    labelled_row(ui, label, label_w, width, unit, |ui| number_formula(ui, value, formula, width))
}

pub(super) fn labelled(ui: &mut Ui, label: &str, label_w: f32, value: &mut f64, width: f32, unit: &str) -> bool {
    labelled_row(ui, label, label_w, width, unit, |ui| number(ui, value, width))
}

/// A wording, right against the box that follows it, then its unit. In a side panel too narrow for
/// all three, the wording goes on a line of its own.
fn labelled_row(ui: &mut Ui, label: &str, label_w: f32, width: f32, unit: &str, add: impl FnOnce(&mut Ui) -> bool) -> bool {
    let long = |text: &str| ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(12.5), TEXT()).size().x;
    // A wording longer than its place takes the room it needs, rather than running out of the panel.
    let (needs, gap) = (long(label) + 2.0, ui.spacing().item_spacing.x);
    let tail = gap + width + if unit.is_empty() { 0.0 } else { gap + long(unit) };
    let own = label_w.max(needs);
    let inline = ui.layout().is_horizontal();
    let fits = |w: f32| w + tail <= ui.available_width() || !in_side_panel(ui) || inline;
    // The rows one under the other share the widest wording's column, so their boxes line up,
    // unless that leaves this row no room.
    let column = if inline { own } else { label_column(ui, label_w, own) };
    let column = if fits(column) { column } else { own };
    let above = !fits(own);
    if above && !label.is_empty() {
        ui.label(RichText::new(label).size(12.5).color(TEXT()));
    }
    ui.horizontal(|ui| {
        if !above {
            let (r, _) = ui.allocate_exact_size(vec2(column, 18.0), Sense::hover());
            ui.painter().text(r.right_center() - vec2(1.0, 0.0), Align2::RIGHT_CENTER, label, FontId::proportional(12.5), TEXT());
        }
        let changed = add(ui);
        if !unit.is_empty() {
            ui.add(egui::Label::new(unit).wrap_mode(egui::TextWrapMode::Extend));
        }
        changed
    })
    .inner
}

/// How wide the wordings of the rows one under the other are drawn: as wide as the widest of them,
/// `own` included, as they were the frame before. Rows with another `label_w` have a column of their own.
fn label_column(ui: &Ui, label_w: f32, own: f32) -> f32 {
    let id = ui.scope_id().with(("label column", label_w.to_bits()));
    let pass = ui.ctx().cumulative_pass_nr();
    // The frame it was last drawn in, the widest wording of that frame, and that of the frame before.
    let (seen, widest, before) = ui.data(|d| d.get_temp::<(u64, f32, f32)>(id)).unwrap_or_default();
    let (widest, before) = if seen == pass { (widest, before) } else { (0.0, widest) };
    ui.data_mut(|d| d.insert_temp(id, (pass, widest.max(own), before)));
    if own > before + 0.5 {
        // A wording wider than any the frame before: drawn again at once, all lined up.
        ui.ctx().request_discard("a wider wording in a column");
    }
    own.max(before)
}

/// A labelled box for a whole number (a count), lined up with the labelled number boxes above and below it.
pub(super) fn labelled_count(ui: &mut Ui, label: &str, label_w: f32, value: &mut usize, width: f32) -> bool {
    labelled_row(ui, label, label_w, width, "", |ui| count_box(ui, value, width))
}

/// A slider after its name, or under it in a side panel too narrow for both.
pub(super) fn named_slider(ui: &mut Ui, name: &str, slider: egui::Slider<'_>) {
    let words = ui.painter().layout_no_wrap(name.to_string(), FontId::proportional(13.0), TEXT()).size().x;
    if words + ui.spacing().slider_width + SLIDER_VALUE_W > ui.available_width() && in_side_panel(ui) {
        ui.label(name);
        ui.add(slider);
    } else {
        ui.horizontal(|ui| {
            ui.label(name);
            ui.add(slider);
        });
    }
}

/// Whether this is drawn in the window itself, whose panels have a width of their own, rather than
/// in a window over it, which is as wide as what it holds.
fn in_side_panel(ui: &Ui) -> bool {
    ui.layer_id().order == egui::Order::Background
}

/// The words of a button, on more than one line where the side panel is too narrow for one.
/// `beside` is the room its picture and margins take.
pub(super) fn button_words(ui: &Ui, text: &str, beside: f32, colour: Color32) -> std::sync::Arc<egui::Galley> {
    let room = if in_side_panel(ui) { (ui.max_rect().width() - beside).max(60.0) } else { f32::INFINITY };
    ui.painter().layout(text.to_string(), FontId::proportional(12.0), colour, room)
}

pub(super) fn icon_button(ui: &mut Ui, icon: Icon, tip: &str, enabled: bool, active: bool) -> egui::Response {
    icon_button_saying(ui, icon, tip, tip, enabled, active)
}

/// The same, with more to say when the pointer rests on it than what it's called.
pub(super) fn icon_button_saying(ui: &mut Ui, icon: Icon, name: &str, tip: &str, enabled: bool, active: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ICON_SIDE, ICON_SIDE), if enabled { Sense::click() } else { Sense::hover() });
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

/// Tool icons side by side, on as many rows as they need. In a panel too narrow for words they
/// stand in the middle of it.
pub(super) fn icon_row(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let room = ui.available_width();
    let left = if room < ICONS_ALONE_BELOW {
        let across = ((room + ICON_GAP) / (ICON_SIDE + ICON_GAP)).floor().max(1.0);
        ((room - across * (ICON_SIDE + ICON_GAP) + ICON_GAP) / 2.0).clamp(0.0, 20.0)
    } else {
        5.0
    };
    Frame::new().inner_margin(Margin { left: left as i8, ..Margin::ZERO }).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(ICON_GAP, 2.0);
        ui.horizontal_wrapped(add);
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

/// The same orange button, as wide as its words: the action of a window, on the left of its
/// row, the button that closes it in grey on the right.
pub(super) fn main_button(ui: &mut Ui, label: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(label).color(theme::ON_ACCENT).strong()).fill(ACCENT))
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
    let colour = if enabled { TEXT() } else { MUTED() };
    let galley = button_words(ui, label, 36.0, colour);
    let size = vec2(16.0 + 14.0 + galley.size().x + 6.0, (galley.size().y + 4.0).max(22.0));
    let (r, resp) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    let fill = if enabled && resp.hovered() { theme::BUTTON_HOVER() } else { theme::BUTTON() };
    ui.painter().rect_filled(r, 6.0, fill);
    icons::paint(ui.painter(), Rect::from_min_size(pos2(r.left() + 5.0, r.center().y - 8.0), vec2(16.0, 16.0)), icon, enabled);
    ui.painter().galley(pos2(r.min.x + 25.0, r.center().y - galley.size().y / 2.0), galley, colour);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    resp
}

fn number_box(ui: &mut Ui, value: &mut f64, formula: &mut String, keep: bool, width: f32) -> bool {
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
        changed = take_typed_number(&resp, &text, &number, value, formula, keep, &context, unit);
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

/// What is typed in the focused box, a sum or a number, taken into the value (and the sum kept, with `keep`).
/// Says whether either changed; a sum's result or a mistake shows as a tooltip.
#[allow(clippy::too_many_arguments, reason = "the box's own state, split out of number_box without changing what it reads")]
fn take_typed_number(
    resp: &egui::Response,
    text: &str,
    number: &str,
    value: &mut f64,
    formula: &mut String,
    keep: bool,
    context: &crate::formula::Context,
    unit: &str,
) -> bool {
    let mut changed = false;
    let typed = text.trim();
    if crate::formula::is_formula(typed) {
        match crate::formula::evaluate(typed, context).and_then(|v| {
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
        } else if v.is_finite() && v != *value && typed != number {
            // The number left as it shows keeps the value it stands for, not rounded to it.
            *value = v;
            changed = true;
        }
        if keep && !formula.is_empty() {
            formula.clear();
            changed = true;
        }
    }
    changed
}

/// A box for a name, `width` wide. While it isn't being typed in, a name longer than the box is cut
/// short with three dots, and whole under the pointer.
pub(super) fn name_field(ui: &mut Ui, name: &mut String, width: f32) -> egui::Response {
    let id = ui.next_auto_id();
    let typing = ui.memory(|m| m.has_focus(id));
    let font = egui::TextStyle::Body.resolve(ui.style());
    let colour = ui.visuals().text_color();
    let mut cut = false;
    let mut layouter = |ui: &Ui, text: &dyn egui::TextBuffer, room: f32| {
        let mut job = egui::text::LayoutJob::simple_singleline(text.as_str().to_string(), font.clone(), colour);
        if !typing {
            job.wrap = egui::text::TextWrapping::truncate_at_width(room);
        }
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        cut |= galley.elided;
        galley
    };
    let shown = name.clone();
    let resp = ui.add(TextEdit::singleline(name).id(id).desired_width(width).layouter(&mut layouter));
    if cut {
        resp.on_hover_text(shown)
    } else {
        resp
    }
}

/// A number box's width: `width`, or more when what it holds is longer, so a big number is never cut.
fn width_for(ui: &Ui, text: &str, width: f32) -> f32 {
    let font = egui::TextStyle::Body.resolve(ui.style());
    // The box's margins and the cursor at the end.
    let words = ui.painter().layout_no_wrap(text.to_string(), font, TEXT()).size().x + 10.0;
    width.max(words)
}

/// A framed group of a toolpath form: a fine border, rounded, with room around it, so each
/// choice reads apart from the next (the finishing pass, the tabs, the ramps...).
pub(super) fn framed_group<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let out = egui::Frame::new()
        .stroke(Stroke::new(1.0, LINE()))
        .corner_radius(6.0)
        .inner_margin(egui::Margin { left: 4, right: 4, top: 2, bottom: 2 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        });
    ui.add_space(3.0);
    out.inner
}
