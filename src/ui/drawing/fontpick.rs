//! The font list of the text tools: each font's name drawn in that font, bold, italic and
//! alignment. The fonts themselves, and the shapes of the letters, are in fonts.rs.

use crate::fonts::*;
use ab_glyph::{Font, FontVec, ScaleFont};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// How many recently chosen fonts head the list.
const MOST_RECENT: usize = 5;

/// The settings file that keeps the recently chosen fonts, one name a line.
const RECENT_FILE: &str = "recent-fonts.txt";

/// Set in the context's data to open the font list at the next frame.
pub(crate) const OPEN_FONT_LIST: &str = "open-font-list";

/// How tall a font's name is drawn in the list, in points.
const PREVIEW_SIZE: f32 = 18.0;

/// The widest a name's picture gets, in points.
const PREVIEW_WIDTH: f32 = 230.0;

/// The picture of a font's name in that font, made the first time its line shows and kept. None when the
/// font can't be read or has no letters for its own name (a font of symbols): the name is written plainly then.
/// The second part says it is a font of symbols: its name is then written plainly, with the picture after it.
type Preview = Option<(egui::TextureHandle, bool)>;

/// The font, bold, italic and alignment of a text. True if any changed.
pub(super) fn style_picker(ui: &mut egui::Ui, style: &mut TextStyle) -> bool {
    let before = style.clone();
    ui.horizontal(|ui| {
        ui.label(crate::i18n::tr("Font:"));
        open_font_list_if_asked(ui);
        egui::ComboBox::from_id_salt("text-font").width(150.0).selected_text(shown_name(&style.font)).show_ui(ui, |ui| {
            font_list(ui, style);
        });
    });
    ui.horizontal(|ui| {
        ui.toggle_value(&mut style.bold, crate::i18n::tr("Bold"));
        ui.toggle_value(&mut style.italic, egui::RichText::new(crate::i18n::tr("Italic")).italics());
        ui.toggle_value(&mut style.vertical, crate::i18n::tr("Upright"))
            .on_hover_text(crate::i18n::tr("Letters one under another, each standing up, as with a font whose name starts with @"));
    });
    ui.horizontal(|ui| {
        ui.selectable_value(&mut style.align, TextAlign::Left, crate::i18n::tr("Left"));
        ui.selectable_value(&mut style.align, TextAlign::Centre, crate::i18n::tr("Centre"));
        ui.selectable_value(&mut style.align, TextAlign::Right, crate::i18n::tr("Right"));
    });
    text_spacing_row(ui, style);
    font_notes(ui, style);
    *style != before
}

/// Opens the list of fonts when a screen of the known states asked for it.
fn open_font_list_if_asked(ui: &mut egui::Ui) {
    // A screen of the known states can ask for the list to be open.
    if let Some(filter) = ui.ctx().data_mut(|d| d.remove_temp::<String>(egui::Id::unique(OPEN_FONT_LIST))) {
        let button = ui.make_persistent_id(egui::IdSalt::new("text-font"));
        egui::Popup::open_id(ui.ctx(), button.with("popup"));
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("text-font-filter"), filter));
    }
}

/// The list of fonts: a search box, those used lately, Burin's own, then the computer's.
fn font_list(ui: &mut egui::Ui, style: &mut TextStyle) {
    let filter_id = egui::Id::unique("text-font-filter");
    let mut filter: String = ui.data_mut(|d| d.get_temp(filter_id)).unwrap_or_default();
    ui.add(egui::TextEdit::singleline(&mut filter).hint_text(crate::i18n::tr("Search")).desired_width(160.0));
    ui.data_mut(|d| d.insert_temp(filter_id, filter.clone()));
    let wanted = |name: &str| filter.is_empty() || name.to_lowercase().contains(&filter.to_lowercase());
    let was = style.font.clone();
    let recent: Vec<String> = recent_fonts(ui.ctx()).into_iter().filter(|f| wanted(f)).collect();
    if !recent.is_empty() {
        ui.label(egui::RichText::new(crate::i18n::tr("Recently used")).size(11.0).color(crate::ui::theme::MUTED()));
        ui.push_id("recent-fonts", |ui| {
            for font in &recent {
                font_row(ui, &mut style.font, font);
            }
        });
        ui.separator();
    }
    font_row(ui, &mut style.font, "");
    for (name, ..) in SINGLE_LINE {
        if wanted(name) {
            font_row(ui, &mut style.font, name);
        }
    }
    let installed = families();
    if !installed.is_empty() {
        ui.separator();
    }
    for family in installed.iter().filter(|f| wanted(&f.name)) {
        font_row(ui, &mut style.font, &family.name);
    }
    if style.font != was {
        note_recent_font(ui.ctx(), &style.font);
    }
}

