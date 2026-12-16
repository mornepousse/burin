//! The look of the program: quiet graphite panels that stay out of the way of the work, soft
//! rounded controls, the orange of the logo only for what acts or is chosen, and a pale sheet to draw on.
//! The panels take the logo's grounds: deep slate in the dark look, cream in the light one.

use crate::i18n::tr;
use egui::{Color32, CornerRadius, FontId, Stroke};
use std::sync::atomic::{AtomicBool, Ordering};

/// The one bright colour: what is active or chosen. The orange of the logo's block, exactly.
pub(super) const ACCENT: Color32 = Color32::from_rgb(255, 122, 0);
/// The holes of the parts about to be nested.
pub(super) const NEST_HOLE: Color32 = Color32::from_rgb(62, 178, 196);
/// For saying to be careful, and only that.
pub(super) const WARNING: Color32 = Color32::from_rgb(245, 176, 65);
/// The material in the 2D view: stays light, so shapes read as ink on a sheet.
pub(super) const SHEET: Color32 = Color32::from_rgb(249, 248, 245);
/// Lines and letters drawn on the sheet.
pub(super) const SHEET_INK: Color32 = Color32::from_rgb(24, 26, 30);
/// Text on a button in the bright colour.
pub(super) const ON_ACCENT: Color32 = Color32::from_rgb(43, 22, 9);
/// What is selected on the sheet.
pub(super) const PICK: Color32 = Color32::from_rgb(222, 38, 120);
/// Dimensions on the drawing: their text, arrows and lines, apart from the shapes' own colours.
pub(super) const DIMENSION: Color32 = Color32::from_rgb(0, 132, 96);
/// Cutting moves over the 3D view.
pub(super) const CUT: Color32 = Color32::from_rgb(92, 200, 255);
/// Fast moves above the material, over the 3D view.
pub(super) const RAPID: Color32 = Color32::from_rgb(255, 112, 92);
/// Going straight down into the material: told apart from coming back up.
pub(super) const PLUNGE: Color32 = Color32::from_rgb(0, 220, 220);
/// Coming straight back up out of the material.
pub(super) const RETRACT: Color32 = Color32::from_rgb(60, 205, 90);
/// The rulers while the bottom side of a two-sided job is worked on: `0x64C2ED` as Windows keeps colours, blue first.
pub(super) const BOTTOM_RULER: Color32 = Color32::from_rgb(
    (BOTTOM_RULER_VALUE & 0xff) as u8,
    ((BOTTOM_RULER_VALUE >> 8) & 0xff) as u8,
    ((BOTTOM_RULER_VALUE >> 16) & 0xff) as u8,
);
/// The same colour as a Windows colour value (red in the low byte).
const BOTTOM_RULER_VALUE: u32 = 6603501;
/// Joins: purple, made lighter to show on the dark view.
pub(super) const JOIN: Color32 = Color32::from_rgb(190, 100, 230);
/// The rest of a piece, and the frame around it, when one of its shapes is selected.
pub(super) const PIECE: Color32 = Color32::from_rgb(224, 74, 0);
/// Guide lines that are never cut.
pub(super) const CONSTRUCTION: Color32 = Color32::from_rgb(104, 118, 150);
/// What went wrong, said in a form.
pub(super) const ERROR: Color32 = Color32::from_rgb(255, 136, 120);

// Widths of the number boxes in the forms, and of the room kept for the label before each. They
// are many on purpose: each form was laid out by eye, and a few differ by a pixel or two. A label
// wider than its room takes what it needs (see `labelled`), so these are minimums.

