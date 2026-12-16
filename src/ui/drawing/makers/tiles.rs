//! The families and their models as tiles, each with a picture: the pieces the model makes, drawn
//! from its start values; for the box, the box maker's icon.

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

/// The models of the family open, as tiles; the box first among the boxes. Says whether the box
/// was clicked.
pub(super) fn models(ui: &mut Ui, state: &mut MakersState, doc: &Doc) -> bool {
    let family = state.family();
    let mut the_box = false;
    ui.horizontal_wrapped(|ui| {
        if family == Family::Boxes {
            the_box = tile(ui, tr("Box"), Picture::Icon(Icon::BoxMaker), true, false);
        }
        let shown: Vec<&'static Maker> = catalogue().iter().filter(|m| m.family == family).collect();
        for maker in shown {
            let chosen = state.chosen().is_some_and(|m| m.key == maker.key);
            if tile(ui, tr(maker.name), Picture::Lines(state.thumbnail(maker, doc)), true, chosen) {
                state.choose(maker);
            }
        }
    });
    the_box
}

/// One tile, its picture over its name; says whether it was clicked.
fn tile(ui: &mut Ui, name: &str, picture: Picture, enabled: bool, chosen: bool) -> bool {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(vec2(TILE[0], TILE[1]), sense);
    let resp = if enabled { resp } else { resp.on_hover_text(tr("Nothing to make here yet.")) };
    let edge = if chosen || (enabled && resp.hovered()) { ACCENT } else { LINE() };
    ui.painter().rect(rect, 6.0, theme::INPUT(), Stroke::new(if chosen { 1.6 } else { 1.0 }, edge), StrokeKind::Inside);
    let square = Rect::from_center_size(pos2(rect.center().x, rect.top() + 6.0 + PICTURE / 2.0), vec2(PICTURE, PICTURE));
    let colour = if enabled { TEXT() } else { MUTED() };
    paint_picture(ui.painter(), square, picture, enabled, colour);
    // Each line of the name in the middle of the tile.
    let mut job = egui::text::LayoutJob::simple(name.to_string(), FontId::proportional(NAME_SIZE), colour, TILE[0] - 8.0);
    job.halign = egui::Align::Center;
    let words = ui.fonts_mut(|f| f.layout_job(job));
    let at = pos2(rect.center().x, square.bottom() + 4.0);
    ui.painter().galley(at, words, colour);
    // Read out with its name, and as not working when it has nothing in it.
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, name));
    enabled && resp.clicked()
}

/// A tile's picture in `square`.
fn paint_picture(painter: &Painter, square: Rect, picture: Picture, enabled: bool, colour: egui::Color32) {
    match picture {
        Picture::Lines(lines) => preview::paint(painter, square, lines, Stroke::new(1.1, colour)),
        Picture::Icon(icon) => icons::paint(painter, square.shrink(4.0), icon, enabled),
        Picture::Empty => {
            painter.rect_stroke(square.shrink(10.0), 4.0, Stroke::new(1.0, MUTED()), StrokeKind::Inside);
        }
    }
}