/// How far apart the letters and the lines of a text are.
fn text_spacing_row(ui: &mut egui::Ui, style: &mut TextStyle) {
    ui.horizontal(|ui| {
        ui.label(crate::i18n::tr("Letters:"));
        let mut percent = style.spacing * 100.0;
        if crate::ui::number(ui, &mut percent, 40.0) {
            style.spacing = (percent / 100.0).clamp(0.1, 10.0);
        }
        ui.label("%");
        ui.add_space(4.0);
        ui.label(crate::i18n::tr("Lines:"));
        if crate::ui::number(ui, &mut style.line_spacing, 36.0) {
            style.line_spacing = style.line_spacing.clamp(0.1, 20.0);
        }
    })
    .response
    .on_hover_text(crate::i18n::tr("How far apart the letters are, as a share of their widths, and the lines, in capital heights."));
}

/// What to know about the chosen font: its letters are lines, or this computer doesn't have it.
fn font_notes(ui: &mut egui::Ui, style: &TextStyle) {
    if is_single_line(&style.font) {
        ui.label(
            egui::RichText::new(crate::i18n::tr("Each letter is lines, not outlines: engrave along them, with the tool on the line."))
                .size(12.0)
                .color(crate::ui::theme::MUTED()),
        );
    } else if !style.font.is_empty() && !families().iter().any(|f| f.name == style.font) {
        ui.label(
            egui::RichText::new(crate::i18n::tr("This computer doesn't have this font: Burin's own is used."))
                .size(12.0)
                .color(crate::ui::theme::WARNING),
        );
    }
}

/// `text` written in `font`, `px` pixels from the top of its tallest letter to the bottom of its lowest,
/// as white with the letters' coverage for its transparency, cut at `widest` pixels.
fn name_picture(font: &impl Font, text: &str, px: f32, widest: f32) -> Option<egui::ColorImage> {
    let missing = text.chars().filter(|c| !c.is_whitespace() && font.glyph_id(*c).0 == 0).count();
    if missing * 2 > text.chars().filter(|c| !c.is_whitespace()).count() {
        return None;
    }
    let scaled = font.as_scaled(ab_glyph::PxScale::from(px));
    let (ascent, descent) = (scaled.ascent(), scaled.descent());
    let mut caret = 0.0f32;
    let mut glyphs = Vec::new();
    let mut previous = None;
    for ch in text.chars() {
        let id = font.glyph_id(ch);
        if let Some(p) = previous {
            caret += scaled.kern(p, id);
        }
        glyphs.push(id.with_scale_and_position(px, ab_glyph::point(caret, ascent)));
        caret += scaled.h_advance(id);
        previous = Some(id);
        if caret > widest {
            break;
        }
    }
    let (w, h) = (caret.min(widest).ceil().max(1.0) as usize, (ascent - descent).ceil().max(1.0) as usize);
    let mut alpha = vec![0f32; w * h];
    for glyph in glyphs {
        let Some(outlined) = font.outline_glyph(glyph) else { continue };
        let b = outlined.px_bounds();
        outlined.draw(|x, y, c| {
            let (px, py) = (b.min.x as i32 + x as i32, b.min.y as i32 + y as i32);
            if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
                let a = &mut alpha[py as usize * w + px as usize];
                *a = (*a + c).min(1.0);
            }
        });
    }
    let pixels = alpha.iter().map(|a| egui::Color32::from_white_alpha((a * 255.0).round() as u8)).collect();
    Some(egui::ColorImage::new([w, h], pixels))
}