/// No room kept: the label is as wide as its text.
pub(super) const LABEL_AUTO: f32 = 0.0;
/// A box with no label, nudged right by 2 pixels (the percent box beside a size).
pub(super) const LABEL_INDENT_2: f32 = 2.0;
/// A box with no label, nudged right by 4 pixels (the offset from a boundary).
pub(super) const LABEL_INDENT_4: f32 = 4.0;
/// The room for a lone "X" or "Y" before its box.
pub(super) const LABEL_AXIS: f32 = 12.0;
/// "Width" and "Height" in the Size form.
pub(super) const LABEL_SIZE_FORM: f32 = 44.0;
/// "Diameter", "Width" and "Height" in the form that modifies several shapes.
pub(super) const LABEL_BULK_FORM: f32 = 52.0;
/// "Raster" and "Stepover" of a toolpath's raster form.
pub(super) const LABEL_RASTER_ROWS: f32 = 54.0;
/// "Boundary" of a toolpath's form.
pub(super) const LABEL_BOUNDARY: f32 = 60.0;
/// The tool's rows in a toolpath form, "Alike within", and "Zero X" and "Zero Y".
pub(super) const LABEL_TOOL_ROWS: f32 = 66.0;
/// The machine's heights: "Travel at", "Slow from", "Height".
pub(super) const LABEL_MACHINE_ROWS: f32 = 70.0;
/// The nesting form's sizes: "Tool Dia. (D)", "Clearance", "Border Gap".
pub(super) const LABEL_NEST_ROWS: f32 = 74.0;
/// The texture form's cuts and lengths: "Max. Cut", "Min. Length"...
pub(super) const LABEL_TEXTURE_ROWS: f32 = 76.0;
/// The tool's own form, in the tool list.
pub(super) const LABEL_TOOL_FORM: f32 = 86.0;
/// "Angle", "Spacing", "Pitch" and "Thread depth" of the toolpath forms.
pub(super) const LABEL_ANGLE_ROWS: f32 = 90.0;
/// "Depth / Pressure" of a toolpath's depth card.
pub(super) const LABEL_DEPTH_PRESSURE: f32 = 94.0;
/// The rows of a toolpath's depth card.
pub(super) const LABEL_DEPTH_ROWS: f32 = 106.0;
/// "Gap Above Toolpath" and "Stepover" of a toolpath's form.
pub(super) const LABEL_GAP_ROWS: f32 = 110.0;
/// The two shifts of a grid of copies, whose labels are long.
pub(super) const LABEL_COPY_SHIFT: f32 = 150.0;

/// The percent box beside a size.
pub(super) const FIELD_PERCENT: f32 = 44.0;
/// The small boxes of a toolpath's options: ramps, dwell, retract gap, stepover.
pub(super) const FIELD_OPTION: f32 = 46.0;
/// The number boxes of a toolpath's cards: depths, the tool's rows.
pub(super) const FIELD_TOOLPATH: f32 = 50.0;
/// The usual number box of the left panel's forms.
pub(super) const FIELD_FORM: f32 = 54.0;
/// The same, a little wider: the offset distance, sizes, textures, boundary.
pub(super) const FIELD_FORM_WIDE: f32 = 56.0;
/// The same, wider still: the move, the gap, the bulk form, the job's thickness.
pub(super) const FIELD_FORM_WIDER: f32 = 60.0;
/// The turning point of a rotation or a size.
pub(super) const FIELD_PIVOT: f32 = 62.0;
/// The number boxes of the tool's own form.
pub(super) const FIELD_TOOL_FORM: f32 = 64.0;

/// Between two groups of fields inside a card.
pub(super) const GAP_GROUP: f32 = 4.0;
/// Between two sections of a tab.
pub(super) const GAP_SECTION: f32 = 6.0;
/// The space between the sections of the drawing tools, which stand close together.
pub(super) const GAP_TOOLS: f32 = 3.0;
/// The text boxes of the tool's own form (the form is 350 wide).
pub(super) const TOOL_TEXT_W: f32 = 340.0;

