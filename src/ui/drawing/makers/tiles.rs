//! The families as tiles and their models as a list of rows, each with a picture: the pieces the
//! model makes, packed from its start values; for the box, the box maker's icon.

use super::makers_state::MakersState;
use super::preview;
use super::types::Picture;
use crate::i18n::tr;
use crate::makers::{catalogue, Family, Maker};
use crate::project::Doc;
use crate::ui::icons::{self, Icon};
use crate::ui::theme::{self, ACCENT, LINE, MUTED, TEXT};
use egui::{pos2, vec2, FontId, Painter, Rect, Sense, Stroke, StrokeKind, Ui};

/// A tile's width and height, in points.
const TILE: [f32; 2] = [72.0, 82.0];
/// The side of the picture on a tile, in points.
const PICTURE: f32 = 42.0;
/// The size of the name under the picture.
const NAME_SIZE: f32 = 11.0;
/// The smallest the name on a tile is made, so a long word stays whole, in points.
const NAME_SMALLEST: f32 = 8.5;
/// The side of the picture on a model's row, in points.
const ROW_PICTURE: f32 = 56.0;
/// The room round a row's picture and between it and the text, in points.
const ROW_PAD: f32 = 5.0;
/// The size of a model's name on its row, and of the text under it.
const ROW_NAME_SIZE: f32 = 12.5;
const ROW_ABOUT_SIZE: f32 = 11.0;
/// How many lines of its text a model's row shows.
const ROW_ABOUT_LINES: usize = 2;

/// The six families. Those with no model yet are shown, but can't be opened.
pub(super) fn families(ui: &mut Ui, state: &mut MakersState, doc: &Doc) {
    ui.horizontal_wrapped(|ui| {
        for family in Family::ALL {
            let first = catalogue().iter().find(|m| m.family == family);
            let open = state.family() == family;
            let has_models = family == Family::Boxes || first.is_some();
            let picture = match first {
                _ if family == Family::Boxes => Picture::Icon(Icon::BoxMaker),
                Some(maker) => Picture::Lines(state.thumbnail(maker, doc)),
                None => Picture::Empty,
            };
            if tile(ui, tr(family.name()), picture, has_models, open) {
                state.open_family(family);
            }
        }
    });
}

/// The models of the family open, one row each; the box first among the boxes. Once a model is chosen, only its
/// row, with a button that brings the others back. Says whether the box was clicked.
pub(super) fn models(ui: &mut Ui, state: &mut MakersState, doc: &Doc) -> bool {
    if let Some(maker) = state.chosen().filter(|_| state.folded()) {
        row(ui, tr(maker.name), tr(maker.about), Picture::Lines(state.thumbnail(maker, doc)), true);
        if ui.button(tr("Show all models")).clicked() {
            state.unfold();
        }
        return false;
    }
    let family = state.family();
    let mut the_box = false;
    if family == Family::Boxes {
        let about = tr("A box with fingers, lid, dividers, handles and screws.");
        the_box = row(ui, tr("Box"), about, Picture::Icon(Icon::BoxMaker), false);
    }
    let shown: Vec<&'static Maker> = catalogue().iter().filter(|m| m.family == family).collect();
    for maker in shown {
        let chosen = state.chosen().is_some_and(|m| m.key == maker.key);
        if row(ui, tr(maker.name), tr(maker.about), Picture::Lines(state.thumbnail(maker, doc)), chosen) {
            state.choose(maker);
        }
    }
    the_box
}

/// One family tile, its picture over its name; says whether it was clicked.
fn tile(ui: &mut Ui, name: &str, picture: Picture, enabled: bool, chosen: bool) -> bool {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(vec2(TILE[0], TILE[1]), sense);
    let resp = if enabled { resp } else { resp.on_hover_text(tr("Nothing to make here yet.")) };
    frame(ui, rect, chosen || (enabled && resp.hovered()), chosen);
    let square = Rect::from_center_size(pos2(rect.center().x, rect.top() + 6.0 + PICTURE / 2.0), vec2(PICTURE, PICTURE));
    let colour = if enabled { TEXT() } else { MUTED() };
    paint_picture(ui.painter(), square, picture, enabled, colour);
    // Each line of the name in the middle of the tile, small enough that no word is broken.
    let width = TILE[0] - 8.0;
    let mut size = NAME_SIZE;
    let mut words = name_lines(ui, name, size, width, colour);
    while size > NAME_SMALLEST && broken(ui, name, size, width) {
        size -= 0.5;
        words = name_lines(ui, name, size, width, colour);
    }
    let at = pos2(rect.center().x, square.bottom() + 4.0);
    ui.painter().galley(at, words, colour);
    // Read out with its name, and as not working when it has nothing in it.
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, name));
    enabled && resp.clicked()
}