/// The fonts chosen lately that this computer has, the last one first: read once from the settings.
fn recent_fonts(ctx: &egui::Context) -> Vec<String> {
    let id = egui::Id::unique("recent-fonts");
    if let Some(list) = ctx.data(|d| d.get_temp::<Vec<String>>(id)) {
        return list;
    }
    let known = |name: &str| is_single_line(name) || families().iter().any(|f| f.name == name);
    let kept = crate::ui::settings::read(RECENT_FILE).unwrap_or_default();
    let list: Vec<String> = kept.lines().filter(|l| known(l)).take(MOST_RECENT).map(str::to_string).collect();
    ctx.data_mut(|d| d.insert_temp(id, list.clone()));
    list
}

/// Puts `font` first among the recent ones (Burin's own, always first in the list, isn't among them).
fn note_recent_font(ctx: &egui::Context, font: &str) {
    if font.is_empty() {
        return;
    }
    let mut list = recent_fonts(ctx);
    list.retain(|f| f != font);
    list.insert(0, font.to_string());
    list.truncate(MOST_RECENT);
    crate::ui::settings::write(RECENT_FILE, list.join("\n"));
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("recent-fonts"), list));
}

/// One line of the font list: the font's name written in that font, so it shows what it looks like.
fn font_row(ui: &mut egui::Ui, chosen: &mut String, font: &str) {
    let height = PREVIEW_SIZE + 8.0;
    let width = ui.available_width().max(PREVIEW_WIDTH + 12.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    let response = response.on_hover_text(shown_name(font));
    // What a screen reader says, and what the tests look for.
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, *chosen == font, shown_name(font)));
    if response.clicked() {
        *chosen = font.to_string();
    }
    if !ui.is_rect_visible(rect) {
        return;
    }
    let visuals = ui.style().interact_selectable(&response, *chosen == font);
    if *chosen == font || response.hovered() {
        ui.painter().rect_filled(rect, 3.0, visuals.weak_bg_fill);
    }
    let colour = visuals.text_color();
    let left = rect.left() + 6.0;
    if let Some((_, upright, _)) = SINGLE_LINE.iter().find(|(name, ..)| *name == font) {
        // Lines, as the tool will follow them.
        paint_single_line_name(ui, rect, left, font, upright, colour);
        return;
    }
    let texture = if font.is_empty() { None } else { preview_texture(ui.ctx(), font) };
    paint_font_name(ui, rect, left, font, colour, texture);
}

/// A single-line font's name drawn in its own lines, as the tool will follow them.
fn paint_single_line_name(ui: &egui::Ui, rect: egui::Rect, left: f32, font: &str, upright: &'static str, colour: egui::Color32) {
    let glyphs = single_glyphs(upright);
    let base = rect.center().y + PREVIEW_SIZE * 0.4;
    for path in single_line(font, f64::from(PREVIEW_SIZE * 0.7), [0.0, 0.0], glyphs, false, &TextStyle::default(), &mut Vec::new()) {
        let pts: Vec<egui::Pos2> =
            path.pts.iter().map(|p| egui::pos2(left + p[0] as f32, base - p[1] as f32)).filter(|p| p.x < rect.right() - 4.0).collect();
        ui.painter().add(egui::Shape::line(pts, egui::Stroke::new(1.2, colour)));
    }
}