/// The light "workshop" look instead of the dark one: warm paper panels, darker family colours.
/// Burin's own, chosen in the preferences. One look for the whole program.
static LIGHT: AtomicBool = AtomicBool::new(false);
thread_local! {
    /// The look of this thread alone, which comes before the program's: tests run side by side
    /// and each keeps its own, so one that changes the look doesn't repaint the others.
    static LIGHT_HERE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

pub(super) fn light() -> bool {
    LIGHT_HERE.with(|l| l.get()).unwrap_or_else(|| LIGHT.load(Ordering::Relaxed))
}

/// Changes the look of the whole program (in tests, of the test's thread only); `setup_style` is to
/// be called again for the controls to follow.
pub(super) fn set_light(on: bool) {
    if cfg!(test) {
        LIGHT_HERE.with(|l| l.set(Some(on)));
    } else {
        LIGHT.store(on, Ordering::Relaxed);
    }
}

/// The look chosen last time, kept with the other settings.
pub(super) fn load_look() {
    if cfg!(test) {
        return;
    }
    let chosen = crate::ui::settings::read("look.txt");
    set_light(chosen.is_some_and(|t| t.trim() == "light"));
}

pub(super) fn save_look() {
    crate::ui::settings::write("look.txt", if light() { "light" } else { "dark" });
}

/// Menu and status bars, rulers.
#[allow(non_snake_case, reason = "a colour of the look, named like the constants beside it")]
pub(super) fn CHROME() -> Color32 {
    if light() {
        Color32::from_rgb(236, 230, 218)
    } else {
        Color32::from_rgb(15, 19, 25)
    }
}

/// Side panels.
#[allow(non_snake_case, reason = "a colour of the look, named like the constants beside it")]
pub(super) fn PANEL() -> Color32 {
    if light() {
        Color32::from_rgb(245, 240, 231)
    } else {
        Color32::from_rgb(27, 32, 41)
    }
}

/// Grouped controls on a panel.
#[allow(non_snake_case, reason = "a colour of the look, named like the constants beside it")]
pub(super) fn CARD() -> Color32 {
    if light() {
        Color32::from_rgb(251, 247, 239)
    } else {
        Color32::from_rgb(36, 42, 54)
    }
}

/// Buttons.
#[allow(non_snake_case, reason = "a colour of the look, named like the constants beside it")]
pub(super) fn BUTTON() -> Color32 {
    if light() {
        Color32::from_rgb(230, 222, 207)
    } else {
        Color32::from_rgb(48, 56, 71)
    }
}

#[allow(non_snake_case, reason = "a colour of the look, named like the constants beside it")]
pub(super) fn BUTTON_HOVER() -> Color32 {
    if light() {
        Color32::from_rgb(218, 207, 188)
    } else {
        Color32::from_rgb(63, 72, 91)
    }
}

/// Number boxes and lists.
#[allow(non_snake_case, reason = "a colour of the look, named like the constants beside it")]
pub(super) fn INPUT() -> Color32 {
    if light() {
        Color32::from_rgb(255, 253, 248)
    } else {
        Color32::from_rgb(12, 15, 20)
    }
}

#[allow(non_snake_case, reason = "a colour of the look, named like the constants beside it")]
pub(super) fn LINE() -> Color32 {
    if light() {
        Color32::from_rgb(212, 201, 183)
    } else {
        Color32::from_rgb(56, 64, 82)
    }
}

#[allow(non_snake_case, reason = "a colour of the look, named like the constants beside it")]
pub(super) fn TEXT() -> Color32 {
    if light() {
        Color32::from_rgb(23, 19, 15)
    } else {
        Color32::from_rgb(236, 238, 241)
    }
}

#[allow(non_snake_case, reason = "a colour of the look, named like the constants beside it")]
pub(super) fn MUTED() -> Color32 {
    if light() {
        Color32::from_rgb(96, 84, 70)
    } else {
        Color32::from_rgb(166, 173, 189)
    }
}

#[allow(non_snake_case, reason = "a colour of the look, named like the constants beside it")]
pub(super) fn FAINT() -> Color32 {
    if light() {
        Color32::from_rgb(142, 128, 112)
    } else {
        Color32::from_rgb(112, 122, 142)
    }
}

#[allow(non_snake_case, reason = "a colour of the look, named like the constants beside it")]
pub(super) fn ACCENT_SOFT() -> Color32 {
    if light() {
        Color32::from_rgb(255, 226, 196)
    } else {
        Color32::from_rgb(60, 38, 20)
    }
}

/// Around the sheet in the 2D view.
#[allow(non_snake_case, reason = "a colour of the look, named like the constants beside it")]
pub(super) fn WORKSPACE() -> Color32 {
    if light() {
        Color32::from_rgb(229, 222, 208)
    } else {
        Color32::from_rgb(10, 13, 17)
    }
}

#[allow(non_snake_case, reason = "a colour of the look, named like the constants beside it")]
pub(super) fn BACKDROP_TOP() -> Color32 {
    if light() {
        Color32::from_rgb(240, 234, 223)
    } else {
        Color32::from_rgb(40, 46, 58)
    }
}

#[allow(non_snake_case, reason = "a colour of the look, named like the constants beside it")]
pub(super) fn BACKDROP_BOTTOM() -> Color32 {
    if light() {
        Color32::from_rgb(210, 200, 183)
    } else {
        Color32::from_rgb(11, 14, 18)
    }
}

/// The fine lines of the grid on the sheet.
pub(super) const GRID_FINE: Color32 = Color32::from_rgb(226, 224, 217);
/// The bold lines of the grid on the sheet, one in every few.
pub(super) const GRID_BOLD: Color32 = Color32::from_rgb(194, 192, 184);

#[allow(non_snake_case, reason = "a colour of the look, named like the constants beside it")]
pub(super) fn GRID_FINE_DARK() -> Color32 {
    if light() {
        Color32::from_rgb(228, 220, 206)
    } else {
        Color32::from_rgb(27, 32, 41)
    }
}

#[allow(non_snake_case, reason = "a colour of the look, named like the constants beside it")]
pub(super) fn GRID_BOLD_DARK() -> Color32 {
    if light() {
        Color32::from_rgb(208, 197, 179)
    } else {
        Color32::from_rgb(40, 46, 58)
    }
}

/// A colour for each family of tools, so the panels aren't all one colour on grey: the shapes take
/// the logo's orange, sketching and 3D the gold of its top face, moving and layers are blue, editing
/// teal, repeating violet, machine files green. Burin's own.
#[allow(non_snake_case, reason = "a colour of the look, named like the constants beside it")]
pub(super) fn HUE_ORANGE() -> Color32 {
    if light() {
        Color32::from_rgb(214, 88, 0)
    } else {
        Color32::from_rgb(255, 138, 40)
    }
}

#[allow(non_snake_case, reason = "a colour of the look, named like the constants beside it")]
pub(super) fn HUE_BLUE() -> Color32 {
    if light() {
        Color32::from_rgb(46, 104, 196)
    } else {
        Color32::from_rgb(112, 168, 250)
    }
}

#[allow(non_snake_case, reason = "a colour of the look, named like the constants beside it")]
fn HUE_TEAL() -> Color32 {
    if light() {
        Color32::from_rgb(12, 140, 122)
    } else {
        Color32::from_rgb(70, 205, 190)
    }
}

#[allow(non_snake_case, reason = "a colour of the look, named like the constants beside it")]
pub(super) fn HUE_VIOLET() -> Color32 {
    if light() {
        Color32::from_rgb(122, 82, 206)
    } else {
        Color32::from_rgb(180, 142, 250)
    }
}

#[allow(non_snake_case, reason = "a colour of the look, named like the constants beside it")]
pub(super) fn HUE_AMBER() -> Color32 {
    if light() {
        Color32::from_rgb(168, 106, 0)
    } else {
        Color32::from_rgb(255, 190, 40)
    }
}

#[allow(non_snake_case, reason = "a colour of the look, named like the constants beside it")]
pub(super) fn HUE_GREEN() -> Color32 {
    if light() {
        Color32::from_rgb(52, 140, 48)
    } else {
        Color32::from_rgb(126, 212, 112)
    }
}

/// The colour of a panel section, by its title in the language shown.
pub(super) fn section_hue(title: &str) -> Option<Color32> {
    [
        (tr("Shapes"), HUE_ORANGE()),
        (tr("Move and Size"), HUE_BLUE()),
        (tr("Edit Shapes"), HUE_TEAL()),
        (tr("Offset and Repeat"), HUE_VIOLET()),
        (tr("Repeat"), HUE_VIOLET()),
        (tr("Sketch"), HUE_AMBER()),
        (tr("3D Shapes"), HUE_AMBER()),
        (tr("New Toolpath"), HUE_ORANGE()),
    ]
    .into_iter()
    .find(|(t, _)| *t == title)
    .map(|(_, c)| c)
}

/// A colour seen through the dark panels: for the soft ground under what's chosen.
pub(super) fn hue_soft(c: Color32) -> Color32 {
    let ground = PANEL();
    let share = if light() { 0.18 } else { 0.22 };
    let mix = |v: u8, g: u8| (v as f32 * share + g as f32 * (1.0 - share)) as u8;
    Color32::from_rgb(mix(c.r(), ground.r()), mix(c.g(), ground.g()), mix(c.b(), ground.b()))
}

pub(super) fn setup_style(ctx: &egui::Context) {
    install_fonts(ctx);
    // A press counts as a click however long the button stays down, as long as it doesn't move.
    ctx.options_mut(|o| o.input_options.max_click_duration = 3600.0);
    // The look chosen in the preferences, whatever the computer is set to.
    if light() {
        ctx.set_theme(egui::ThemePreference::Light);
        ctx.set_visuals(egui::Visuals::light());
    } else {
        ctx.set_theme(egui::ThemePreference::Dark);
        ctx.set_visuals(egui::Visuals::dark());
    }
    ctx.global_style_mut(|s| {
        use egui::{FontFamily::Proportional, TextStyle::*};
        s.text_styles.insert(Body, FontId::new(13.5, Proportional));
        s.text_styles.insert(Button, FontId::new(13.5, Proportional));
        s.text_styles.insert(Small, FontId::new(11.5, Proportional));
        s.text_styles.insert(Heading, FontId::new(15.5, Proportional));
        s.spacing.item_spacing = egui::vec2(6.0, 5.0);
        s.spacing.button_padding = egui::vec2(10.0, 3.0);
        s.spacing.interact_size.y = 22.0;
        let v = &mut s.visuals;
        v.override_text_color = Some(TEXT());
        v.panel_fill = PANEL();
        v.window_fill = CARD();
        v.window_stroke = Stroke::new(1.0, LINE());
        v.window_corner_radius = CornerRadius::same(12);
        v.menu_corner_radius = CornerRadius::same(8);
        v.extreme_bg_color = INPUT();
        v.faint_bg_color = CARD();
        v.selection.bg_fill = ACCENT_SOFT();
        v.selection.stroke = Stroke::new(1.0, ACCENT);
        v.hyperlink_color = ACCENT;
        let round = CornerRadius::same(6);
        let w = &mut v.widgets;
        w.noninteractive.bg_stroke = Stroke::new(1.0, LINE());
        w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT());
        w.noninteractive.corner_radius = round;
        w.inactive.weak_bg_fill = BUTTON();
        // Checkboxes and radio buttons use this one, so they stand out from the card behind them.
        w.inactive.bg_fill = if light() { Color32::from_rgb(196, 188, 175) } else { Color32::from_rgb(78, 85, 96) };
        w.inactive.bg_stroke = Stroke::NONE;
        w.inactive.fg_stroke = Stroke::new(1.0, TEXT());
        w.inactive.corner_radius = round;
        w.hovered.weak_bg_fill = BUTTON_HOVER();
        w.hovered.bg_fill = BUTTON_HOVER();
        w.hovered.bg_stroke = Stroke::new(1.0, MUTED());
        w.hovered.fg_stroke = Stroke::new(1.0, TEXT());
        w.hovered.corner_radius = round;
        w.active.weak_bg_fill = ACCENT_SOFT();
        w.active.bg_fill = ACCENT_SOFT();
        w.active.bg_stroke = Stroke::new(1.0, ACCENT);
        w.active.fg_stroke = Stroke::new(1.5, ACCENT);
        w.active.corner_radius = round;
        w.open.weak_bg_fill = BUTTON_HOVER();
        w.open.bg_fill = BUTTON_HOVER();
        w.open.corner_radius = round;
    });
}

/// How much larger the letters are drawn than their nominal size.
const TEXT_SCALE: f32 = 1.0;

/// A slightly heavier, rounder letter than egui's thin default, for reading at a glance: Noto
/// Sans at weight 500 (SIL Open Font License, see assets/fonts/NOTO-OFL.txt). egui's own fonts
/// stay behind it for any sign it lacks.
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut data = egui::FontData::from_static(include_bytes!("../../assets/fonts/NotoSans-Medium-latin.ttf"));
    data.tweak.scale = TEXT_SCALE;
    fonts.font_data.insert("burin-sans".into(), std::sync::Arc::new(data));
    fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "burin-sans".into());
    ctx.set_fonts(fonts);
}