/// The name centred in lines no wider than `width`.
fn name_lines(ui: &Ui, name: &str, size: f32, width: f32, colour: egui::Color32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(name.to_string(), FontId::proportional(size), colour, width);
    job.halign = egui::Align::Center;
    ui.fonts_mut(|f| f.layout_job(job))
}

/// Whether a word of `name` is wider than `width` at this size, and so would be broken.
fn broken(ui: &Ui, name: &str, size: f32, width: f32) -> bool {
    let font = FontId::proportional(size);
    name.split_whitespace().any(|word| ui.painter().layout_no_wrap(word.to_string(), font.clone(), TEXT()).size().x > width)
}

/// One model's row across the tab: its picture on the left, its name in bold over what it is, muted.
/// Says whether it was clicked.
fn row(ui: &mut Ui, name: &str, about: &str, picture: Picture, chosen: bool) -> bool {
    let height = ROW_PICTURE + 2.0 * ROW_PAD;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    frame(ui, rect, chosen || resp.hovered(), chosen);
    let square = Rect::from_min_size(rect.min + vec2(ROW_PAD, ROW_PAD), vec2(ROW_PICTURE, ROW_PICTURE));
    paint_picture(ui.painter(), square, picture, true, TEXT());
    let left = square.right() + ROW_PAD + 3.0;
    let width = (rect.right() - ROW_PAD - left).max(20.0);
    let title = {
        let mut job = egui::text::LayoutJob::simple_singleline(name.to_string(), FontId::proportional(ROW_NAME_SIZE), TEXT());
        job.wrap = egui::text::TextWrapping::truncate_at_width(width);
        ui.painter().layout_job(job)
    };
    let mut job = egui::text::LayoutJob::simple(about.to_string(), FontId::proportional(ROW_ABOUT_SIZE), MUTED(), width);
    job.wrap.max_rows = ROW_ABOUT_LINES;
    let text = ui.painter().layout_job(job);
    let cut = title.elided || text.elided;
    let top = rect.center().y - (title.size().y + 2.0 + text.size().y) / 2.0;
    let name_at = pos2(left, top);
    // Bold by drawing the name twice, as the headings are.
    ui.painter().galley(name_at, title.clone(), TEXT());
    ui.painter().galley(name_at + vec2(0.7, 0.0), title.clone(), TEXT());
    ui.painter().galley(pos2(left, top + title.size().y + 2.0), text, MUTED());
    // Read out with its name as the label and what it is as its value: the text is painted, so nothing else says it.
    resp.widget_info(|| egui::WidgetInfo {
        current_text_value: Some(about.to_string()),
        ..egui::WidgetInfo::labeled(egui::Role::Button, true, name)
    });
    let resp = if cut { resp.on_hover_text(format!("{name}: {about}")) } else { resp };
    resp.clicked()
}

/// The card behind a tile or a row; the edge in the accent colour when `lit`, heavier when `chosen`.
fn frame(ui: &Ui, rect: Rect, lit: bool, chosen: bool) {
    let edge = if lit { ACCENT } else { LINE() };
    ui.painter().rect(rect, 6.0, theme::INPUT(), Stroke::new(if chosen { 1.6 } else { 1.0 }, edge), StrokeKind::Inside);
}

/// A tile's or a row's picture in `square`.
fn paint_picture(painter: &Painter, square: Rect, picture: Picture, enabled: bool, colour: egui::Color32) {
    match picture {
        Picture::Lines(lines) => preview::paint(painter, square, lines, Stroke::new(1.1, colour)),
        Picture::Icon(icon) => icons::paint(painter, square.shrink(4.0), icon, enabled),
        Picture::Empty => {
            painter.rect_stroke(square.shrink(10.0), 4.0, Stroke::new(1.0, MUTED()), StrokeKind::Inside);
        }
    }
}