/// A font's name as its picture shows it, or in plain letters when it has none.
fn paint_font_name(ui: &egui::Ui, rect: egui::Rect, left: f32, font: &str, colour: egui::Color32, texture: Preview) {
    match texture {
        Some((t, symbol)) => {
            let mut left = left;
            if symbol {
                // The name plainly, then the font's own pictures 5 points after it.
                let name = ui.painter().text(
                    egui::pos2(left, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    shown_name(font),
                    egui::FontId::proportional(14.0),
                    colour,
                );
                left = name.right() + 5.0;
            }
            let size = t.size_vec2() / ui.ctx().pixels_per_point();
            let shown = egui::vec2(size.x.min((rect.right() - 6.0 - left).max(0.0)), size.y);
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(shown.x / size.x.max(1.0), 1.0));
            let at = egui::Rect::from_min_size(egui::pos2(left, rect.center().y - shown.y / 2.0), shown);
            ui.painter().image(t.id(), at, uv, colour);
        }
        None => {
            ui.painter().text(
                egui::pos2(left, rect.center().y),
                egui::Align2::LEFT_CENTER,
                shown_name(font),
                egui::FontId::proportional(14.0),
                colour,
            );
        }
    }
}

/// The single-line letters of a font's drawing, read once.
fn single_glyphs(src: &'static str) -> &'static [Stroked] {
    static READ: OnceLock<Mutex<HashMap<usize, &'static [Stroked]>>> = OnceLock::new();
    let key = src.as_ptr() as usize;
    let map = READ.get_or_init(Default::default);
    let mut map = map.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    map.entry(key).or_insert_with(|| Box::leak(parse_jhf(src).into_boxed_slice()))
}

fn preview_texture(ctx: &egui::Context, font: &str) -> Preview {
    let id = egui::Id::unique("font-previews");
    let cached: Option<Preview> = ctx.data_mut(|d| d.get_temp::<HashMap<String, Preview>>(id).and_then(|m| m.get(font).cloned()));
    if let Some(t) = cached {
        return t;
    }
    let family = families().iter().find(|f| f.name == font)?;
    // Regular weight for each one (400).
    let loaded = pick_face(family, false, false).and_then(|(face, _)| {
        // Read for the picture only, not kept: going down the whole list mustn't keep every font in memory.
        let bytes = crate::platform::read(&face.path).ok()?;
        FontVec::try_from_vec_and_index(bytes, face.index).ok()
    });
    let (px, widest) = (PREVIEW_SIZE * ctx.pixels_per_point(), PREVIEW_WIDTH * ctx.pixels_per_point());
    let made = loaded.and_then(|f| {
        match name_picture(&f, font, px, widest) {
            Some(image) => Some((image, false)),
            // Symbol fonts keep their pictures where Windows looks for them: from U+F000 on.
            None => name_picture(&f, &symbol_text(font), px, widest * 0.5).map(|image| (image, true)),
        }
    });
    let made = made.map(|(image, symbol)| (ctx.load_texture(format!("font-preview-{font}"), image, egui::TextureOptions::LINEAR), symbol));
    ctx.data_mut(|d| {
        let mut map: HashMap<String, Preview> = d.get_temp(id).unwrap_or_default();
        map.insert(font.to_string(), made.clone());
        d.insert_temp(id, map);
    });
    made
}

#[cfg(test)]
mod tests {
    use super::*;
    use ab_glyph::FontRef;

    #[test]
    fn a_fonts_name_is_drawn_in_that_font() {
        let font = FontRef::try_from_slice(epaint_default_fonts::UBUNTU_LIGHT).unwrap();
        let image = name_picture(&font, "Ubuntu", 18.0, 230.0).expect("a picture");
        assert!(image.size[0] > 30 && image.size[1] >= 18, "{:?}", image.size);
        assert!(image.pixels.iter().any(|p| p.a() > 200), "the letters show");
        assert!(name_picture(&font, "\u{E000}\u{E001}", 18.0, 230.0).is_none(), "no letters for it: named plainly");
        let wide = name_picture(&font, &"W".repeat(80), 18.0, 230.0).unwrap();
        assert!(wide.size[0] <= 230, "cut to the list's width");
    }
}
