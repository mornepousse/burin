//! Codes drawn small: the kinds in their list, and the one being made.

use super::codes_state::CodesState;
use crate::codes::{Code, CodeKind, Picture};
use crate::ui::app::App;
use crate::ui::theme::{CARD, MUTED};
use egui::{vec2, Align2, Color32, ColorImage, Context, CornerRadius, FontId, Rect, Sense, TextureHandle, Ui, Vec2};

/// The room the picture of a kind has in the list.
pub(super) const IN_LIST: Vec2 = vec2(52.0, 38.0);
/// How tall the code being made is drawn.
const PREVIEW_HEIGHT: f32 = 110.0;
/// The bare rim of a code's picture.
const RIM: f32 = 3.0;
/// How many dots make one of the screen's, across and down, so that edges come out smooth.
const FINER: usize = 4;

impl CodesState {
    /// The picture of a kind, from a code of it.
    pub(super) fn picture(&mut self, ctx: &Context, kind: CodeKind) -> Option<TextureHandle> {
        let made = self.pictures.entry(kind).or_insert_with(|| texture(ctx, &sample(kind), IN_LIST - Vec2::splat(2.0 * RIM)));
        made.clone()
    }
}

impl App {
    /// The code being made, as it will look.
    pub(in crate::ui::drawing) fn code_preview(&mut self, ui: &mut Ui, code: &Code) {
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), PREVIEW_HEIGHT), Sense::hover());
        ui.painter().rect_filled(area, 8.0, CARD());
        let room = area.size() - vec2(16.0, 16.0);
        let seen = &mut self.shape_windows.codes.preview;
        if seen.as_ref().is_none_or(|(of, size, _)| of != code || *size != room) {
            *seen = Some((code.clone(), room, texture(ui.ctx(), code, room - Vec2::splat(2.0 * RIM))));
        }
        match seen {
            Some((_, _, Some(made))) => paint(ui, area, made, code.look.inverted),
            _ => {
                ui.painter().text(area.center(), Align2::CENTER_CENTER, "?", FontId::proportional(28.0), MUTED());
            }
        }
    }
}

/// A picture in the middle of a place, on white, or on black when the light parts are cut.
pub(super) fn paint(ui: &Ui, place: Rect, made: &TextureHandle, inverted: bool) {
    let size = made.size_vec2() / ui.ctx().pixels_per_point();
    let at = Rect::from_center_size(place.center(), size);
    let ground = if inverted { Color32::BLACK } else { Color32::WHITE };
    ui.painter().rect_filled(at.expand(RIM), CornerRadius::same(3), ground);
    let whole = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    ui.painter().image(made.id(), at, whole, if inverted { Color32::WHITE } else { Color32::BLACK });
}

/// A code of this kind, with bars of their usual height.
fn sample(kind: CodeKind) -> Code {
    let mut code = Code::new(kind, kind.sample(), 1.0);
    if let Ok(shapes) = code.shapes() {
        code.look.bar_height = kind.usual_height() * shapes.module;
    }
    code
}

/// What the code cuts as a picture no larger than `room`, white with the share that is cut for its
/// transparency. None when its text can't be a code.
fn texture(ctx: &Context, code: &Code, room: Vec2) -> Option<TextureHandle> {
    let shapes = code.shapes().ok()?;
    let room = room * ctx.pixels_per_point();
    let dots = (f64::from(room.x) / shapes.width).min(f64::from(room.y) / shapes.height);
    let (size, shades) = Picture::of_outlines(&shapes, dots * FINER as f64).shades(FINER);
    if size.contains(&0) {
        return None;
    }
    let pixels = shades.into_iter().map(Color32::from_white_alpha).collect();
    Some(ctx.load_texture("code", ColorImage::new(size, pixels), egui::TextureOptions::LINEAR))
}
