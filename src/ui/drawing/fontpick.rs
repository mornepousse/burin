//! The font list of the text tools: each font's name drawn in that font, bold, italic and
//! alignment. The fonts themselves, and the shapes of the letters, are in fonts.rs.

use crate::fonts::*;
use crate::ui::icons::Icon;
use crate::ui::illustrations::Pic;
use ab_glyph::{Font, FontVec, ScaleFont};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

/// How many recently chosen fonts head the list.
const MOST_RECENT: usize = 5;

/// The settings file that keeps the recently chosen fonts, one name a line.
const RECENT_FILE: &str = "recent-fonts.txt";

/// Set in the context's data to open the font list at the next frame.
pub(crate) const OPEN_FONT_LIST: &str = "open-font-list";

/// How tall the list of fonts gets, in points.
const LIST_HEIGHT: f32 = 420.0;

/// How tall a font's name is drawn in the list, in points.
const PREVIEW_SIZE: f32 = 18.0;

/// The widest a name's picture gets, in points.
const PREVIEW_WIDTH: f32 = 230.0;

/// The picture of a font's name in that font, made the first time its line shows and kept. None when the
/// font can't be read or has no letters for its own name (a font of symbols): the name is written plainly then.
/// The second part says it is a font of symbols: its name is then written plainly, with the picture after it.
type Preview = Option<(egui::TextureHandle, bool)>;

