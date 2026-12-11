//! Choosing the kind of a code: a button that shows it, and the list of all of them it opens.

use super::codes_state::{CodesState, COMMON};
use super::pictures::{paint, IN_LIST};
use crate::codes::{Code, CodeFamily, CodeKind, CodeShape};
use crate::i18n::tr;
use crate::ui::app::App;
use crate::ui::palette::plain;
use crate::ui::theme::{self, MUTED, TEXT};
use egui::{pos2, vec2, FontId, Popup, PopupCloseBehavior, Rect, RichText, Sense, Ui};

const LIST_WIDTH: f32 = 330.0;
const LIST_HEIGHT: f32 = 440.0;
/// How tall a line of the list is.
const LINE_HEIGHT: f32 = 46.0;
/// The room right of the button's words, for the little arrow.
const ARROW: f32 = 16.0;

impl App {
    /// The kind the code is of, in a button that opens the list of kinds.
    pub(super) fn kind_button(&mut self, ui: &mut Ui, code: &mut Code) {
        let (place, button) = ui.allocate_exact_size(vec2(ui.available_width(), LINE_HEIGHT), Sense::click());
        let says = tf!("Kind of code: {}", code.kind.name());
        button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, says.as_str()));
        let button = button.on_hover_text(code.kind.used_for());
        let fill = if button.hovered() { theme::BUTTON_HOVER() } else { theme::BUTTON() };
        ui.painter().rect_filled(place, 6.0, fill);
        paint_kind(ui, &mut self.shape_windows.codes, place.with_max_x(place.right() - ARROW), code.kind);
        let tip = pos2(place.right() - ARROW / 2.0 - 2.0, place.center().y);
        let arrow = [tip + vec2(-4.0, -2.0), tip + vec2(4.0, -2.0), tip + vec2(0.0, 3.0)];
        ui.painter().add(egui::Shape::convex_polygon(arrow.to_vec(), TEXT(), egui::Stroke::NONE));
        if std::mem::take(&mut self.shape_windows.codes.open_list) {
            Popup::open_id(ui.ctx(), Popup::default_response_id(&button));
        } else if button.clicked() {
            self.shape_windows.codes.search.clear();
        }
        let list = Popup::menu(&button).width(LIST_WIDTH).close_behavior(PopupCloseBehavior::CloseOnClickOutside);
        let chosen = list.show(|ui| kind_list(ui, &mut self.shape_windows.codes, code.kind)).and_then(|shown| shown.inner);
        if let Some(kind) = chosen {
            change_kind(code, kind);
            Popup::close_id(ui.ctx(), Popup::default_response_id(&button));
        }
    }
}

/// The list: a search box, the kinds used lately, then all of them by family. The one clicked.
fn kind_list(ui: &mut Ui, codes: &mut CodesState, now: CodeKind) -> Option<CodeKind> {
    ui.add(egui::TextEdit::singleline(&mut codes.search).hint_text(tr("Search")).desired_width(f32::INFINITY));
    let found = matching(&codes.search);
    let mut chosen = None;
    egui::ScrollArea::vertical().max_height(LIST_HEIGHT).auto_shrink([false, true]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        if codes.search.trim().is_empty() {
            let recent = codes.recent().to_vec();
            let (heading, kinds) = if recent.is_empty() {
                (tr("Most used"), COMMON.to_vec())
            } else {
                (crate::i18n::tr_in("kinds of code", "Recently used"), recent)
            };
            family_lines(ui, codes, heading, &kinds, now, &mut chosen);
        }
        for family in CodeFamily::ALL {
            let kinds: Vec<CodeKind> = found.iter().copied().filter(|k| k.family() == family).collect();
            family_lines(ui, codes, family.name(), &kinds, now, &mut chosen);
        }
        if found.is_empty() {
            ui.label(RichText::new(tr("No kind of code has that in its name or its use.")).color(MUTED()));
        }
    });
    chosen
}

/// The kinds whose name, use or text hold every word of `search`.
fn matching(search: &str) -> Vec<CodeKind> {
    let words: Vec<String> = plain(search).split_whitespace().map(str::to_string).collect();
    let holds = |kind: &CodeKind| {
        let all = plain(&format!("{} {} {}", kind.name(), kind.used_for(), kind.accepts()));
        words.iter().all(|w| all.contains(w.as_str()))
    };
    CodeKind::ALL.into_iter().filter(holds).collect()
}

/// Some of the kinds under a heading.
fn family_lines(ui: &mut Ui, codes: &mut CodesState, heading: &str, kinds: &[CodeKind], now: CodeKind, chosen: &mut Option<CodeKind>) {
    if kinds.is_empty() {
        return;
    }
    ui.add_space(5.0);
    ui.label(RichText::new(heading).size(11.5).strong().color(MUTED()));
    ui.push_id(heading, |ui| {
        for kind in kinds {
            let (place, line) = ui.allocate_exact_size(vec2(ui.available_width(), LINE_HEIGHT), Sense::click());
            line.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, *kind == now, kind.name()));
            if ui.is_rect_visible(place) {
                if *kind == now {
                    ui.painter().rect_filled(place, 5.0, theme::ACCENT_SOFT());
                } else if line.hovered() {
                    ui.painter().rect_filled(place, 5.0, theme::BUTTON());
                }
                paint_kind(ui, codes, place, *kind);
            }
            if line.on_hover_text(format!("{}\n{}", kind.used_for(), kind.accepts())).clicked() {
                *chosen = Some(*kind);
            }
        }
    });
}

/// The picture of a kind, its name and what it is for.
fn paint_kind(ui: &Ui, codes: &mut CodesState, place: Rect, kind: CodeKind) {
    let picture = Rect::from_min_size(place.min + vec2(4.0, (place.height() - IN_LIST.y) / 2.0), IN_LIST);
    if let Some(made) = codes.picture(ui.ctx(), kind) {
        paint(ui, picture, &made, false);
    }
    let left = picture.right() + 8.0;
    let room = (place.right() - 4.0 - left).max(20.0);
    let line = |text: &str, size: f32, colour, rows: usize| {
        let mut job = egui::text::LayoutJob::simple(text.to_string(), FontId::proportional(size), colour, room);
        job.wrap.max_rows = rows;
        ui.painter().layout_job(job)
    };
    let name = line(kind.name(), 13.0, TEXT(), 1);
    let rows = ((place.height() - name.size().y) / 12.0).floor().max(1.0) as usize;
    let used_for = line(kind.used_for(), 10.5, MUTED(), rows.min(2));
    let top = place.center().y - (name.size().y + used_for.size().y) / 2.0;
    let below = top + name.size().y;
    ui.painter().galley(pos2(left, top), name, TEXT());
    ui.painter().galley(pos2(left, below), used_for, MUTED());
}

/// Makes the code one of another kind. A text that was only there to show the first gives way.
fn change_kind(code: &mut Code, kind: CodeKind) {
    if code.text.trim().is_empty() || code.text == code.kind.sample() {
        code.text = kind.sample().into();
    }
    let (from, module) = (code.kind.shape(), code.shapes().ok().map(|s| s.module));
    code.kind = kind;
    let module = code.shapes().ok().map(|s| s.module).or(module);
    if let Some(module) = module.filter(|_| kind.is_bars() && from != CodeShape::Bars) {
        code.look.bar_height = kind.usual_height() * module;
    }
}