/// The font, bold, italic and alignment of `text`. True if any changed.
pub(super) fn style_picker(ui: &mut egui::Ui, style: &mut TextStyle, text: &str) -> bool {
    let before = style.clone();
    let weights = family(&style.font).filter(|f| f.has_weights()).map_or_else(Vec::new, Family::weights);
    ui.horizontal(|ui| {
        ui.label(crate::i18n::tr("Font:"));
        open_font_list_if_asked(ui);
        font_box(ui, &mut style.font);
    });
    if style.font != before.font {
        take_weight(style);
    }
    ui.horizontal(|ui| {
        if weights.is_empty() {
            bold_button(ui, style);
        } else {
            weight_box(ui, style, &weights);
        }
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
    ui.horizontal_wrapped(|ui| letter_choices(ui, style));
    font_notes(ui, style, text);
    *style != before
}

/// The box that shows a font's name and opens the list of fonts.
pub(super) fn font_box(ui: &mut egui::Ui, font: &mut String) {
    egui::ComboBox::from_id_salt("text-font")
        .width(150.0)
        .height(LIST_HEIGHT)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .selected_text(shown_name(font))
        .show_ui(ui, |ui| font_list(ui, font));
}

/// The family of this name, when the computer has it.
fn family(name: &str) -> Option<&'static Family> {
    families().iter().find(|f| f.name == name)
}

/// A font just chosen that comes in several weights is written in its plain one or its bold one.
fn take_weight(style: &mut TextStyle) {
    let several = family(&style.font).is_some_and(Family::has_weights);
    if several {
        style.weight = if style.bold || style.weight >= BOLD { BOLD } else { NORMAL };
    } else {
        style.bold |= style.weight >= BOLD;
        style.weight = 0;
    }
}

/// The weights of a font that comes in more than plain and bold.
fn weight_box(ui: &mut egui::Ui, style: &mut TextStyle, weights: &[u16]) {
    let now = match style.weight {
        0 if style.bold => BOLD,
        0 => NORMAL,
        weight => weight,
    };
    egui::ComboBox::from_id_salt("text-weight").width(80.0).selected_text(weight_name(now)).show_ui(ui, |ui| {
        for weight in weights {
            if ui.selectable_label(style.weight == *weight, weight_name(*weight)).clicked() {
                (style.weight, style.bold) = (*weight, false);
            }
        }
    });
}

fn weight_name(weight: u16) -> String {
    let name = match weight {
        100 => "Thin",
        200 => "Extra light",
        300 => "Light weight",
        400 => "Regular",
        500 => "Medium",
        600 => "Semi-bold",
        700 => "Bold",
        800 => "Extra bold",
        900 => "Black",
        other => return other.to_string(),
    };
    crate::i18n::tr(name).to_string()
}

/// The Bold button, greyed for a single-line font that has no bold: its lines have no thickness.
fn bold_button(ui: &mut egui::Ui, style: &mut TextStyle) {
    let can = single_line_font(&style.font).is_none_or(|f| f.has_bold());
    ui.add_enabled_ui(can, |ui| ui.toggle_value(&mut style.bold, crate::i18n::tr("Bold")))
        .inner
        .on_disabled_hover_text(crate::i18n::tr("This font is drawn with lines, which have no thickness: it has no bold."));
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

/// The list of fonts: a search box, all of them or only the single-line ones, those used lately,
/// Burin's own, the computer's, then the single-line ones.
fn font_list(ui: &mut egui::Ui, chosen: &mut String) {
    let filter_id = egui::Id::unique("text-font-filter");
    let mut filter: String = ui.data_mut(|d| d.get_temp(filter_id)).unwrap_or_default();
    ui.add(egui::TextEdit::singleline(&mut filter).hint_text(crate::i18n::tr("Search")).desired_width(160.0));
    ui.data_mut(|d| d.insert_temp(filter_id, filter.clone()));
    let only_lines = lines_only_pills(ui, is_single_line(chosen));
    let filter = filter.to_lowercase();
    let wanted = |name: &str| filter.is_empty() || shown_name(name).to_lowercase().contains(&filter);
    let was = chosen.clone();
    let of_kind = |name: &String| wanted(name) && (!only_lines || is_single_line(name));
    let recent: Vec<String> = recent_fonts(ui.ctx()).into_iter().filter(of_kind).collect();
    if !recent.is_empty() {
        list_heading(ui, crate::i18n::tr("Recently used"));
        ui.push_id("recent-fonts", |ui| {
            for font in &recent {
                font_row(ui, chosen, font);
            }
        });
        ui.separator();
    }
    if !only_lines {
        font_row(ui, chosen, "");
        for family in families().iter().filter(|f| wanted(&f.name)) {
            font_row(ui, chosen, &family.name);
        }
    }
    single_line_rows(ui, chosen, wanted);
    ui.separator();
    if super::fontfiles::font_file_button(ui) {
        ui.close();
    }
    if *chosen != was {
        note_recent_font(ui.ctx(), chosen);
        // The next search starts afresh.
        ui.data_mut(|d| d.remove::<String>(filter_id));
    }
}

/// All the fonts, or only those drawn with lines: the two buttons over the list. True for the second,
/// which is so at first when the text's font is one of them.
fn lines_only_pills(ui: &mut egui::Ui, at_first: bool) -> bool {
    let id = egui::Id::unique("text-font-lines-only");
    let mut only_lines = ui.data_mut(|d| d.get_temp(id)).unwrap_or(at_first);
    let choices = [
        (Some(Pic::Icon(Icon::Text)), crate::i18n::tr("All fonts")),
        (Some(Pic::Icon(Icon::SingleLineText)), crate::i18n::tr("Single line")),
    ];
    if let Some(chosen) = crate::ui::pictured_pills(ui, &choices, usize::from(only_lines)) {
        only_lines = chosen == 1;
        ui.data_mut(|d| d.insert_temp(id, only_lines));
    }
    only_lines
}

/// The single-line fonts, those of each look under its name.
fn single_line_rows(ui: &mut egui::Ui, chosen: &mut String, wanted: impl Fn(&str) -> bool) {
    for kind in SingleLineKind::ALL {
        let fonts: Vec<&SingleLineFont> = SINGLE_LINE.iter().filter(|f| f.kind == kind && wanted(f.name)).collect();
        if !fonts.is_empty() {
            ui.add_space(4.0);
            list_heading(ui, &tf!("Single line: {}", kind.title()));
            for font in fonts {
                font_row(ui, chosen, font.name);
            }
        }
    }
}

/// The name of a part of the list.
fn list_heading(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).size(11.0).color(crate::ui::theme::MUTED()));
}

/// How far apart the letters and the lines of a text are.
fn text_spacing_row(ui: &mut egui::Ui, style: &mut TextStyle) {
    ui.horizontal_wrapped(|ui| {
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

/// How the letters sit by each other: the choices only outlined letters have.
fn letter_choices(ui: &mut egui::Ui, style: &mut TextStyle) {
    if is_single_line(&style.font) {
        return;
    }
    ui.checkbox(&mut style.kerning, crate::i18n::tr("Kerning"))
        .on_hover_text(crate::i18n::tr("Brings closer the pairs of letters the font's maker said to, such as A and V."));
    ui.checkbox(&mut style.joined, crate::i18n::tr("Join letters that touch")).on_hover_text(crate::i18n::tr(
        "Where letters overlap, as in a joined script, they make one outline: the tool doesn't cut between them.",
    ));
}

/// What to know about the chosen font: its letters are lines, or this computer doesn't have it.
fn font_notes(ui: &mut egui::Ui, style: &TextStyle, text: &str) {
    let missing = letters_missing(text, style);
    if !missing.is_empty() {
        // How many too: Burin may not have them to show either.
        let said = tf!(
            "Letters this font doesn't have: {} ({})",
            missing.chars().count(),
            missing.chars().take(12).map(String::from).collect::<Vec<_>>().join(" ")
        );
        ui.label(egui::RichText::new(said).size(12.0).color(crate::ui::theme::WARNING));
    }
    if is_single_line(&style.font) {
        ui.label(
            egui::RichText::new(crate::i18n::tr("Each letter is lines, not outlines: engrave along them, with the tool on the line."))
                .size(12.0)
                .color(crate::ui::theme::MUTED()),
        );
    } else if !has_font(&style.font) {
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
    let known = |name: &str| !name.is_empty() && has_font(name);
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
        ui.close();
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
    if let Some(font) = single_line_font(font) {
        paint_single_line_name(ui, rect, left, font, colour);
        return;
    }
    let texture = if font.is_empty() { None } else { preview_texture(ui.ctx(), font) };
    paint_font_name(ui, rect, left, font, colour, texture);
}

/// A single-line font's name drawn in its own lines, as the tool will follow them.
fn paint_single_line_name(ui: &egui::Ui, rect: egui::Rect, left: f32, font: &SingleLineFont, colour: egui::Color32) {
    let base = rect.center().y + PREVIEW_SIZE * 0.4;
    let style = TextStyle { font: font.name.to_string(), ..Default::default() };
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    for path in text_paths(font.label(), f64::from(PREVIEW_SIZE * 0.7), [0.0, 0.0], &style) {
        let mut pts: Vec<egui::Pos2> = path.pts.iter().map(|p| egui::pos2(left + p[0] as f32, base - p[1] as f32)).collect();
        // Steps finer than the screen's dots blot the line.
        let last = pts.last().copied();
        pts.dedup_by(|b, a| a.distance(*b) < 0.8);
        pts.extend(last.filter(|end| pts.last() != Some(end)));
        painter.add(egui::Shape::line(pts, egui::Stroke::new(1.2, colour)));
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

fn preview_texture(ctx: &egui::Context, font: &str) -> Preview {
    let id = egui::Id::unique("font-previews");
    // Shared, not copied each time a line of the list asks.
    let kept: Arc<Mutex<HashMap<String, Preview>>> = ctx.data_mut(|d| d.get_temp_mut_or_default::<Arc<Mutex<_>>>(id).clone());
    if let Some(made) = kept.lock().unwrap_or_else(PoisonError::into_inner).get(font) {
        return made.clone();
    }
    let loaded = face_of_weight(family(font)?, NORMAL, false).and_then(|(face, _)| {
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
    kept.lock().unwrap_or_else(PoisonError::into_inner).insert(font.to_string(), made.clone());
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
