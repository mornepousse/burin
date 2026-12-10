//! The window: menus, side panels, forms and the status bar.

use crate::app::*;
use crate::geom::{self, Path};
use crate::i18n::tr;
use crate::icons::{self, Icon};
use crate::keys::{Action, Shortcut};
use crate::toolpath::{self, Order, Side};
use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontId, Frame, Margin, Rect, RichText, Sense, Shape, Stroke, StrokeKind, TextEdit, Ui,
};

pub use crate::theme::setup_style;
use crate::theme::{self, ACCENT, CARD, CHROME, INPUT, LINE, MUTED, PANEL, TEXT, WORKSPACE};
pub const SIDE_W: f32 = 272.0;
/// The strip of section icons along the left edge.
pub const RAIL_W: f32 = 44.0;
pub const RIGHT_W: f32 = 306.0;

/// How tall a drop-down list may be in a window of this height: never cut off short while there
/// is room, and never out of the window, whichever way it opens.
pub(crate) fn list_height(window: f32) -> f32 {
    (window * 0.6).round().max(160.0)
}

/// Gives a painted control a name for screen readers and tests.
pub fn label_widget(resp: &egui::Response, name: &str) {
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, resp.enabled(), name));
}

/// Dark, heavier text for headings. The built-in font has no bold, so it is drawn twice.
pub fn bold(ui: &mut Ui, text: &str) -> egui::Response {
    bold_sized(ui, text, 12.5, TEXT())
}

pub(crate) fn bold_sized(ui: &mut Ui, text: &str, size: f32, color: Color32) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(size), color);
    let (rect, resp) = ui.allocate_exact_size(galley.size() + vec2(1.0, 0.0), Sense::hover());
    ui.painter().galley(rect.min, galley.clone(), color);
    ui.painter().galley(rect.min + vec2(0.7, 0.0), galley, color);
    resp
}

/// A white box grouping related controls, as in the side panels of the pictures.
/// A group of controls, set off by a fine scribed line above it.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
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
pub fn number_from(ui: &mut Ui, value: &mut f64, zero: f64, width: f32) -> bool {
    let mut shown = *value - zero;
    let changed = number(ui, &mut shown, width);
    if changed {
        *value = shown + zero;
    }
    changed
}

/// A number box. A sum typed in it is worked out as it's typed (`crate::formula`), with the answer
/// shown beside it.
pub fn number(ui: &mut Ui, value: &mut f64, width: f32) -> bool {
    let mut none = String::new();
    number_box(ui, value, &mut none, false, width)
}

/// The same, keeping the sum it was typed as in `formula`, and showing it rather than its answer, so it
/// can be worked out again when the document's variables change. A plain number clears it.
pub fn number_formula(ui: &mut Ui, value: &mut f64, formula: &mut String, width: f32) -> bool {
    number_box(ui, value, formula, true, width)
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

/// A typed whole number, or a sum worked out and rounded to one (never below zero).
pub(crate) fn whole_number(text: &str) -> Option<usize> {
    let typed = text.trim();
    // No count Burin asks for needs more than this; more would only keep it busy for hours.
    const MOST: usize = 1000;
    if let Ok(v) = typed.parse::<usize>() {
        return Some(v.min(MOST));
    }
    let v = crate::formula::evaluate(typed, &crate::formula::context()).ok()?;
    (v.is_finite() && v >= 0.0).then(|| (v.round().min(MOST as f64)) as usize)
}

/// A typed number, or a sum worked out ("8*3" is 24).
pub(crate) fn typed_value(text: &str) -> Option<f64> {
    let typed = text.trim();
    typed
        .parse::<f64>()
        .ok()
        .or_else(|| crate::formula::evaluate(typed, &crate::formula::context()).ok())
        .filter(|v| v.is_finite() && v.abs() <= geom::FARTHEST)
}

pub(crate) fn count_box(ui: &mut Ui, value: &mut usize, width: f32) -> bool {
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
pub(crate) fn labelled_from(ui: &mut Ui, label: &str, label_w: f32, value: &mut f64, zero: f64, width: f32, unit: &str) -> bool {
    let mut shown = *value - zero;
    let changed = labelled(ui, label, label_w, &mut shown, width, unit);
    if changed {
        *value = shown + zero;
    }
    changed
}

/// A labelled number box that keeps the sum it was typed as.
pub(crate) fn labelled_formula(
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

pub(crate) fn labelled(ui: &mut Ui, label: &str, label_w: f32, value: &mut f64, width: f32, unit: &str) -> bool {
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

pub fn icon_button(ui: &mut Ui, icon: Icon, tip: &str, enabled: bool, active: bool) -> egui::Response {
    icon_button_saying(ui, icon, tip, tip, enabled, active)
}

/// The same, with more to say when the pointer rests on it than what it's called.
pub fn icon_button_saying(ui: &mut Ui, icon: Icon, name: &str, tip: &str, enabled: bool, active: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), if enabled { Sense::click() } else { Sense::hover() });
    if resp.clicked() {
        crate::crash::note(name);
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

impl App {
    /// A section's title, which folds it away when clicked. Says whether what's under it is showing.
    pub(crate) fn section_open(&mut self, ui: &mut Ui, title: &str) -> bool {
        let mut open = !self.folded.iter().any(|f| f == title);
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(rect, 6.0, theme::CARD());
        }
        // Each family in its own colour, its icons too, until the next section.
        let hue = theme::section_hue(title);
        crate::icons::set_tint(hue);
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
            crate::app::save_folded(&self.folded);
        }
        open
    }
}

/// One of the two big choices on the opening screen.
fn start_tile(ui: &mut Ui, icon: Icon, label: &str, width: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 92.0), Sense::click());
    ui.painter().rect_filled(rect, 12.0, if resp.hovered() { theme::BUTTON() } else { CARD() });
    icons::paint(ui.painter(), Rect::from_center_size(rect.center() - vec2(0.0, 16.0), vec2(30.0, 30.0)), icon, true);
    ui.painter().text(rect.center() + vec2(0.0, 22.0), Align2::CENTER_CENTER, label, FontId::proportional(13.0), TEXT());
    label_widget(&resp, label);
    resp.clicked()
}

/// A row of tool icons at a 30 pixel pitch.
pub(crate) fn icon_row(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.add_space(5.0);
        ui.spacing_mut().item_spacing = vec2(4.0, 2.0);
        add(ui);
    });
}

pub(crate) fn title_card(ui: &mut Ui, icon: Icon, title: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
        icons::paint(ui.painter(), r, icon, true);
        ui.add_space(4.0);
        // A long title gives way rather than pushing the form wider than its panel.
        ui.add(egui::Label::new(RichText::new(title).size(15.0).strong().color(TEXT())).truncate());
    });
}

/// A flat tab: the chosen one is lifted onto a card with an accent underline.
fn side_tab(ui: &Ui, rect: Rect, label: &str, active: bool) -> egui::Response {
    let resp = ui.interact(rect, ui.make_persistent_id(("tab", label)), Sense::click());
    if active {
        ui.painter().rect_filled(rect, CornerRadius { nw: 5, ne: 5, sw: 0, se: 0 }, CARD());
        ui.painter().line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(2.0, ACCENT));
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius { nw: 5, ne: 5, sw: 0, se: 0 }, theme::BUTTON());
    }
    let colour = if active || resp.hovered() { TEXT() } else { MUTED() };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, FontId::proportional(12.5), colour);
    label_widget(&resp, label);
    resp
}

/// The button that does the job of a form: filled in amber, one to a form.
pub(crate) fn primary(ui: &mut Ui, label: &str, width: f32) -> egui::Response {
    ui.add_sized([width, 24.0], egui::Button::new(RichText::new(label).color(theme::ON_ACCENT).strong()).fill(ACCENT))
}

/// A wide button.
pub(crate) fn wide(ui: &mut Ui, label: &str, width: f32) -> egui::Response {
    ui.add_sized([width, 22.0], egui::Button::new(label))
}

/// A small muted heading in capitals, for a row of controls.
pub(crate) fn small_caps(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text.to_uppercase()).size(10.5).color(MUTED()).strong());
}

/// A small heading with its icon, so a section says what it is about at a glance.
pub(crate) fn icon_caps(ui: &mut Ui, icon: Icon, text: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
        icons::paint(ui.painter(), r, icon, true);
        small_caps(ui, text);
    });
}

/// A small button with an icon before its words.
pub(crate) fn worded_button(ui: &mut Ui, enabled: bool, icon: Icon, label: &str) -> egui::Response {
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

/// A small picture that shows what a choice does, drawn in a pill beside its words.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Pic {
    Icon(Icon),
    /// What an allowance does where it is left: on a part, a hole, a pocket, beside a line or over
    /// a model; `more` when material is left, otherwise cut past the line.
    Allowance {
        on: AllowanceOn,
        more: bool,
    },
    /// Photo V-carve: a dark to light strip with grooves widest where dark (or light) is deep.
    PhotoDarkDeep,
    PhotoLightDeep,
    /// A photo V-carve of a picture or of the 3D model, in lines or as a sketch.
    SourcePicture,
    SourceModel,
    PhotoLines,
    PhotoSketch,
    /// The direction of a photo V-carve's lines.
    LinesAcross,
    /// A board seen from the side: all one material, a painted top, or plies.
    BoardPlain,
    BoardPainted,
    BoardLaminated,
    BoardBacklit,
    /// Open lines: passes there and back; started from the nearer end.
    OpenThereAndBack,
    OpenEitherWay,
    LinesSlanted,
    LinesUp,
    SideOutside,
    SideInside,
    SideOn,
    Climb,
    Conventional,
    ClearOffset,
    ClearRaster,
    ClearAdaptive,
    RampSmooth,
    RampZigZag,
    RampSpiral,
    RampDistance,
    RampAngle,
    LeadStraight,
    LeadCircular,
    StartDrawn,
    StartNearest,
    StartPoint,
    OneFace,
    TwoFaces,
    FlipLeftRight,
    FlipTopBottom,
    Radius,
    Diameter,
    MarginNone,
    MarginNormal,
    MarginWide,
    Outline,
    Fill,
    Hatch,
    FluteBoth,
    FluteStart,
    FluteEnd,
    WallFirst,
    WallLast,
    WallNever,
    CutBoard,
    CutOneColour,
    CutByToolpath,
    MoveTo,
    MoveBy,
    OffsetOut,
    CornersRound,
    CornersSharp,
    OffsetIn,
    AlignLeft,
    AlignCentreX,
    AlignRight,
    AlignTop,
    AlignCentreY,
    AlignBottom,
    AlignCentre,
    SpaceAcross,
    SpaceUpDown,
    GridGap,
    GridOffset,
    TotalAngle,
    StepAngle,
    FlipEdgeLeft,
    FlipEdgeRight,
    FlipEdgeTop,
    FlipEdgeBottom,
    AlongObjects,
    AlongCircles,
    ByDistance,
    ByCount,
    FilletNormal,
    FilletDogBone,
    FilletTBone,
    FilletLoop,
    NestAlongX,
    NestAlongY,
    EnvelopeBox,
    EnvelopeOneCurve,
    EnvelopeTwoCurves,
    TextFollows,
    TextUpright,
    JoinEnds,
    ProfileRound,
    ProfileSmooth,
    ProfileConcave,
    ProfileOwn,
    ProfileAngular,
    ProfileFlat,
    CombineAdd,
    CombineSubtract,
    CombineHighest,
    CombineLowest,
    PointAt,
    PointPolar,
    PointStep,
    BrushSmooth,
    BrushSmudge,
    BrushDeposit,
    BrushRemove,
    BrushSwirl,
    BrushBoth,
    BrushOnlyUp,
    BrushOnlyDown,
    DimAlong,
    DimVertical,
    DimHorizontal,
    IssueZero,
    IssueOverlap,
    IssueCross,
    BitEndMill,
    BitBallNose,
    BitV,
    BitEngraving,
    BitDrill,
    ZOnTop,
    ZOnBed,
    ModelGapAbove,
    ModelGapBelow,
    LineSolid,
    LineDashed,
}

/// The allowance pictures' colours, shared with their key.
const ALLOWANCE_WOOD: Color32 = Color32::from_rgb(236, 200, 150);
const ALLOWANCE_CUT: Color32 = Color32::from_rgb(255, 138, 40);
const ALLOWANCE_TOOL: Color32 = Color32::from_rgb(120, 190, 255);

/// The helpers every picture is drawn with, made in the function that draws it: `at` places a
/// point given as shares of the square, `line`, `rect` and `arc` draw with a stroke such as `s`
/// (the picture's own colour) or `faint`, and `w` is the square's width.
macro_rules! pic_pen {
    ($p:ident, $r:ident, $c:ident, $at:ident, $s:ident, $faint:ident, $line:ident, $rect:ident, $arc:ident, $w:ident) => {
        let $at = |x: f32, y: f32| pos2($r.left() + x * $r.width(), $r.top() + y * $r.height());
        let $s = Stroke::new(1.3, $c);
        let $faint = Stroke::new(1.0, MUTED());
        let $line = |pts: &[(f32, f32)], st: Stroke| {
            $p.add(Shape::line(pts.iter().map(|(x, y)| $at(*x, *y)).collect(), st));
        };
        let $rect = |x0: f32, y0: f32, x1: f32, y1: f32, st: Stroke| {
            $p.rect_stroke(Rect::from_two_pos($at(x0, y0), $at(x1, y1)), 1.0, st, StrokeKind::Inside);
        };
        let $arc = |cx: f32, cy: f32, rad: f32, from: f32, to: f32, st: Stroke| {
            let n = 16;
            let pts: Vec<egui::Pos2> = (0..=n)
                .map(|i| {
                    let t = (from + (to - from) * i as f32 / n as f32).to_radians();
                    $at(cx + rad * t.cos(), cy - rad * t.sin())
                })
                .collect();
            $p.add(Shape::line(pts, st));
        };
        let $w = $r.width();
        // Not every family of pictures uses every helper.
        let _ = (&$at, &$s, &$faint, &$line, &$rect, &$arc, &$w, &$p);
    };
}

/// Draws a choice's picture into a square, in the given colour.
pub(crate) fn draw_pic(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) {
    if let Pic::Icon(icon) = pic {
        icons::paint(p, r, icon, true);
        return;
    }
    let drawn = toolpath_pic(p, r, pic, c) || drawing_pic(p, r, pic, c) || model_pic(p, r, pic, c);
    debug_assert!(drawn, "no picture drawn for {pic:?}");
}

/// The pictures of the toolpath forms: allowances, sides, clearing, ramps, leads, starts, faces, walls, what is cut. False for a picture of another family.
fn toolpath_pic(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    allowance_pic(p, r, pic, c)
        || side_and_direction_pics(p, r, pic, c)
        || photo_pics(p, r, pic, c)
        || open_line_and_clearing_pics(p, r, pic, c)
        || ramp_lead_start_pics(p, r, pic, c)
        || face_flip_margin_pics(p, r, pic, c)
        || outline_flute_wall_pics(p, r, pic, c)
        || cut_colour_pics(p, r, pic, c)
}

/// The allowance pictures: what is left on a part, a hole, a pocket, a line or a model.
fn allowance_pic(p: &egui::Painter, r: Rect, pic: Pic, _c: Color32) -> bool {
    let Pic::Allowance { on, more } = pic else {
        return false;
    };
    let pen = AllowancePen { p, r };
    let d = if more { 0.08 } else { -0.08 };
    match on {
        AllowanceOn::Part => allowance_part(&pen, d),
        AllowanceOn::Hole | AllowanceOn::Pocket => allowance_hole(&pen, on, d),
        AllowanceOn::Line => allowance_line(&pen, more),
        AllowanceOn::Model => allowance_model(&pen, more),
    }
    true
}

/// What the allowance pictures are drawn with. Colours are chosen to read on the dark panel and on
/// the wood alike: the material in light wood with a darker edge, a hole dark, the line drawn as
/// white dashes edged in dark, the cut a thick orange edged in dark, the tool a filled circle.
struct AllowancePen<'a> {
    p: &'a egui::Painter,
    r: Rect,
}

impl AllowancePen<'_> {
    const EDGE: Color32 = Color32::from_rgb(150, 105, 62);
    const HOLE: Color32 = Color32::from_rgb(28, 31, 38);
    const FLOOR: Color32 = Color32::from_rgb(150, 105, 62);
    const INK: Color32 = Color32::from_rgb(20, 20, 24);

    /// A point given as shares of the square.
    fn at(&self, x: f32, y: f32) -> egui::Pos2 {
        pos2(self.r.left() + x * self.r.width(), self.r.top() + y * self.r.height())
    }

    fn points(&self, pts: &[(f32, f32)]) -> Vec<egui::Pos2> {
        pts.iter().map(|(x, y)| self.at(*x, *y)).collect()
    }

    /// The line being offset, as white dashes edged in dark.
    fn drawn_line(&self, pts: &[(f32, f32)]) {
        let pts = self.points(pts);
        self.p.extend(Shape::dashed_line(&pts, Stroke::new(3.0, Self::INK), 3.5, 2.5));
        self.p.extend(Shape::dashed_line(&pts, Stroke::new(1.4, Color32::WHITE), 3.5, 2.5));
    }

    /// The cut, a thick orange line edged in dark.
    fn cut_line(&self, pts: &[(f32, f32)]) {
        let pts = self.points(pts);
        self.p.add(Shape::line(pts.clone(), Stroke::new(3.6, Self::INK)));
        self.p.add(Shape::line(pts, Stroke::new(2.2, ALLOWANCE_CUT)));
    }

    fn tool(&self, x: f32, y: f32) {
        self.p.circle(self.at(x, y), self.r.width() * 0.1, ALLOWANCE_TOOL, Stroke::new(1.2, Self::INK));
    }

    /// A block of material with a margin `m` all round.
    fn block(&self, m: f32, fill: Color32, border: Color32) {
        let r = Rect::from_two_pos(self.at(m, m), self.at(1.0 - m, 1.0 - m));
        self.p.rect(r, 1.0, fill, Stroke::new(1.0, border), StrokeKind::Inside);
    }
}

/// The corners of a square with margin `m`, as a closed line.
fn allowance_square(m: f32) -> [(f32, f32); 5] {
    [(m, m), (1.0 - m, m), (1.0 - m, 1.0 - m), (m, 1.0 - m), (m, m)]
}

/// The part in the middle: it comes out bigger with material left.
fn allowance_part(pen: &AllowancePen, d: f32) {
    let m = 0.28 - d;
    pen.block(m, ALLOWANCE_WOOD, AllowancePen::EDGE);
    pen.drawn_line(&allowance_square(0.28));
    pen.cut_line(&allowance_square(m));
    pen.tool(1.0 - m + 0.1, 0.5);
}

/// Wood all round, the hole (or pocket) in the middle: it comes out smaller with material left.
fn allowance_hole(pen: &AllowancePen, on: AllowanceOn, d: f32) {
    pen.block(0.02, ALLOWANCE_WOOD, AllowancePen::EDGE);
    let m = 0.28 + d;
    pen.block(m, if on == AllowanceOn::Pocket { AllowancePen::FLOOR } else { AllowancePen::HOLE }, AllowancePen::INK);
    pen.drawn_line(&allowance_square(0.28));
    pen.cut_line(&allowance_square(m));
    pen.tool(1.0 - m - 0.1, 0.5);
}

/// A profile on the line: the cut runs beside it.
fn allowance_line(pen: &AllowancePen, more: bool) {
    let wood = Rect::from_two_pos(pen.at(0.02, 0.1), pen.at(0.98, 0.9));
    pen.p.rect(wood, 1.0, ALLOWANCE_WOOD, Stroke::new(1.0, AllowancePen::EDGE), StrokeKind::Inside);
    pen.drawn_line(&[(0.5, 0.05), (0.5, 0.95)]);
    let x = 0.5 + if more { 0.18 } else { -0.18 };
    pen.cut_line(&[(x, 0.05), (x, 0.95)]);
    pen.tool(x, 0.5);
}

/// The model's surface, and where the roughing stops above it (or below).
fn allowance_model(pen: &AllowancePen, more: bool) {
    let wave = |y0: f32| -> Vec<(f32, f32)> {
        (0..=12)
            .map(|k| {
                let x = k as f32 / 12.0;
                (x, y0 - 0.12 * (x * std::f32::consts::TAU).sin())
            })
            .collect()
    };
    let surface = wave(0.62);
    let mut fill = pen.points(&surface);
    fill.push(pen.at(1.0, 0.98));
    fill.push(pen.at(0.0, 0.98));
    pen.p.add(Shape::Path(egui::epaint::PathShape {
        points: fill,
        closed: true,
        fill: ALLOWANCE_WOOD,
        stroke: egui::epaint::PathStroke::NONE,
    }));
    pen.drawn_line(&surface);
    pen.cut_line(&wave(if more { 0.44 } else { 0.78 }));
}

/// Which side of the line the cutter runs, and which way it turns along the wall.
fn side_and_direction_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::SideOutside | Pic::SideInside | Pic::SideOn => {
            p.rect_filled(Rect::from_two_pos(at(0.5, 0.15), at(1.0, 0.85)), 1.0, theme::BUTTON());
            line(&[(0.5, 0.1), (0.5, 0.9)], s);
            let x = match pic {
                Pic::SideOutside => 0.27,
                Pic::SideInside => 0.73,
                _ => 0.5,
            };
            p.circle_stroke(at(x, 0.5), w * 0.2, s);
        }
        Pic::Climb | Pic::Conventional => {
            // The cutter turning, and the way it moves along the wall below it.
            line(&[(0.0, 0.95), (1.0, 0.95)], faint);
            p.circle_stroke(at(0.5, 0.45), w * 0.26, faint);
            let (from, to) = if pic == Pic::Climb { (200.0, -40.0) } else { (-20.0, 220.0) };
            arc(0.5, 0.45, 0.26, from, to, s);
            let end = to.to_radians();
            let tip = at(0.5 + 0.26 * end.cos(), 0.45 - 0.26 * end.sin());
            p.circle_filled(tip, 1.8, c);
            line(&[(0.15, 0.82), (0.85, 0.82)], s);
            line(&[(0.72, 0.74), (0.85, 0.82), (0.72, 0.9)], s);
        }
        _ => return false,
    }
    true
}

/// The photo V-carve pictures: the strip, the sources and the line styles.
fn photo_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::PhotoDarkDeep | Pic::PhotoLightDeep => {
            // Dark on the left fading to light on the right, and three grooves across it, each
            // widening toward the end that is carved deep.
            let steps = 8;
            for k in 0..steps {
                let t = k as f32 / steps as f32;
                let v = (40.0 + 190.0 * t) as u8;
                p.rect_filled(
                    Rect::from_two_pos(at(0.05 + 0.9 * t, 0.08), at(0.05 + 0.9 * (t + 1.0 / steps as f32) + 0.005, 0.92)),
                    0.0,
                    Color32::from_rgb(v, v.saturating_sub(8), v.saturating_sub(20)),
                );
            }
            for row in [0.25f32, 0.5, 0.75] {
                let wide_left = pic == Pic::PhotoDarkDeep;
                let half = |x: f32| 0.02 + 0.09 * if wide_left { 1.0 - x } else { x };
                let pts: Vec<egui::Pos2> = (0..=10)
                    .map(|i| at(0.08 + 0.84 * i as f32 / 10.0, row - half(i as f32 / 10.0)))
                    .chain((0..=10).rev().map(|i| at(0.08 + 0.84 * i as f32 / 10.0, row + half(i as f32 / 10.0))))
                    .collect();
                p.add(Shape::closed_line(pts, Stroke::new(1.2, c)));
            }
        }
        Pic::SourcePicture => {
            // A framed landscape.
            rect(0.08, 0.15, 0.92, 0.85, s);
            line(&[(0.1, 0.75), (0.35, 0.45), (0.52, 0.65), (0.68, 0.5), (0.9, 0.75)], s);
            p.circle_stroke(at(0.72, 0.32), 2.4, s);
        }
        Pic::SourceModel => {
            // A dome on a board.
            line(&[(0.05, 0.8), (0.95, 0.8)], s);
            arc(0.5, 0.8, 0.36, 0.0, 180.0, s);
            arc(0.42, 0.72, 0.22, 100.0, 175.0, faint);
        }
        Pic::PhotoLines => {
            // A ball drawn by grooves.
            for k in 0..5 {
                let y = 0.2 + 0.15 * k as f32;
                let half = (0.16f32 - (y - 0.5) * (y - 0.5)).max(0.0).sqrt();
                line(&[(0.08, y), (0.92, y)], faint);
                line(&[(0.5 - half, y), (0.5 + half, y)], Stroke::new(2.4, c));
            }
        }
        Pic::PhotoSketch => {
            // The same ball as a drawing: its outline, and hatching on its dark side.
            arc(0.5, 0.5, 0.38, 0.0, 360.0, s);
            for k in 0..4 {
                let o = 0.16 * k as f32;
                line(&[(0.42 + o * 0.6, 0.82 - o * 0.2), (0.82 - o * 0.1, 0.42 + o * 0.45)], faint);
            }
        }
        _ => return false,
    }
    true
}

/// Open lines, the direction of the lines, and the ways of clearing a pocket.
fn open_line_and_clearing_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::OpenThereAndBack => {
            // A line, and the tool's way along it and back, a little lower each time.
            line(&[(0.1, 0.2), (0.9, 0.2)], faint);
            line(&[(0.1, 0.35), (0.9, 0.35), (0.9, 0.55), (0.1, 0.55), (0.1, 0.75), (0.9, 0.75)], s);
            line(&[(0.78, 0.69), (0.9, 0.75), (0.78, 0.81)], s);
        }
        Pic::OpenEitherWay => {
            // The tool where the last line ended, and the next line entered from its nearer end.
            p.circle_filled(at(0.85, 0.2), 2.4, c);
            line(&[(0.85, 0.2), (0.85, 0.55)], faint);
            line(&[(0.85, 0.6), (0.12, 0.6)], s);
            line(&[(0.24, 0.53), (0.12, 0.6), (0.24, 0.67)], s);
        }
        Pic::LinesAcross | Pic::LinesSlanted | Pic::LinesUp => {
            rect(0.05, 0.05, 0.95, 0.95, faint);
            for k in 0..4 {
                let o = 0.2 + k as f32 * 0.2;
                match pic {
                    Pic::LinesAcross => line(&[(0.15, o), (0.85, o)], s),
                    Pic::LinesUp => line(&[(o, 0.15), (o, 0.85)], s),
                    _ => {
                        // Lines rising to the right, x + y = d, kept inside the square.
                        let d = 0.55 + k as f32 * 0.25;
                        let (x0, x1) = (0.15f32.max(d - 0.85), 0.85f32.min(d - 0.15));
                        line(&[(x0, 1.0 - (d - x0)), (x1, 1.0 - (d - x1))], s);
                    }
                }
            }
        }
        Pic::ClearOffset => {
            rect(0.05, 0.05, 0.95, 0.95, faint);
            rect(0.2, 0.2, 0.8, 0.8, s);
            rect(0.37, 0.37, 0.63, 0.63, s);
        }
        Pic::ClearRaster => {
            rect(0.05, 0.05, 0.95, 0.95, faint);
            line(&[(0.18, 0.22), (0.82, 0.22), (0.82, 0.4), (0.18, 0.4), (0.18, 0.58), (0.82, 0.58), (0.82, 0.76), (0.18, 0.76)], s);
        }
        Pic::ClearAdaptive => {
            rect(0.05, 0.05, 0.95, 0.95, faint);
            for k in 0..4 {
                let x = 0.25 + k as f32 * 0.17;
                arc(x, 0.5, 0.13, 0.0, 330.0, s);
            }
        }
        _ => return false,
    }
    true
}

/// Ramps down into the wood, leads in and out, and where a cut starts.
fn ramp_lead_start_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::RampSmooth => {
            line(&[(0.0, 0.25), (1.0, 0.25)], faint);
            line(&[(0.08, 0.25), (0.92, 0.85)], s);
        }
        Pic::RampZigZag => {
            line(&[(0.0, 0.2), (1.0, 0.2)], faint);
            line(&[(0.08, 0.2), (0.92, 0.42), (0.08, 0.64), (0.92, 0.86)], s);
        }
        Pic::RampSpiral => {
            arc(0.5, 0.32, 0.38, 0.0, 360.0, faint);
            arc(0.5, 0.5, 0.38, 180.0, 360.0, s);
            arc(0.5, 0.68, 0.38, 0.0, 180.0, s);
        }
        Pic::RampDistance => {
            line(&[(0.05, 0.5), (0.95, 0.5)], s);
            line(&[(0.05, 0.3), (0.05, 0.7)], s);
            line(&[(0.95, 0.3), (0.95, 0.7)], s);
        }
        Pic::RampAngle => {
            line(&[(0.05, 0.85), (0.95, 0.85)], faint);
            line(&[(0.05, 0.85), (0.9, 0.2)], s);
            arc(0.05, 0.85, 0.45, 0.0, 37.0, s);
        }
        Pic::LeadStraight | Pic::LeadCircular => {
            p.rect_filled(Rect::from_two_pos(at(0.68, 0.0), at(1.0, 1.0)), 1.0, theme::BUTTON());
            line(&[(0.68, 0.0), (0.68, 1.0)], faint);
            if pic == Pic::LeadStraight {
                line(&[(0.1, 0.9), (0.68, 0.45)], s);
            } else {
                arc(0.18, 0.45, 0.5, 0.0, -80.0, s);
            }
            p.circle_filled(at(0.68, 0.45), 2.0, c);
        }
        Pic::StartDrawn | Pic::StartNearest | Pic::StartPoint => {
            rect(0.25, 0.25, 0.95, 0.95, faint);
            match pic {
                Pic::StartDrawn => {
                    p.circle_filled(at(0.25, 0.25), 2.4, c);
                }
                Pic::StartNearest => {
                    p.circle_filled(at(0.25, 0.6), 2.4, c);
                    line(&[(0.0, 0.6), (0.2, 0.6)], s);
                }
                _ => {
                    line(&[(0.05, 0.05), (0.2, 0.2)], s);
                    line(&[(0.0, 0.12), (0.12, 0.0)], s);
                    p.circle_filled(at(0.25, 0.25), 2.4, c);
                }
            }
        }
        _ => return false,
    }
    true
}

/// Faces cut, how the stock is flipped, radius or diameter, and margins.
fn face_flip_margin_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::OneFace | Pic::TwoFaces => {
            rect(0.05, 0.35, 0.95, 0.65, faint);
            line(&[(0.05, 0.35), (0.95, 0.35)], Stroke::new(2.2, c));
            if pic == Pic::TwoFaces {
                line(&[(0.05, 0.65), (0.95, 0.65)], Stroke::new(2.2, c));
            }
        }
        Pic::FlipLeftRight => {
            rect(0.25, 0.4, 0.75, 0.6, faint);
            arc(0.5, 0.5, 0.42, 160.0, 20.0, s);
            p.circle_filled(at(0.89, 0.36), 1.8, c);
        }
        Pic::FlipTopBottom => {
            rect(0.4, 0.25, 0.6, 0.75, faint);
            arc(0.5, 0.5, 0.42, 110.0, -110.0, s);
            p.circle_filled(at(0.36, 0.89), 1.8, c);
        }
        Pic::Radius | Pic::Diameter => {
            p.circle_stroke(at(0.5, 0.5), w * 0.42, faint);
            if pic == Pic::Radius {
                line(&[(0.5, 0.5), (0.92, 0.5)], s);
                p.circle_filled(at(0.5, 0.5), 1.6, c);
            } else {
                line(&[(0.08, 0.5), (0.92, 0.5)], s);
            }
        }
        Pic::MarginNone | Pic::MarginNormal | Pic::MarginWide => {
            rect(0.02, 0.15, 0.98, 0.85, faint);
            let m = match pic {
                Pic::MarginNone => 0.06,
                Pic::MarginNormal => 0.18,
                _ => 0.3,
            };
            p.rect_filled(Rect::from_two_pos(at(m, 0.35), at(1.0 - m, 0.65)), 1.0, c);
        }
        _ => return false,
    }
    true
}

/// Outline, fill and hatch, the fluting ends and which wall is cut first.
fn outline_flute_wall_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::Outline => {
            rect(0.15, 0.15, 0.85, 0.85, s);
        }
        Pic::Fill => {
            rect(0.15, 0.15, 0.85, 0.85, s);
            for y in [0.32, 0.5, 0.68] {
                line(&[(0.2, y), (0.8, y)], s);
            }
        }
        Pic::Hatch => {
            rect(0.15, 0.15, 0.85, 0.85, faint);
            line(&[(0.15, 0.55), (0.55, 0.15)], s);
            line(&[(0.15, 0.85), (0.85, 0.15)], s);
            line(&[(0.45, 0.85), (0.85, 0.45)], s);
        }
        Pic::FluteBoth => line(&[(0.0, 0.3), (0.3, 0.75), (0.7, 0.75), (1.0, 0.3)], s),
        Pic::FluteStart => line(&[(0.0, 0.3), (0.3, 0.75), (1.0, 0.75)], s),
        Pic::FluteEnd => line(&[(0.0, 0.75), (0.7, 0.75), (1.0, 0.3)], s),
        Pic::WallFirst | Pic::WallLast | Pic::WallNever => {
            for y in [0.38, 0.62] {
                line(&[(0.22, y), (0.78, y)], faint);
            }
            if pic != Pic::WallNever {
                rect(0.05, 0.12, 0.95, 0.88, s);
                let x = if pic == Pic::WallFirst { 0.05 } else { 0.95 };
                p.circle_filled(at(x, 0.12), 2.2, c);
            } else {
                rect(0.05, 0.12, 0.95, 0.88, faint);
            }
        }
        _ => return false,
    }
    true
}

/// What the cut shows: the board, one colour or a colour per toolpath.
fn cut_colour_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::CutBoard => {
            p.rect_filled(Rect::from_two_pos(at(0.1, 0.2), at(0.9, 0.8)), 2.0, Color32::from_rgb(214, 160, 104));
        }
        Pic::CutOneColour => {
            p.rect_filled(Rect::from_two_pos(at(0.1, 0.2), at(0.9, 0.8)), 2.0, Color32::from_rgb(230, 230, 230));
        }
        Pic::CutByToolpath => {
            for (k, col) in [Color32::from_rgb(240, 110, 90), Color32::from_rgb(110, 170, 250), Color32::from_rgb(130, 210, 110)]
                .into_iter()
                .enumerate()
            {
                let x = 0.1 + k as f32 * 0.27;
                p.rect_filled(Rect::from_two_pos(at(x, 0.2), at(x + 0.26, 0.8)), 1.0, col);
            }
        }
        _ => return false,
    }
    true
}

/// The pictures of the drawing tools: moving, lining up, copies, fillets, nesting, envelopes, text, joins. False for a picture of another family.
fn drawing_pic(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    move_and_offset_pics(p, r, pic, c)
        || align_and_space_pics(p, r, pic, c)
        || grid_angle_flip_pics(p, r, pic, c)
        || copy_along_pics(p, r, pic, c)
        || fillet_and_nest_pics(p, r, pic, c)
        || envelope_text_join_pics(p, r, pic, c)
}

/// Moving, corners and offsets.
fn move_and_offset_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::MoveTo => {
            line(&[(0.1, 0.1), (0.1, 0.9), (0.9, 0.9)], faint);
            rect(0.55, 0.15, 0.85, 0.45, s);
            p.circle_filled(at(0.55, 0.45), 2.0, c);
            line(&[(0.1, 0.9), (0.55, 0.45)], Stroke::new(1.0, c));
        }
        Pic::MoveBy => {
            rect(0.05, 0.55, 0.35, 0.85, faint);
            rect(0.6, 0.15, 0.9, 0.45, s);
            line(&[(0.3, 0.6), (0.6, 0.4)], s);
            line(&[(0.5, 0.4), (0.6, 0.4), (0.57, 0.5)], s);
        }
        Pic::CornersRound | Pic::CornersSharp => {
            // A corner, and the outline around it.
            line(&[(0.0, 0.5), (0.5, 0.5), (0.5, 1.0)], faint);
            if pic == Pic::CornersSharp {
                line(&[(0.0, 0.12), (0.88, 0.12), (0.88, 1.0)], s);
            } else {
                let round: Vec<(f32, f32)> = (0..=10)
                    .map(|k| {
                        let a = std::f32::consts::FRAC_PI_2 * k as f32 / 10.0;
                        (0.5 + 0.38 * a.sin(), 0.5 - 0.38 * a.cos())
                    })
                    .collect();
                line(&[&[(0.0, 0.12)][..], &round, &[(0.88, 1.0)]].concat(), s);
            }
        }
        Pic::OffsetOut | Pic::OffsetIn => {
            let (inner, outer) = if pic == Pic::OffsetOut { (faint, s) } else { (s, faint) };
            rect(0.3, 0.3, 0.7, 0.7, if pic == Pic::OffsetOut { faint } else { s });
            rect(0.08, 0.08, 0.92, 0.92, outer);
            if pic == Pic::OffsetIn {
                rect(0.08, 0.08, 0.92, 0.92, faint);
                rect(0.3, 0.3, 0.7, 0.7, inner);
            }
        }
        _ => return false,
    }
    true
}

/// Lining up and spacing out.
fn align_and_space_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::AlignLeft | Pic::AlignCentreX | Pic::AlignRight => {
            let x = match pic {
                Pic::AlignLeft => 0.1,
                Pic::AlignCentreX => 0.5,
                _ => 0.9,
            };
            line(&[(x, 0.0), (x, 1.0)], faint);
            let (a, b) = match pic {
                Pic::AlignLeft => ((0.1, 0.7), (0.1, 0.5)),
                Pic::AlignCentreX => ((0.15, 0.85), (0.3, 0.7)),
                _ => ((0.2, 0.9), (0.4, 0.9)),
            };
            rect(a.0, 0.12, a.1, 0.42, s);
            rect(b.0, 0.58, b.1, 0.88, s);
        }
        Pic::AlignTop | Pic::AlignCentreY | Pic::AlignBottom => {
            let y = match pic {
                Pic::AlignTop => 0.1,
                Pic::AlignCentreY => 0.5,
                _ => 0.9,
            };
            line(&[(0.0, y), (1.0, y)], faint);
            let (a, b) = match pic {
                Pic::AlignTop => ((0.1, 0.7), (0.1, 0.5)),
                Pic::AlignCentreY => ((0.15, 0.85), (0.3, 0.7)),
                _ => ((0.2, 0.9), (0.4, 0.9)),
            };
            rect(0.12, a.0, 0.42, a.1, s);
            rect(0.58, b.0, 0.88, b.1, s);
        }
        Pic::AlignCentre => {
            line(&[(0.5, 0.0), (0.5, 1.0)], faint);
            line(&[(0.0, 0.5), (1.0, 0.5)], faint);
            rect(0.25, 0.25, 0.75, 0.75, s);
        }
        Pic::SpaceAcross => {
            for x in [0.05, 0.4, 0.75] {
                rect(x, 0.3, x + 0.2, 0.7, s);
            }
        }
        Pic::SpaceUpDown => {
            for y in [0.05, 0.4, 0.75] {
                rect(0.3, y, 0.7, y + 0.2, s);
            }
        }
        _ => return false,
    }
    true
}

/// Grid copies, angles and the edge a copy is flipped on.
fn grid_angle_flip_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::GridGap | Pic::GridOffset => {
            for (x, y) in [(0.05, 0.05), (0.55, 0.05), (0.05, 0.55), (0.55, 0.55)] {
                rect(x, y, x + 0.4, y + 0.4, faint);
            }
            if pic == Pic::GridGap {
                line(&[(0.45, 0.25), (0.55, 0.25)], Stroke::new(2.0, c));
            } else {
                line(&[(0.05, 0.25), (0.55, 0.25)], Stroke::new(2.0, c));
            }
        }
        Pic::TotalAngle | Pic::StepAngle => {
            p.circle_filled(at(0.5, 0.5), 1.6, c);
            if pic == Pic::TotalAngle {
                arc(0.5, 0.5, 0.4, 0.0, 270.0, s);
            } else {
                arc(0.5, 0.5, 0.4, 0.0, 60.0, s);
                arc(0.5, 0.5, 0.4, 60.0, 360.0, faint);
            }
        }
        Pic::FlipEdgeLeft | Pic::FlipEdgeRight | Pic::FlipEdgeTop | Pic::FlipEdgeBottom => {
            rect(0.3, 0.3, 0.7, 0.7, s);
            match pic {
                Pic::FlipEdgeLeft => line(&[(0.3, 0.0), (0.3, 1.0)], Stroke::new(2.0, c)),
                Pic::FlipEdgeRight => line(&[(0.7, 0.0), (0.7, 1.0)], Stroke::new(2.0, c)),
                Pic::FlipEdgeTop => line(&[(0.0, 0.3), (1.0, 0.3)], Stroke::new(2.0, c)),
                _ => line(&[(0.0, 0.7), (1.0, 0.7)], Stroke::new(2.0, c)),
            }
        }
        _ => return false,
    }
    true
}

/// Copies along a line, by distance or by count.
fn copy_along_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::AlongObjects | Pic::AlongCircles => {
            arc(0.5, 1.2, 0.85, 145.0, 35.0, faint);
            for (x, y) in [(0.18, 0.62), (0.5, 0.38), (0.82, 0.62)] {
                if pic == Pic::AlongObjects {
                    rect(x - 0.1, y - 0.1, x + 0.1, y + 0.1, s);
                } else {
                    p.circle_stroke(at(x, y), w * 0.1, s);
                }
            }
        }
        Pic::ByDistance => {
            p.circle_filled(at(0.15, 0.5), 2.2, c);
            p.circle_filled(at(0.85, 0.5), 2.2, c);
            line(&[(0.28, 0.5), (0.72, 0.5)], s);
            line(&[(0.28, 0.35), (0.28, 0.65)], s);
            line(&[(0.72, 0.35), (0.72, 0.65)], s);
        }
        Pic::ByCount => {
            for x in [0.12, 0.37, 0.63, 0.88] {
                p.circle_filled(at(x, 0.5), 2.2, c);
            }
        }
        _ => return false,
    }
    true
}

/// Fillet kinds and nesting.
fn fillet_and_nest_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::FilletNormal | Pic::FilletDogBone | Pic::FilletTBone | Pic::FilletLoop => {
            match pic {
                Pic::FilletNormal => {
                    line(&[(0.1, 0.9), (0.1, 0.45)], s);
                    arc(0.55, 0.45, 0.45, 180.0, 90.0, s);
                    line(&[(0.55, 0.0), (0.95, 0.0)], s);
                }
                Pic::FilletDogBone => {
                    // The outline follows a circle through the corner.
                    line(&[(0.15, 0.95), (0.15, 0.43)], s);
                    arc(0.29, 0.29, 0.2, 225.0, 45.0, s);
                    line(&[(0.43, 0.15), (0.95, 0.15)], s);
                }
                Pic::FilletTBone => {
                    line(&[(0.15, 0.95), (0.15, 0.15)], s);
                    arc(0.35, 0.15, 0.2, 180.0, 0.0, s);
                    line(&[(0.55, 0.15), (0.95, 0.15)], s);
                }
                _ => {
                    line(&[(0.45, 0.95), (0.45, 0.25)], s);
                    arc(0.25, 0.25, 0.2, 0.0, 270.0, s);
                    line(&[(0.25, 0.45), (0.95, 0.45)], s);
                }
            }
        }
        Pic::NestAlongX | Pic::NestAlongY => {
            rect(0.02, 0.02, 0.98, 0.98, faint);
            let cells: [(f32, f32); 3] =
                if pic == Pic::NestAlongX { [(0.1, 0.62), (0.4, 0.62), (0.7, 0.62)] } else { [(0.1, 0.62), (0.1, 0.32), (0.1, 0.02)] };
            for (x, y) in cells {
                rect(x + 0.02, y + 0.06, x + 0.24, y + 0.3, s);
            }
            if pic == Pic::NestAlongX {
                line(&[(0.15, 0.4), (0.85, 0.4)], Stroke::new(1.0, c));
            } else {
                line(&[(0.6, 0.85), (0.6, 0.15)], Stroke::new(1.0, c));
            }
        }
        _ => return false,
    }
    true
}

/// Envelopes, text along a curve and joins.
fn envelope_text_join_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::EnvelopeBox => {
            rect(0.1, 0.25, 0.9, 0.75, s);
            line(&[(0.25, 0.6), (0.4, 0.4), (0.55, 0.6), (0.7, 0.4)], faint);
        }
        Pic::EnvelopeOneCurve => {
            arc(0.5, 1.4, 0.95, 120.0, 60.0, s);
            line(&[(0.25, 0.45), (0.4, 0.25), (0.55, 0.45), (0.7, 0.25)], faint);
        }
        Pic::EnvelopeTwoCurves => {
            arc(0.5, 1.4, 0.95, 120.0, 60.0, s);
            arc(0.5, 1.0, 0.95, 120.0, 60.0, s);
            line(&[(0.3, 0.5), (0.45, 0.35), (0.6, 0.5)], faint);
        }
        Pic::TextFollows | Pic::TextUpright => {
            arc(0.5, 1.3, 0.9, 150.0, 30.0, faint);
            for (x, y, a) in [(0.2, 0.62, 0.5f32), (0.5, 0.42, 0.0), (0.8, 0.62, -0.5)] {
                let t = if pic == Pic::TextFollows { a } else { 0.0 };
                let (ox, oy) = (t.sin() * 0.14, t.cos() * 0.14);
                p.line_segment([at(x, y), at(x + ox, y - oy)], Stroke::new(2.4, c));
            }
        }
        Pic::JoinEnds => {
            line(&[(0.05, 0.75), (0.45, 0.3)], s);
            line(&[(0.55, 0.3), (0.95, 0.75)], s);
            p.circle_stroke(at(0.5, 0.3), w * 0.1, faint);
        }
        _ => return false,
    }
    true
}

/// The pictures of the 3D tools and the rest: profiles, combining, points, brushes, bits, the model's place. False for a picture of another family.
fn model_pic(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    board_pic(p, r, pic, c)
        || profile_pics(p, r, pic, c)
        || combine_and_point_pics(p, r, pic, c)
        || brush_pics(p, r, pic, c)
        || line_and_dimension_pics(p, r, pic, c)
        || issue_bit_z_pics(p, r, pic, c)
}

/// A board seen from the side, with a V cut down into it.
fn board_pic(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::BoardPlain | Pic::BoardPainted | Pic::BoardLaminated | Pic::BoardBacklit => {
            // The board's edge, with a V cut down into it showing what lies below the top.
            let wood = Color32::from_rgb(200, 160, 110);
            let bands: Vec<(f32, f32, Color32)> = match pic {
                Pic::BoardPainted => vec![(0.3, 0.4, Color32::from_rgb(60, 90, 170)), (0.4, 0.9, wood)],
                Pic::BoardLaminated => (0..6)
                    .map(|k| {
                        (
                            0.3 + k as f32 * 0.1,
                            0.4 + k as f32 * 0.1,
                            if k % 2 == 0 { Color32::from_rgb(230, 200, 150) } else { Color32::from_rgb(130, 85, 50) },
                        )
                    })
                    .collect(),
                _ => vec![(0.3, 0.9, wood)],
            };
            for (top, bottom, colour) in bands {
                p.rect_filled(Rect::from_two_pos(at(0.05, top), at(0.95, bottom)), 0.0, colour);
            }
            if pic == Pic::BoardBacklit {
                // A lamp below; its light comes up through the thin bottom of the cut.
                p.circle_filled(at(0.5, 0.97), 0.06 * r.width(), Color32::from_rgb(255, 225, 140));
                p.rect_filled(Rect::from_two_pos(at(0.44, 0.7), at(0.56, 0.9)), 0.0, Color32::from_rgba_unmultiplied(255, 240, 190, 200));
            }
            let notch = vec![at(0.35, 0.3), at(0.5, 0.7), at(0.65, 0.3)];
            p.add(Shape::convex_polygon(notch, theme::PANEL(), Stroke::NONE));
            rect(0.05, 0.3, 0.95, 0.9, s);
        }
        _ => return false,
    }
    true
}

/// The shapes a profile can have.
fn profile_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::ProfileRound => {
            line(&[(0.0, 0.85), (1.0, 0.85)], faint);
            arc(0.5, 0.85, 0.42, 180.0, 0.0, s);
        }
        Pic::ProfileAngular => {
            line(&[(0.0, 0.85), (1.0, 0.85)], faint);
            line(&[(0.08, 0.85), (0.5, 0.2), (0.92, 0.85)], s);
        }
        Pic::ProfileSmooth => {
            line(&[(0.0, 0.85), (1.0, 0.85)], faint);
            let pts: Vec<(f32, f32)> = (0..=24)
                .map(|k| {
                    let u = k as f32 / 24.0;
                    let t = 1.0 - (2.0 * u - 1.0).abs();
                    (0.08 + 0.84 * u, 0.85 - 0.62 * t * t * (3.0 - 2.0 * t))
                })
                .collect();
            line(&pts, s);
        }
        Pic::ProfileConcave => {
            line(&[(0.0, 0.85), (1.0, 0.85)], faint);
            let pts: Vec<(f32, f32)> = (0..=24)
                .map(|k| {
                    let u = k as f32 / 24.0;
                    let t = 1.0 - (2.0 * u - 1.0).abs();
                    (0.08 + 0.84 * u, 0.85 - 0.65 * (1.0 - (1.0 - t * t).max(0.0).sqrt()))
                })
                .collect();
            line(&pts, s);
        }
        Pic::ProfileOwn => {
            line(&[(0.0, 0.85), (1.0, 0.85)], faint);
            line(&[(0.08, 0.85), (0.2, 0.45), (0.35, 0.55), (0.5, 0.2), (0.65, 0.55), (0.8, 0.45), (0.92, 0.85)], s);
        }
        Pic::ProfileFlat => {
            line(&[(0.0, 0.85), (1.0, 0.85)], faint);
            line(&[(0.1, 0.85), (0.1, 0.4), (0.9, 0.4), (0.9, 0.85)], s);
        }
        _ => return false,
    }
    true
}

/// How shapes combine with the model, and how a point is given.
fn combine_and_point_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::CombineAdd | Pic::CombineSubtract | Pic::CombineHighest | Pic::CombineLowest => {
            // The model as a low hump, the new shape over it.
            line(&[(0.0, 0.7), (0.3, 0.55), (0.7, 0.55), (1.0, 0.7)], faint);
            match pic {
                Pic::CombineAdd => arc(0.5, 0.55, 0.3, 180.0, 0.0, s),
                Pic::CombineSubtract => arc(0.5, 0.55, 0.3, 180.0, 360.0, s),
                Pic::CombineHighest => line(&[(0.2, 0.55), (0.5, 0.15), (0.8, 0.55)], s),
                _ => line(&[(0.2, 0.55), (0.5, 0.85), (0.8, 0.55)], s),
            }
        }
        Pic::PointAt => {
            line(&[(0.1, 0.1), (0.1, 0.9), (0.9, 0.9)], faint);
            p.circle_filled(at(0.7, 0.3), 2.4, c);
            line(&[(0.1, 0.3), (0.62, 0.3)], Stroke::new(1.0, c));
            line(&[(0.7, 0.9), (0.7, 0.38)], Stroke::new(1.0, c));
        }
        Pic::PointPolar => {
            p.circle_filled(at(0.15, 0.8), 2.0, MUTED());
            line(&[(0.15, 0.8), (0.85, 0.25)], s);
            arc(0.15, 0.8, 0.35, 0.0, 38.0, faint);
        }
        Pic::PointStep => {
            p.circle_filled(at(0.15, 0.8), 2.0, MUTED());
            line(&[(0.15, 0.8), (0.85, 0.8), (0.85, 0.25)], s);
        }
        _ => return false,
    }
    true
}

/// The sculpting brushes.
fn brush_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::BrushSmooth => {
            line(&[(0.0, 0.5), (0.2, 0.3), (0.35, 0.7), (0.5, 0.5)], faint);
            line(&[(0.5, 0.55), (1.0, 0.55)], s);
        }
        Pic::BrushSmudge => {
            line(&[(0.05, 0.7), (0.4, 0.7)], faint);
            line(&[(0.3, 0.45), (0.9, 0.45)], s);
            line(&[(0.75, 0.32), (0.9, 0.45), (0.75, 0.58)], s);
        }
        Pic::BrushDeposit | Pic::BrushRemove => {
            line(&[(0.0, 0.8), (1.0, 0.8)], faint);
            if pic == Pic::BrushDeposit {
                arc(0.5, 0.8, 0.3, 180.0, 0.0, s);
                line(&[(0.5, 0.35), (0.5, 0.05)], s);
                line(&[(0.38, 0.17), (0.5, 0.05), (0.62, 0.17)], s);
            } else {
                arc(0.5, 0.45, 0.3, 180.0, 360.0, s);
                line(&[(0.5, 0.05), (0.5, 0.35)], s);
                line(&[(0.38, 0.23), (0.5, 0.35), (0.62, 0.23)], s);
            }
        }
        Pic::BrushSwirl => {
            arc(0.5, 0.5, 0.4, 0.0, 300.0, s);
            arc(0.5, 0.5, 0.2, 60.0, 330.0, s);
        }
        Pic::BrushBoth | Pic::BrushOnlyUp | Pic::BrushOnlyDown => {
            line(&[(0.0, 0.5), (1.0, 0.5)], faint);
            if pic != Pic::BrushOnlyDown {
                line(&[(0.3, 0.42), (0.3, 0.1)], s);
                line(&[(0.18, 0.22), (0.3, 0.1), (0.42, 0.22)], s);
            }
            if pic != Pic::BrushOnlyUp {
                line(&[(0.7, 0.58), (0.7, 0.9)], s);
                line(&[(0.58, 0.78), (0.7, 0.9), (0.82, 0.78)], s);
            }
        }
        _ => return false,
    }
    true
}

/// Line styles and dimensions.
fn line_and_dimension_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::LineSolid => {
            line(&[(0.05, 0.8), (0.95, 0.2)], Stroke::new(1.8, c));
            p.circle_filled(at(0.05, 0.8), 2.0, c);
            p.circle_filled(at(0.95, 0.2), 2.0, c);
        }
        Pic::LineDashed => {
            p.extend(Shape::dashed_line(&[at(0.05, 0.8), at(0.95, 0.2)], Stroke::new(1.5, c), 3.0, 2.5));
            p.circle_stroke(at(0.05, 0.8), 2.0, Stroke::new(1.0, c));
            p.circle_stroke(at(0.95, 0.2), 2.0, Stroke::new(1.0, c));
        }
        Pic::DimAlong => {
            p.circle_filled(at(0.1, 0.85), 1.8, MUTED());
            p.circle_filled(at(0.9, 0.35), 1.8, MUTED());
            line(&[(0.05, 0.62), (0.85, 0.12)], s);
            line(&[(0.1, 0.85), (0.04, 0.7)], faint);
            line(&[(0.9, 0.35), (0.84, 0.2)], faint);
        }
        Pic::DimVertical => {
            p.circle_filled(at(0.3, 0.1), 1.8, MUTED());
            p.circle_filled(at(0.3, 0.9), 1.8, MUTED());
            line(&[(0.75, 0.1), (0.75, 0.9)], s);
            line(&[(0.6, 0.1), (0.9, 0.1)], s);
            line(&[(0.6, 0.9), (0.9, 0.9)], s);
        }
        Pic::DimHorizontal => {
            p.circle_filled(at(0.1, 0.7), 1.8, MUTED());
            p.circle_filled(at(0.9, 0.7), 1.8, MUTED());
            line(&[(0.1, 0.3), (0.9, 0.3)], s);
            line(&[(0.1, 0.15), (0.1, 0.45)], s);
            line(&[(0.9, 0.15), (0.9, 0.45)], s);
        }
        _ => return false,
    }
    true
}

/// Problems found, bit kinds, and where Z is measured from.
fn issue_bit_z_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::IssueZero => {
            line(&[(0.05, 0.5), (0.45, 0.5)], faint);
            line(&[(0.55, 0.5), (0.95, 0.5)], faint);
            p.circle_filled(at(0.5, 0.5), 3.0, c);
        }
        Pic::IssueOverlap => {
            line(&[(0.05, 0.4), (0.7, 0.4)], faint);
            line(&[(0.3, 0.6), (0.95, 0.6)], faint);
            line(&[(0.3, 0.5), (0.7, 0.5)], Stroke::new(3.0, c));
        }
        Pic::IssueCross => {
            line(&[(0.1, 0.1), (0.9, 0.9)], faint);
            line(&[(0.1, 0.9), (0.9, 0.1)], faint);
            p.circle_stroke(at(0.5, 0.5), w * 0.16, Stroke::new(1.6, c));
        }
        Pic::BitEndMill | Pic::BitBallNose | Pic::BitV | Pic::BitEngraving | Pic::BitDrill => {
            // The shank, then the cutting end as the bit's kind has it.
            rect(0.38, 0.0, 0.62, 0.35, faint);
            match pic {
                Pic::BitEndMill => line(&[(0.25, 0.35), (0.25, 0.95), (0.75, 0.95), (0.75, 0.35)], s),
                Pic::BitBallNose => {
                    line(&[(0.25, 0.35), (0.25, 0.7)], s);
                    line(&[(0.75, 0.35), (0.75, 0.7)], s);
                    arc(0.5, 0.7, 0.25, 180.0, 360.0, s);
                }
                Pic::BitV => line(&[(0.2, 0.35), (0.5, 0.95), (0.8, 0.35)], s),
                Pic::BitEngraving => line(&[(0.3, 0.35), (0.3, 0.6), (0.48, 0.95), (0.52, 0.95), (0.7, 0.6), (0.7, 0.35)], s),
                _ => line(&[(0.32, 0.35), (0.32, 0.8), (0.5, 0.97), (0.68, 0.8), (0.68, 0.35)], s),
            }
        }
        Pic::ZOnTop | Pic::ZOnBed => {
            rect(0.1, 0.4, 0.9, 0.75, faint);
            line(&[(0.0, 0.9), (1.0, 0.9)], faint);
            let y = if pic == Pic::ZOnTop { 0.4 } else { 0.9 };
            line(&[(0.02, y), (0.98, y)], Stroke::new(2.0, c));
            p.circle_filled(at(0.1, y), 2.4, c);
        }
        Pic::ModelGapAbove | Pic::ModelGapBelow => {
            rect(0.05, 0.15, 0.95, 0.9, faint);
            let (base, top) = if pic == Pic::ModelGapAbove { (0.9, 0.45) } else { (0.6, 0.15) };
            line(&[(0.15, base), (0.3, top), (0.7, top), (0.85, base)], s);
        }
        _ => return false,
    }
    true
}

/// A small button with a picture of what it does before its words.
pub(crate) fn pic_button(ui: &mut Ui, pic: Pic, label: &str) -> egui::Response {
    let font = FontId::proportional(12.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, TEXT());
    let (r, resp) = ui.allocate_exact_size(vec2(16.0 + 14.0 + galley.size().x + 6.0, 24.0), Sense::click());
    let fill = if resp.hovered() { theme::BUTTON_HOVER() } else { theme::BUTTON() };
    ui.painter().rect_filled(r, 6.0, fill);
    draw_pic(
        ui.painter(),
        Rect::from_min_size(r.min + vec2(5.0, 4.0), vec2(16.0, 16.0)),
        pic,
        if resp.hovered() { ACCENT } else { TEXT() },
    );
    ui.painter().galley(pos2(r.min.x + 25.0, r.center().y - galley.size().y / 2.0), galley, TEXT());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    resp
}

/// What climb and conventional cutting mean, with their pictures.
pub(crate) fn explain_direction(ui: &mut Ui, climb: bool) {
    if climb {
        explain(ui, Pic::Climb, crate::i18n::tr("Climb: the cutter rolls along the wall. A cleaner edge, for a stiff machine."));
    } else {
        explain(ui, Pic::Conventional, crate::i18n::tr("Conventional: the cutter bites against its way. Gentler on a light machine."));
    }
}

/// The chosen option drawn large, with a sentence on what it does: so a choice can be understood
/// without knowing the word for it.
pub(crate) fn explain(ui: &mut Ui, pic: Pic, text: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(46.0, 46.0), Sense::hover());
        ui.painter().rect_filled(r, 8.0, CARD());
        draw_pic(ui.painter(), r.shrink(7.0), pic, ACCENT);
        ui.add(egui::Label::new(RichText::new(text).size(11.5).color(MUTED())).wrap());
    });
}

/// A row of joined pill buttons, one chosen; returns the one clicked, if any. When they don't
/// fit across, they go on as many rows as they need.
pub(crate) fn pills(ui: &mut Ui, options: &[&str], chosen: usize) -> Option<usize> {
    let plain: Vec<(Option<Pic>, &str)> = options.iter().map(|o| (None, *o)).collect();
    pictured_pills(ui, &plain, chosen)
}

/// Pills that each show a small picture of what they do before their words.
pub(crate) fn pictured_pills(ui: &mut Ui, options: &[(Option<Pic>, &str)], chosen: usize) -> Option<usize> {
    let font = FontId::proportional(12.0);
    let widths: Vec<f32> = options
        .iter()
        .map(|(pic, o)| {
            ui.painter().layout_no_wrap(o.to_string(), font.clone(), TEXT()).size().x + 20.0 + if pic.is_some() { 20.0 } else { 0.0 }
        })
        .collect();
    let tall = if options.iter().any(|(p, _)| p.is_some()) { 26.0 } else { 22.0 };
    let room = ui.available_width().max(60.0);
    let mut rows: Vec<Vec<usize>> = vec![Vec::new()];
    let mut used = 0.0;
    for (k, w) in widths.iter().enumerate() {
        if used + w > room && rows.last().is_some_and(|r| !r.is_empty()) {
            rows.push(Vec::new());
            used = 0.0;
        }
        // `rows` starts with one row and only grows.
        rows.last_mut().unwrap().push(k);
        used += w;
    }
    let mut clicked = None;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        for row in &rows {
            let total: f32 = row.iter().map(|k| widths[*k]).sum();
            let (whole, _) = ui.allocate_exact_size(vec2(total, tall), Sense::hover());
            ui.painter().rect(whole, tall / 2.0, INPUT(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
            let mut x = whole.left();
            for &k in row {
                let ((pic, o), w) = (options[k], widths[k]);
                let r = Rect::from_min_size(pos2(x, whole.top()), vec2(w, whole.height()));
                let resp = ui.interact(r, ui.scope_id().with(("pill", o)), Sense::click());
                if k == chosen {
                    ui.painter().rect(r.shrink(2.0), tall / 2.0 - 2.0, theme::ACCENT_SOFT(), Stroke::new(1.0, ACCENT), StrokeKind::Inside);
                } else if resp.hovered() {
                    ui.painter().rect_filled(r.shrink(2.0), tall / 2.0 - 2.0, theme::BUTTON());
                }
                let colour = if k == chosen { TEXT() } else { MUTED() };
                let text_left = if let Some(pic) = pic {
                    let square = Rect::from_min_size(pos2(r.left() + 9.0, r.center().y - 8.0), vec2(16.0, 16.0));
                    draw_pic(ui.painter(), square, pic, if k == chosen { ACCENT } else { MUTED() });
                    r.left() + 29.0
                } else {
                    r.left() + 10.0
                };
                ui.painter().text(pos2(text_left, r.center().y), Align2::LEFT_CENTER, o, font.clone(), colour);
                label_widget(&resp, o);
                if resp.clicked() {
                    clicked = Some(k);
                }
                x += w;
            }
        }
    });
    clicked
}

/// The shape the form will make, drawn small from its numbers as they're typed.
pub(crate) fn shape_preview(ui: &mut Ui, f: &DrawForm) {
    let w = ui.available_width();
    let (area, _) = ui.allocate_exact_size(vec2(w, 84.0), Sense::hover());
    let p = ui.painter_at(area);
    p.rect_filled(area, 8.0, CARD());
    let Some(prim) = f.prim() else { return };
    let paths = prim.paths();
    let Some((lo, hi)) = geom::bbox(&paths) else { return };
    let size = [(hi[0] - lo[0]).max(crate::geom::SAME), (hi[1] - lo[1]).max(crate::geom::SAME)];
    let room = area.shrink(12.0);
    let k = (room.width() as f64 / size[0]).min(room.height() as f64 / size[1]);
    let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    let at = |q: [f64; 2]| pos2(room.center().x + ((q[0] - mid[0]) * k) as f32, room.center().y - ((q[1] - mid[1]) * k) as f32);
    for path in &paths {
        let mut pts: Vec<egui::Pos2> = path.pts.iter().map(|q| at(*q)).collect();
        if path.closed {
            if let Some(first) = pts.first().copied() {
                pts.push(first);
            }
        }
        p.add(Shape::line(pts, Stroke::new(1.6, ACCENT)));
    }
}

impl App {
    // ----- File dialogs -----

    /// Something in this project that a reopened file wouldn't have.
    pub fn has_unsaved_work(&self) -> bool {
        let d = &self.doc;
        self.dirty && !(d.vectors.is_empty() && d.toolpaths.is_empty() && d.components.is_empty() && d.bitmaps.is_empty())
    }

    /// Goes on with this, asking first if unsaved work would be lost.
    pub fn leave_for(&mut self, leave: Leave) {
        if self.has_unsaved_work() {
            self.leave = Some(leave);
        } else {
            match leave {
                Leave::New => self.new_file(),
                Leave::Open => self.dialog_open(),
                Leave::ToStart => self.close_project(),
                Leave::Recent => self.open_recent_wanted(),
                Leave::Template => self.open_template_wanted(),
                // Closing is only asked about once the window has been told to close.
                Leave::Close => {}
            }
        }
    }

    fn recalc_question(&mut self, ctx: &egui::Context) {
        if !self.stale.ask {
            return;
        }
        let (mut now, mut later) = (false, false);
        let shown = egui::Modal::new(egui::Id::NULL.with("material-changed")).show(ctx, |ui| {
            ui.set_width(350.0);
            bold_sized(ui, crate::i18n::tr("Recalculate the toolpaths?"), 14.0, TEXT());
            ui.add_space(6.0);
            match &self.stale.note {
                Some(note) => ui.label(note.as_str()),
                None => ui.label(crate::i18n::tr(
                    "The material's settings have changed, so all the toolpaths have to be worked out again to be right.",
                )),
            };
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                now = primary(ui, crate::i18n::tr("Recalculate Now"), 120.0).clicked();
                ui.add_space((ui.available_width() - 74.0).max(0.0));
                later = ui.add_sized([74.0, 24.0], egui::Button::new(crate::i18n::tr("Later"))).clicked();
            });
        });
        if now {
            self.stale.ask = false;
            self.stale.note = None;
            self.recalculate_all();
        } else if later || shown.should_close() {
            self.stale.ask = false;
            self.stale.note = None;
            self.stale.all = true;
        }
    }

    fn leave_window(&mut self, ctx: &egui::Context) {
        let Some(leave) = self.leave else { return };
        let (mut save, mut drop_it, mut cancel) = (false, false, false);
        let shown = egui::Modal::new(egui::Id::NULL.with("unsaved-work")).show(ctx, |ui| {
            ui.set_width(350.0);
            bold_sized(ui, crate::i18n::tr("Save your changes first?"), 14.0, TEXT());
            ui.add_space(6.0);
            ui.label(crate::i18n::tr("This project has changes that haven't been saved. They'll be lost if you go on without saving."));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                save = primary(ui, crate::i18n::tr("Save"), 74.0).clicked();
                drop_it = ui.button(crate::i18n::tr("Don't Save")).clicked();
                ui.add_space((ui.available_width() - 74.0).max(0.0));
                cancel = ui.add_sized([74.0, 24.0], egui::Button::new(crate::i18n::tr("Cancel"))).clicked();
            });
        });
        if cancel || shown.should_close() {
            self.leave = None;
        } else if save || drop_it {
            self.leave = None;
            if save {
                self.dialog_save(false);
                // Its file window was closed without choosing, or it couldn't be written.
                if self.dirty {
                    return;
                }
            }
            match leave {
                Leave::New => self.new_file(),
                // The project stays until another has really been opened.
                Leave::Open => self.dialog_open(),
                Leave::ToStart => self.close_project(),
                Leave::Recent => self.open_recent_wanted(),
                Leave::Template => self.open_template_wanted(),
                Leave::Close => {
                    self.dirty = false;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    pub fn dialog_open(&mut self) {
        if let Some(path) = crate::platform::FileDialog::new()
            .add_filter(crate::i18n::tr("Projects"), &["burin", "crv3d", "crv"])
            .add_filter(crate::i18n::tr("Burin project"), &["burin"])
            .add_filter(crate::i18n::tr(".crv3d project"), &["crv3d", "crv"])
            .pick_file()
        {
            if let Err(e) = self.open_path(path) {
                self.message = Some(e);
            }
        }
    }

    pub fn dialog_save(&mut self, save_as: bool) {
        let target = match (&self.path, save_as) {
            (Some(p), false) => Some(p.clone()),
            _ => crate::platform::FileDialog::new()
                .add_filter(crate::i18n::tr("Burin project"), &["burin"])
                .set_file_name("project.burin")
                .save_file(),
        };
        if let Some(path) = target {
            if let Err(e) = self.save_to(path) {
                self.message = Some(e);
            }
        }
    }

    /// Adds the shapes of a drawing (DXF, SVG, PDF, AI, EPS) or a circuit board's drill or Gerber
    /// file to the job, selected.
    pub fn import_drawing(&mut self, path: &std::path::Path) -> Result<(), String> {
        // Older drawing files are often in other character sets; only the numbers matter here.
        let bytes = crate::platform::read(path).map_err(|e| tf!("Could not read {}: {e}", path.display()))?;
        let text = String::from_utf8_lossy(&bytes);
        let is_svg = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg"));
        let printed = path.extension().is_some_and(|e| ["pdf", "ai", "eps"].iter().any(|x| e.eq_ignore_ascii_case(x)));
        let mut masked = 0;
        let mut page_note = None;
        let mut dxf_layers: Vec<String> = Vec::new();
        let mut pictures = Vec::new();
        let name_text = path.to_string_lossy();
        let board = crate::pcbin::is_board_file(&name_text);
        let (objects, skipped) = if board {
            // A board's files each go on layers of their own (by drill size for holes), so they
            // can be cut with different tools and stay lined up with each other.
            let per_mm = if self.doc.job.units == Units::Mm { 1.0 } else { 1.0 / 25.4 };
            let b = crate::pcbin::read(&name_text, &text, per_mm);
            page_note = (!b.notes.is_empty()).then(|| b.notes.join(" "));
            dxf_layers = b.objects.iter().map(|o| o.0.clone()).collect();
            (b.objects.into_iter().map(|o| o.1).collect::<Vec<_>>(), 0)
        } else if printed {
            let per_inch = if self.doc.job.units == Units::Mm { 25.4 } else { 1.0 };
            let d = crate::pdfin::read(&bytes, per_inch)?;
            page_note = d.left_out.first().cloned();
            (d.objects, 0)
        } else if is_svg {
            let per_inch = if self.doc.job.units == Units::Mm { 25.4 } else { 1.0 };
            let d = crate::svg::read(&text, per_inch)?;
            masked = d.masked;
            pictures = d.pictures;
            (d.objects, d.skipped)
        } else {
            // A DXF's layers come in as layers of their own (one of the same name is used); a
            // drawing on one layer only goes on the active one, as before.
            let shapes = crate::dxfin::read(&text);
            let mut names: Vec<String> = shapes.iter().map(|s| s.layer.clone()).collect();
            names.sort();
            names.dedup();
            if names.len() > 1 {
                dxf_layers = shapes.iter().map(|s| s.layer.clone()).collect();
            }
            (shapes.into_iter().map(|s| vec![s.path]).collect::<Vec<_>>(), 0)
        };
        // Shapes with impossible numbers (a damaged file) are left out, and said so.
        let mut impossible = 0;
        let (objects, layers): (Vec<Vec<Path>>, Vec<Option<String>>) = objects
            .into_iter()
            .enumerate()
            .filter_map(|(k, paths)| {
                if paths.iter().all(|p| geom::sane(&p.pts)) {
                    Some((paths, dxf_layers.get(k).cloned()))
                } else {
                    impossible += 1;
                    None
                }
            })
            .unzip();
        let dxf_layers: Vec<String> =
            if dxf_layers.is_empty() { Vec::new() } else { layers.into_iter().map(Option::unwrap_or_default).collect() };
        if objects.is_empty() && pictures.is_empty() {
            return Err(tf!("{} has no lines, curves or shapes this program can read.", path.display()));
        }
        if impossible > 0 {
            page_note = Some(
                [
                    page_note.unwrap_or_default(),
                    tf!("{} shapes with impossible coordinates were left out (the file may be damaged).", impossible),
                ]
                .join(" ")
                .trim()
                .to_string(),
            );
        }
        self.checkpoint();
        self.selected.clear();
        for (k, paths) in objects.into_iter().enumerate() {
            let id = self.doc.add_vector(paths, Prim::Free);
            if let Some(name) = dxf_layers.get(k) {
                let layer = match self.doc.layers.iter().position(|l| &l.name == name) {
                    Some(at) => at,
                    None => {
                        self.doc.layers.push(crate::app::Layer::named(name));
                        self.doc.layers.len() - 1
                    }
                };
                if let Some(v) = self.doc.vectors.iter_mut().find(|v| v.id == id) {
                    v.layer = layer;
                }
            }
            self.selected.push(id);
        }
        let skipped = skipped + self.add_svg_pictures(&pictures, path);
        self.view3d = false;
        let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().to_string());
        let mut note = tf!("Imported {name}.");
        if skipped > 0 {
            note += &tf!(" {skipped} objects were left out: text must be converted to outlines first.");
        }
        if masked > 0 {
            note += &tf!(" {masked} objects are hidden in part by a mask in the file: they come in whole.");
        }
        if let Some(said) = page_note {
            note += " ";
            note += &said;
        }
        let (w, h) = (self.doc.job.width, self.doc.job.height);
        let picked = self.chosen_vectors();
        if geom::bbox(picked.flat_map(|v| v.paths.iter()))
            .is_some_and(|(lo, hi)| lo[0] < -1e-6 || lo[1] < -1e-6 || hi[0] > w + crate::geom::NEAR || hi[1] > h + crate::geom::NEAR)
        {
            note += crate::i18n::tr(" Part of it lies outside the job.");
        }
        self.status = note;
        Ok(())
    }

    pub fn dialog_export(&mut self) {
        let paths = if self.selected.is_empty() {
            self.doc.vectors.iter().filter(|v| !v.construction).flat_map(|v| v.paths.iter().cloned()).collect::<Vec<Path>>()
        } else {
            self.selected_paths()
        };
        if paths.is_empty() {
            self.status = crate::i18n::tr("There are no shapes to export.").into();
            return;
        }
        if let Some(path) =
            crate::platform::FileDialog::new().add_filter(crate::i18n::tr("Drawing"), &["dxf"]).set_file_name("shapes.dxf").save_file()
        {
            match crate::platform::write(&path, geom::dxf_write(&paths)) {
                Ok(()) => self.status = tf!("Exported {}", path.display()),
                Err(e) => self.message = Some(tf!("Could not write {}: {e}", path.display())),
            }
        }
    }

    // ----- The whole window -----

    pub fn frame(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        // Drop-down lists go as far down as the window lets them.
        let tall = list_height(ui.max_rect().height());
        ui.spacing_mut().combo_height = tall;
        if ctx.global_style().spacing.combo_height != tall {
            ctx.all_styles_mut(|s| s.spacing.combo_height = tall);
        }
        if self.doc.job.keep_sizes_sane() {
            self.status = tf!(
                "The job's sizes are kept between 1 mm and {} m across, and up to {} m thick.",
                crate::app::Job::WIDEST_MM / 1000.0,
                crate::app::Job::THICKEST_MM / 1000.0
            );
        }
        if self.message.is_none() {
            self.message = crate::settings::trouble();
        }
        crate::icons::set_tint(None);
        crate::formula::set_context(self.formula_context());
        if let Some(filter) = self.open_font_list.take() {
            ctx.data_mut(|d| d.insert_temp(egui::Id::unique(crate::fontpick::OPEN_FONT_LIST), filter));
        }
        if ctx.input(|i| i.viewport().close_requested()) && self.has_unsaved_work() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.leave = Some(Leave::Close);
        }
        self.follow_folders();
        self.leave_window(&ctx);
        self.preferences_window(&ctx);
        self.merge_window(&ctx);
        self.array_window(&ctx);
        self.guide_window(&ctx);
        self.var_copy_window(&ctx);
        self.rules_window(&ctx);
        self.template_window(&ctx);
        self.support_window(&ctx);
        self.help_window(&ctx);
        self.scale_z_window(&ctx);
        self.smooth_window(&ctx);
        self.offset_model_window(&ctx);
        self.texture_area_window(&ctx);
        self.sculpt_window(&ctx);
        self.replace_below_window(&ctx);
        self.emboss_window(&ctx);
        self.sweep_window(&ctx);
        self.extrude_window(&ctx);
        self.slice_model_window(&ctx);
        self.draft_model_window(&ctx);
        self.turn_spin_window(&ctx);
        self.variables_window(&ctx);
        self.print_setup_window(&ctx);
        self.notes_window(&ctx);
        self.backups_window(&ctx);
        self.checks_window(&ctx);
        self.resume_window(&ctx);
        self.curve_fit_window(&ctx);
        self.plates_window(&ctx);
        self.machine_setup_window(&ctx);
        self.feedback_window(&ctx);
        self.crash_window(&ctx);
        self.after_crash_window(&ctx);
        self.palette_window(&ctx);
        self.follow_curves();
        self.keep_recovery();
        self.files_dropped(&ctx);
        self.opening_window(&ctx);
        crate::crash::set_job(
            self.doc.vectors.len(),
            self.doc.toolpaths.len(),
            self.doc.toolpaths.iter().map(|t| t.moves.len() as u64).sum(),
        );
        self.recalc_question(&ctx);
        self.poll_recalc();
        // The texture form shows its lines on the sheet as its settings change.
        if matches!(&self.left, LeftForm::Xform(f) if f.kind == Xform::WaveTexture) {
            let _ = self.wave_preview_lines();
        } else {
            self.wave_preview = None;
        }
        match self.busy_apply {
            Some(0) => {
                self.busy_apply = None;
                self.apply_xform();
            }
            Some(n) => {
                self.busy_apply = Some(n - 1);
                // Over the drawing too, where the eye is.
                egui::Area::new(egui::Id::unique("busy-apply"))
                    .order(egui::Order::Foreground)
                    .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                    .interactable(false)
                    .show(&ctx, |ui| {
                        egui::Frame::popup(ui.style()).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(crate::i18n::tr("Working it out..."));
                            });
                        });
                    });
                ctx.request_repaint();
            }
            None => {}
        }
        if let Some(text) = self.clipboard_out.take() {
            ctx.copy_text(text);
        }
        self.poll_solidcraft();
        if self.solidcraft_job.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        self.keyboard(ui);
        self.maintain_constraints();
        if self.carve.anim.playing {
            let total: usize = self.carve.anim.queue.iter().filter_map(|i| self.queued(*i)).map(|t| t.moves.len()).sum();
            let mut left = if self.carve.anim.rush { usize::MAX } else { 1 + (self.carve.speed.powi(4) * total as f32 / 45.0) as usize };
            // A little at a time, and never for long: the window must go on answering.
            let started = crate::platform::Instant::now();
            let budget = if self.surface.in_background { std::time::Duration::from_millis(14) } else { std::time::Duration::MAX };
            while left > 0 {
                let some = left.min(500);
                let more = self.advance_preview(some);
                left -= some;
                if !more || started.elapsed() >= budget {
                    break;
                }
            }
            if !self.carve.anim.playing {
                self.carve.anim.rush = false;
            }
            self.bump_surface();
            ui.ctx().request_repaint();
        }

        egui::Panel::top("menu")
            .exact_size(34.0)
            .frame(Frame::new().fill(CHROME()).inner_margin(Margin::symmetric(8, 3)))
            .show(ui, |ui| self.menu_bar(ui));
        if self.screen == Screen::Start {
            self.start_screen(ui);
        } else {
            egui::Panel::bottom("status")
                .exact_size(22.0)
                .frame(Frame::new().fill(CHROME()).inner_margin(Margin::symmetric(4, 2)))
                .show(ui, |ui| self.status_bar(ui));
            self.follow_persona();
            self.left_panel(ui);
            self.right_panel(ui);
            egui::CentralPanel::default().frame(Frame::new().fill(WORKSPACE())).show(ui, |ui| self.centre(ui));
            self.inspector(&ctx);
        }
        self.windows(ui);
        // Last, so that a shape let go this frame counts at once, whatever is on the screen.
        self.note_changed_shapes();
        // Started just now, by the shape let go or a button above.
        if self.recalc.is_some() {
            ui.ctx().request_repaint();
        }
    }

    /// The component list takes the keys when a component is chosen and no shape is, standing in for
    /// a tree having the focus.
    pub(crate) fn component_list_in_use(&self) -> bool {
        self.left_tab == LeftTab::Modeling && self.selected.is_empty() && self.selected_comp.is_some_and(|i| i < self.doc.components.len())
    }

    /// Up and Down choose the component above or below the chosen one, and stop at the ends,
    /// with one component chosen.
    fn component_keys(&mut self, ctx: &egui::Context) {
        if !self.component_list_in_use() || self.recalc.is_some() || ctx.egui_wants_keyboard_input() || self.screen != Screen::Work {
            return;
        }
        let step = ctx.input(|i| i.key_pressed(egui::Key::ArrowDown) as i32 - i.key_pressed(egui::Key::ArrowUp) as i32);
        if let Some(i) = self.selected_comp.filter(|_| step != 0) {
            // In the order of the list: level after level.
            let mut order: Vec<usize> = (0..self.doc.components.len()).collect();
            order.sort_by_key(|i| crate::levels::level_of(&self.doc.components[*i], &self.doc.levels));
            let to = order.iter().position(|o| *o == i).and_then(|at| at.checked_add_signed(step as isize));
            if let Some(j) = to.and_then(|at| order.get(at)) {
                self.selected_comp = Some(*j);
            }
        }
    }

    /// The arrow keys move the selection: Shift ten times as far, Ctrl a hundred, Alt a tenth,
    /// and Ctrl with Shift a fixed distance.
    fn nudge(&mut self, ctx: &egui::Context) {
        use egui::Key;
        let arrows = [(Key::ArrowLeft, -1.0, 0.0), (Key::ArrowRight, 1.0, 0.0), (Key::ArrowDown, 0.0, -1.0), (Key::ArrowUp, 0.0, 1.0)];
        if self.nudging && !ctx.input(|i| arrows.iter().any(|(k, ..)| i.key_down(*k))) {
            self.nudging = false;
            ctx.request_repaint();
        }
        if self.selected.is_empty() || !self.drawing_here() || self.recalc.is_some() || ctx.egui_wants_keyboard_input() {
            return;
        }
        // While a line is drawn the arrows are the line's.
        if self.line_points().is_some_and(|p| !p.is_empty()) {
            return;
        }
        let (mut dx, mut dy) = (0.0, 0.0);
        ctx.input(|i| {
            for (k, x, y) in arrows {
                if i.key_pressed(k) {
                    dx += x;
                    dy += y;
                }
            }
        });
        if dx == 0.0 && dy == 0.0 {
            return;
        }
        let (cmd, shift, alt) = ctx.input(|i| (i.modifiers.command, i.modifiers.shift, i.modifiers.alt));
        let times = if cmd {
            100.0
        } else if shift {
            10.0
        } else if alt {
            0.1
        } else {
            1.0
        };
        let metric = self.doc.job.units == Units::Mm;
        let step = match (cmd && shift, metric) {
            (true, true) => 0.1,
            (true, false) => 0.125,
            (false, true) => times,
            (false, false) => 0.05 * times,
        };
        // With the node tool and points picked, the points move rather than the shape.
        if self.tool == Tool2::Nodes && !self.live_picked_nodes().is_empty() {
            let keep = self.nudging;
            if keep {
                // One step to undo for the whole run of key presses.
                let picked = self.live_picked_nodes();
                for v in self.doc.vectors.iter_mut() {
                    let mine: Vec<usize> = picked.iter().filter(|n| n.0 == v.id).map(|n| n.1).collect();
                    if let Prim::Bezier { anchors, closed } = &mut v.prim {
                        for k in mine {
                            let a = anchors[k];
                            crate::bezier::drag(&mut anchors[k], 0, [a.at[0] + dx * step, a.at[1] + dy * step], false);
                        }
                        crate::bezier::refresh_smart(anchors, *closed);
                        v.paths = v.prim.paths();
                    }
                }
            } else {
                self.nudge_picked_nodes([dx * step, dy * step]);
                self.nudging = true;
            }
            ctx.request_repaint();
            self.status = tf!("Moved the picked points by {} {}.", toolpath::trim(step), self.doc.job.unit());
            return;
        }
        if !self.nudging {
            self.checkpoint();
            self.nudging = true;
        }
        self.translate_selected(dx * step, dy * step);
        // A key let go within this same frame wouldn't bring another one, and the move would never end.
        ctx.request_repaint();
        self.status = tf!(
            "Moved the selection by {} {}. Shift: x10, Ctrl: x100, Alt: x0.1, Ctrl+Shift: fixed.",
            toolpath::trim(step),
            self.doc.job.unit()
        );
    }

    fn keyboard(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        // Keys pressed while choosing them don't do anything else.
        if self.prefs.open {
            return;
        }
        self.nudge(&ctx);
        self.component_keys(&ctx);
        if self.sculpt.is_some() {
            // While sculpting, the numbers choose the tool.
            self.sculpt_keys(&ctx);
            return;
        }
        if self.recalc.is_some() {
            return;
        }
        if ctx.egui_wants_keyboard_input() || self.screen != Screen::Work {
            return;
        }
        // Keys typed while dragging are a value, not shortcuts.
        if self.dragging_a_value() {
            return;
        }
        if self.drawing_here() && self.line_tool_keys(&ctx) {
            return;
        }
        // An action chosen in the command search counts as its key pressed.
        let forced = self.palette.action.take();
        let k = KeyPress { keys: self.keys, forced, ctx };
        // The order below is the order the keys are tried in: an earlier one can use up a key.
        if self.drawing_here() {
            self.group_keys(&k);
            self.piece_keys(&k);
            self.mirror_and_turn_keys(&k);
        }
        self.delete_keys(&k);
        if self.escape_and_enter_keys(&k) {
            return;
        }
        self.history_and_selection_keys(&k);
        self.file_keys(&k);
        self.clipboard_keys(&k);
        self.import_keys(&k);
        self.view_keys(&k);
        self.repeat_draw_key(&k);
        self.side_and_zoom_keys(&k);
        self.tab_keys(&k);
        self.panel_keys(&k);
        if self.drawing_here() {
            self.tool_switch_keys(&k);
            self.form_keys(&k);
            self.draw_shape_keys(&k);
        }
    }

    /// Whether a move, turn or scale is being dragged: the keys typed then are a value.
    fn dragging_a_value(&self) -> bool {
        matches!(
            self.view2d.drag,
            crate::canvas::Drag::Move { .. } | crate::canvas::Drag::Rotate { .. } | crate::canvas::Drag::Scale { .. }
        )
    }

    /// Group, and the four ways to ungroup.
    fn group_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::Group) {
            self.group_selected();
        }
        // All the levels or one, and everything back on its own layer or staying on the group's.
        for (action, deep, own_layers) in [
            (Action::Ungroup, false, true),
            (Action::UngroupAll, true, true),
            (Action::UngroupStay, false, false),
            (Action::UngroupAllStay, true, false),
        ] {
            if k.fired(action) {
                self.ungroup_with(deep, own_layers);
            }
        }
    }

    /// Making, choosing, adjusting and releasing a piece.
    fn piece_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::MakePiece) {
            self.make_piece();
        }
        if k.fired(Action::SelectPiece) && self.selection_in_piece() {
            self.select_piece();
        }
        if k.fired(Action::AdjustPiece) && (self.selection_in_piece() || self.adjust_piece) {
            self.adjust_piece = !self.adjust_piece;
        }
        if k.fired(Action::ReleasePiece) {
            self.release_piece();
        }
    }

    /// Mirroring and the quarter turns: these belong to the select tool, with nothing being drawn or dragged.
    fn mirror_and_turn_keys(&mut self, k: &KeyPress) {
        if self.tool != Tool2::Select || !matches!(self.left, LeftForm::None) || !matches!(self.view2d.drag, crate::canvas::Drag::None) {
            return;
        }
        for (action, across, about_job, copy) in [
            (Action::MirrorX, true, false, false),
            (Action::MirrorXJob, true, true, false),
            (Action::MirrorXCopy, true, false, true),
            (Action::MirrorXJobCopy, true, true, true),
            (Action::MirrorY, false, false, false),
            (Action::MirrorYJob, false, true, false),
            (Action::MirrorYCopy, false, false, true),
            (Action::MirrorYJobCopy, false, true, true),
        ] {
            if k.fired(action) {
                self.mirror(across, None, about_job, copy);
            }
        }
        if k.fired(Action::TurnLeft) {
            self.turn_selected(45.0);
        }
        if k.fired(Action::TurnRight) {
            self.turn_selected(-45.0);
        }
    }

    fn delete_keys(&mut self, k: &KeyPress) {
        if (k.fired(Action::Delete) || k.fired(Action::DeleteAgain)) && self.tool == Tool2::Nodes && !self.live_picked_nodes().is_empty() {
            // With the node tool and points picked, Delete takes the points, not the shape.
            self.delete_picked_nodes();
        } else if k.fired(Action::Delete) || k.fired(Action::DeleteAgain) {
            // A chosen rule goes first, and the shapes stay; with no shape chosen, the component goes.
            match self.rules.selected.filter(|_| matches!(&self.left, LeftForm::Xform(f) if f.kind == Xform::Constraints)) {
                Some(i) => self.remove_rule(i),
                None if self.component_list_in_use() => self.delete_component(),
                None if self.delete_picture() => {}
                None => self.delete_selected(),
            }
        }
    }

    /// Escape backs out of the tool in hand, Enter finishes a line. True when nothing after it should be tried.
    fn escape_and_enter_keys(&mut self, k: &KeyPress) -> bool {
        use egui::Key;
        if k.pressed(Key::Escape) && self.dim.edit.is_some() {
            // The dimension's box answers Escape itself: the tool behind it stays.
        } else if k.pressed(Key::Escape) && self.tool == Tool2::Pencil {
            // Escape drops a line being drawn, then leaves the pencil.
            if self.pencil.stroke.is_empty() {
                self.tool = Tool2::Select;
            } else {
                self.pencil.stroke.clear();
            }
            return true;
        }
        if k.pressed(Key::Escape) && self.tool == Tool2::Measure && self.measure.pending {
            // A measure begun is dropped first; the next Escape leaves the tool.
            self.measure.line = None;
            self.measure.pending = false;
            self.measure.press = None;
        } else if k.pressed(Key::Escape) {
            // Only the select tool's own Escape drops the selection: anywhere else it just ends that tool.
            if self.tool == Tool2::Select && matches!(self.left, LeftForm::None) {
                self.selected.clear();
            }
            if let LeftForm::Draw(f) = &mut self.left {
                f.points.clear();
            }
            self.rules.picks.clear();
            self.close_left_form();
            self.tool = Tool2::Select;
            self.handles_on = None;
        }
        if k.pressed(Key::Enter) && matches!(&self.left, LeftForm::Draw(f) if !f.points.is_empty()) {
            self.finish_line(false);
        }
        false
    }

    fn history_and_selection_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::Undo) {
            self.do_undo();
        }
        if k.fired(Action::Redo) || k.fired(Action::RedoAgain) {
            self.do_redo();
        }
        if k.fired(Action::SelectAll) {
            self.select_all();
        }
        if k.fired(Action::SelectSimilar) {
            let tol = self.default_similar_tolerance();
            self.select_similar(tol);
        }
    }

    fn file_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::Save) {
            self.dialog_save(false);
        }
        if k.fired(Action::SaveAs) {
            self.dialog_save(true);
        }
        if k.fired(Action::Open) {
            self.leave_for(Leave::Open);
        }
        if k.fired(Action::New) {
            self.leave_for(Leave::New);
        }
    }

    fn clipboard_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::Copy) {
            self.copy_selected();
        }
        if k.fired(Action::Cut) {
            self.copy_selected();
            self.delete_selected();
        }
        if k.fired(Action::Paste) {
            let text = k.ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Paste(t) = e { Some(t.clone()) } else { None }));
            self.paste_from(text);
        }
    }

    fn import_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::Import) {
            self.dialog_import();
        }
        if k.fired(Action::IncrementSave) {
            self.increment_and_save();
        }
    }

    /// Redraw, and the 2D and 3D views.
    fn view_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::Refresh) {
            k.ctx.request_repaint();
        }
        if k.fired(Action::View2d) {
            self.view3d = false;
        }
        if k.fired(Action::View3d) {
            self.view3d = true;
        }
    }

    /// Space opens the last drawing form again; with a line being drawn it finishes the line
    /// instead, which is handled by the line tool.
    fn repeat_draw_key(&mut self, k: &KeyPress) {
        if self.drawing_here()
            && matches!(self.left, LeftForm::None)
            && matches!(self.view2d.drag, crate::canvas::Drag::None)
            && k.pressed(egui::Key::Space)
        {
            if let Some(kind) = self.last_draw {
                self.start_draw(kind);
            }
        }
    }

    /// The side of the job shown, tiling the windows, and zooming to the job.
    fn side_and_zoom_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::TopSide) {
            self.set_active_face(0);
        }
        if k.fired(Action::BottomSide) {
            self.set_active_face(1);
        }
        if k.fired(Action::MultiSided) && self.doc.job.two_sided {
            self.carve.multi_sided = !self.carve.multi_sided;
        }
        if k.fired(Action::TileSideBySide) {
            self.tile(crate::app::Tiling::SideBySide);
        }
        if k.fired(Action::TileStacked) {
            self.tile(crate::app::Tiling::Stacked);
        }
        if k.fired(Action::ZoomFit) || k.fired(Action::ZoomFitAgain) {
            self.zoom_to_job();
        }
    }

    /// The tabs of the left panel.
    fn tab_keys(&mut self, k: &KeyPress) {
        let tab = if k.fired(Action::DrawingOrModeling) {
            Some(if self.left_tab == LeftTab::Modeling { LeftTab::Drawing } else { LeftTab::Modeling })
        } else if k.fired(Action::DrawingTab) {
            Some(LeftTab::Drawing)
        } else if k.fired(Action::LayersTab) {
            Some(LeftTab::Layers)
        } else {
            None
        };
        if let Some(tab) = tab {
            self.left_tab = tab;
            self.left_open = true;
            self.close_left_form();
            if self.persona == Persona::Machining {
                self.set_persona(Persona::Design);
            }
        }
    }

    fn panel_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::LeftPanel) {
            if self.persona == Persona::Machining {
                self.set_persona(Persona::Design);
            } else {
                self.left_open = !self.left_open;
            }
            self.view2d.auto_fit = true;
        }
        if k.fired(Action::RightPanel) {
            if self.persona == Persona::Design {
                self.set_persona(Persona::Machining);
            } else {
                self.right_open = !self.right_open;
            }
            self.view2d.auto_fit = true;
        }
    }

    /// Switching to the zoom box, node or measure tool.
    fn tool_switch_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::ZoomBox) && !self.view3d {
            self.tool = if self.tool == Tool2::ZoomBox { Tool2::Select } else { Tool2::ZoomBox };
        }
        if k.fired(Action::NodesOrSelect) && !self.form_to_nodes() {
            self.tool = if self.tool == Tool2::Nodes { Tool2::Select } else { Tool2::Nodes };
            self.left = LeftForm::None;
        }
        if k.fired(Action::Measure) {
            self.tool = Tool2::Measure;
            self.left = LeftForm::None;
        }
    }

    /// Opening the move, size, rotate, join and align forms, centring and editing a shape.
    fn form_keys(&mut self, k: &KeyPress) {
        for (action, form) in [
            (Action::MoveForm, Xform::Move),
            (Action::SizeForm, Xform::Scale),
            (Action::RotateForm, Xform::Rotate),
            (Action::JoinForm, Xform::Join),
            (Action::AlignForm, Xform::Align),
        ] {
            if k.fired(action) {
                self.start_xform(form);
            }
        }
        if k.fired(Action::CentreOnMaterial) {
            self.align_selected(Some(0), Some(0));
        }
        if k.fired(Action::EditShape) {
            self.edit_selected_shape();
        }
    }

    /// Starting to draw each kind of shape.
    fn draw_shape_keys(&mut self, k: &KeyPress) {
        for (action, kind) in [
            (Action::DrawLines, DrawKind::Polyline),
            (Action::DrawCircle, DrawKind::Circle),
            (Action::DrawEllipse, DrawKind::Ellipse),
            (Action::DrawRect, DrawKind::Rect),
            (Action::DrawPolygon, DrawKind::Polygon),
            (Action::DrawStar, DrawKind::Star),
            (Action::DrawArc, DrawKind::Arc),
            (Action::DrawCurve, DrawKind::Curve),
            (Action::DrawSpiral, DrawKind::Spiral),
            (Action::DrawText, DrawKind::Text),
        ] {
            if k.fired(action) {
                self.start_draw(kind);
            }
        }
    }

    pub(crate) fn zoom_to_job(&mut self) {
        if self.view3d {
            self.cam.zoom = 1.0;
            self.cam.pan = egui::Vec2::ZERO;
        } else {
            self.view2d.auto_fit = true;
            self.view2d.rect = Rect::NOTHING;
        }
    }

    /// Under the version on the start page: once, whether to look for new versions at start
    /// (Burin asks nothing of anyone without a yes); then, when one is out, a link to it.
    fn update_notice(&mut self, ui: &mut Ui, width: f32) {
        if !crate::update::available() {
            return;
        }
        crate::update::start(ui.ctx());
        let state = crate::update::state();
        if let Some((version, page)) = &state.newer {
            ui.add_space(8.0);
            ui.vertical_centered(|ui| {
                let text = tf!("Burin {} is out: download it", version);
                let button = egui::Button::new(RichText::new(text).strong().size(13.0).color(Color32::WHITE))
                    .fill(theme::ACCENT)
                    .corner_radius(14.0)
                    .min_size(vec2(0.0, 28.0));
                let response = ui.add(button);
                if response.clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(page.clone()));
                }
                label_widget(&response, crate::i18n::tr("Opens the new version's page, with what's new and the files to download."));
                response.on_hover_text(crate::i18n::tr("Opens the new version's page, with what's new and the files to download."));
            });
        } else if state.choice.is_none() {
            ui.add_space(8.0);
            Frame::new().fill(CARD()).corner_radius(8).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
                ui.set_width(width - 24.0);
                ui.label(RichText::new(crate::i18n::tr("Look for a new version each time Burin starts?")).size(12.5));
                ui.label(RichText::new(crate::i18n::tr("Burin then only asks the project's page on GitHub for the latest version's number; nothing about you or your work is sent.")).size(11.0).color(theme::MUTED()));
                ui.horizontal(|ui| {
                    if ui.button(crate::i18n::tr("Yes")).clicked() {
                        crate::update::set_choice(true, ui.ctx());
                    }
                    if ui.button(crate::i18n::tr("No")).clicked() {
                        crate::update::set_choice(false, ui.ctx());
                    }
                });
            });
        }
    }

    /// Choosing the language and the keys. The list waits for a key while one is being changed.
    fn preferences_window(&mut self, ctx: &egui::Context) {
        if !self.prefs.open {
            return;
        }
        if let Some(action) = self.prefs.waiting {
            if let Some(key) = ctx.input(Shortcut::pressed_now) {
                if key.key == egui::Key::Escape {
                    self.prefs.waiting = None;
                    self.prefs.note.clear();
                } else if crate::keys::reserved(key.key) {
                    self.prefs.note = tf!("{} can't be changed: it already has its own use.", key.text());
                } else if let Some(other) = self.keys.taken_by(key, action) {
                    self.prefs.note = tf!("{} is already used by: {}", key.text(), crate::keys::action_name(other));
                } else {
                    self.keys.set(action, Some(key));
                    self.prefs.waiting = None;
                    self.prefs.note.clear();
                    crate::keys::save(self.keys);
                }
            }
        }
        let mut open = true;
        // Burin's own layout: the language and look as pictures to pick, then the keys grouped
        // under their icons, each key drawn as a key cap.
        egui::Window::new(crate::i18n::tr("Preferences")).id(egui::Id::unique("preferences")).open(&mut open).collapsible(false).default_width(480.0).default_height(680.0).pivot(Align2::CENTER_CENTER).default_pos(ctx.content_rect().center()).show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            let heading = |ui: &mut Ui, icon: Icon, text: &str| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                    icons::paint(ui.painter(), r, icon, true);
                    ui.label(RichText::new(text).strong().size(13.5));
                });
            };
            ui.columns(2, |cols| {
                let ui = &mut cols[0];
                heading(ui, Icon::Text, crate::i18n::tr("Language"));
                let langs: Vec<crate::i18n::Lang> = crate::i18n::Lang::ALL.into_iter().collect();
                let names: Vec<&str> = langs.iter().map(|l| l.name()).collect();
                let at = langs.iter().position(|l| *l == crate::i18n::language()).unwrap_or(0);
                if let Some(k) = pills(ui, &names, at) {
                    if langs[k] != crate::i18n::language() {
                        crate::set_language(langs[k]);
                        crate::keys::save(self.keys);
                    }
                }
                let ui = &mut cols[1];
                // The dark look, or the light "workshop" one: warm paper, wood and ink.
                heading(ui, Icon::Eye, crate::i18n::tr("Look"));
                ui.horizontal(|ui| {
                    let light = theme::light();
                    for (on, name) in [(false, crate::i18n::tr("Dark")), (true, crate::i18n::tr("Light (workshop)"))] {
                        if look_tile(ui, on, name, light == on).clicked() && light != on {
                            theme::set_light(on);
                            theme::save_look();
                            setup_style(ui.ctx());
                        }
                    }
                });
            });
            if crate::update::available() {
                ui.separator();
                let mut look = crate::update::state().choice == Some(true);
                if ui.checkbox(&mut look, crate::i18n::tr("Look for a new version each time Burin starts")).changed() {
                    crate::update::set_choice(look, ui.ctx());
                }
            }
            if !crate::platform::WEB {
                ui.separator();
                egui::CollapsingHeader::new(RichText::new(crate::i18n::tr("Folders of the file boxes")).strong().size(13.5)).id_salt("folders").default_open(cfg!(test)).show(ui, |ui| self.folder_choices(ui));
            }
            ui.separator();
            heading(ui, Icon::Edit, crate::i18n::tr("Keyboard Shortcuts"));
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                icons::paint(ui.painter(), r, Icon::ZoomSel, true);
                ui.add(egui::TextEdit::singleline(&mut self.prefs.filter).hint_text(crate::i18n::tr("Find a command")).desired_width(200.0));
            });
            ui.label(RichText::new(crate::i18n::tr("Click a key to change it, then press the new one. Escape cancels.")).size(11.5).color(MUTED()));
            if !self.prefs.note.is_empty() {
                ui.label(RichText::new(self.prefs.note.as_str()).color(theme::ERROR));
            }
            let filter = self.prefs.filter.trim().to_lowercase();
            egui::ScrollArea::vertical().max_height(ui.available_height() - 74.0).auto_shrink([false, false]).show(ui, |ui| {
                for (section, actions) in crate::keys::SECTIONS {
                    let shown: Vec<_> = actions.iter().copied().filter(|a| filter.is_empty() || crate::keys::action_name(*a).to_lowercase().contains(&filter)).collect();
                    if shown.is_empty() {
                        continue;
                    }
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                        icons::paint(ui.painter(), r, section_icon(section), true);
                        small_caps(ui, crate::i18n::tr(section));
                    });
                    Frame::new().fill(CARD()).corner_radius(6).inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for action in shown {
                            ui.horizontal(|ui| {
                                let name_width = (ui.available_width() - 160.0).max(80.0);
                                ui.allocate_ui_with_layout(vec2(name_width, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                    ui.set_min_width(name_width);
                                    ui.add(egui::Label::new(crate::keys::action_name(action)).truncate());
                                });
                                let waiting = self.prefs.waiting == Some(action);
                                let text = if waiting { crate::i18n::tr("Press a key...").to_string() } else { self.keys.text(action) };
                                if key_cap(ui, &text, waiting).clicked() {
                                    self.prefs.waiting = (!waiting).then_some(action);
                                    self.prefs.note.clear();
                                }
                                let has = self.keys.get(action).is_some();
                                let (r, response) = ui.allocate_exact_size(vec2(20.0, 20.0), if has { Sense::click() } else { Sense::hover() });
                                if has {
                                    icons::paint(ui.painter(), r.shrink(2.0), Icon::Trash, response.hovered());
                                }
                                label_widget(&response, crate::i18n::tr("Remove this key"));
                                if response.on_hover_text(crate::i18n::tr("Remove this key")).clicked() && has {
                                    self.keys.set(action, None);
                                    self.prefs.waiting = None;
                                    self.prefs.note.clear();
                                    crate::keys::save(self.keys);
                                }
                            });
                        }
                    });
                }
            });
            ui.separator();
            ui.label(RichText::new(crate::i18n::tr("These keys can't be changed: the arrows move the selection, Escape cancels, Enter finishes a line, and Space starts a new one.")).size(11.5).color(MUTED()));
            if worded_button(ui, true, Icon::Undo, crate::i18n::tr("Restore Default Keys")).clicked() {
                self.keys = crate::keys::Keys::default();
                self.prefs.waiting = None;
                self.prefs.note.clear();
                crate::keys::save(self.keys);
            }
        });
        if !open {
            self.prefs.open = false;
            self.prefs.waiting = None;
            self.prefs.note.clear();
        }
    }

    pub fn select_all(&mut self) {
        self.selected = self.doc.vectors.iter().filter(|v| self.doc.can_pick(v)).map(|v| v.id).collect();
    }

    pub fn close_left_form(&mut self) {
        if !matches!(self.left, LeftForm::Job { .. }) {
            self.left = LeftForm::None;
        }
    }

    fn menu_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let w = &mut ui.visuals_mut().widgets;
            w.inactive.bg_stroke = Stroke::NONE;
            w.inactive.weak_bg_fill = Color32::TRANSPARENT;
            let work = self.screen == Screen::Work;
            ui.add_space(2.0);
            bold_sized(ui, "Burin", 14.0, ACCENT);
            ui.add_space(4.0);
            if work && self.persona != Persona::Both {
                self.persona_switch(ui);
                ui.add_space(6.0);
            }
            self.main_menus(ui, work);
            if work {
                self.quick_actions(ui);
            }
        });
    }

    /// What is wanted from anywhere: the file, undo, the clipboard, and the job itself.
    fn quick_actions(&mut self, ui: &mut Ui) {
        let some = !self.selected.is_empty();
        let divider = |ui: &mut Ui| {
            let (r, _) = ui.allocate_exact_size(vec2(9.0, 22.0), Sense::hover());
            ui.painter().line_segment([r.center_top(), r.center_bottom()], Stroke::new(1.0, LINE()));
        };
        // The job's size stays on the far right, however little room is left.
        let job = self.doc.job.clone();
        let text = format!(
            "{} \u{d7} {} \u{d7} {} {}",
            toolpath::trim(job.width),
            toolpath::trim(job.height),
            toolpath::trim(job.thickness),
            job.unit()
        );
        let galley = ui.painter().layout_no_wrap(text, FontId::proportional(12.5), TEXT());
        let chip_width = galley.size().x + 44.0;
        // The sheet chip beside it, as wide as the sheet's name; only its number when room is short.
        // Too narrow even for that, it gives way: the tabs under the view still show the sheets.
        let width_of = |app: &App, ui: &Ui, compact: bool| {
            ui.painter().layout_no_wrap(app.sheet_chip_label(compact), FontId::proportional(12.5), TEXT()).size().x + 52.0
        };
        let spare = ui.available_width() - chip_width - (5.0 * 29.0 + 2.0 * 15.0 + 20.0);
        let (full_width, small_width) = (width_of(self, ui, false), width_of(self, ui, true));
        let (sheet_chip, compact, sheet_width) = if spare >= full_width {
            (true, false, full_width)
        } else if spare >= small_width {
            (true, true, small_width)
        } else {
            (false, true, 0.0)
        };
        ui.add_space(6.0);
        divider(ui);
        ui.spacing_mut().item_spacing.x = 1.0;
        let actions: [(Icon, &str, bool); 3] = [
            (Icon::New, crate::i18n::tr("New"), true),
            (Icon::Open, crate::i18n::tr("Open"), true),
            (Icon::Save, crate::i18n::tr("Save"), true),
        ];
        for (icon, tip, on) in actions {
            if icon_button(ui, icon, tip, on, false).clicked() {
                match icon {
                    Icon::New => self.leave_for(Leave::New),
                    Icon::Open => self.leave_for(Leave::Open),
                    _ => self.dialog_save(false),
                }
            }
        }
        divider(ui);
        if icon_button(ui, Icon::Undo, crate::i18n::tr("Undo"), !self.undo.is_empty(), false).clicked() {
            self.do_undo();
        }
        if icon_button(ui, Icon::Redo, crate::i18n::tr("Redo"), !self.redo.is_empty(), false).clicked() {
            self.do_redo();
        }
        // Everything from here on is also in the menus, so it can give way on a narrow window.
        const ICON: f32 = 29.0;
        const DIVIDER: f32 = 15.0;
        let room = ui.available_width() - chip_width - sheet_width - 12.0;
        if room >= 4.0 * ICON + DIVIDER {
            divider(ui);
            if icon_button(ui, Icon::Cut, crate::i18n::tr("Cut"), some, false).clicked() {
                self.copy_selected();
                self.delete_selected();
            }
            if icon_button(ui, Icon::Copy, crate::i18n::tr("Copy"), some, false).clicked() {
                self.copy_selected();
            }
            if icon_button(ui, Icon::Paste, crate::i18n::tr("Paste"), !self.clipboard.is_empty(), false).clicked() {
                self.paste();
            }
            if icon_button(ui, Icon::SelectAll, crate::i18n::tr("Select all"), true, false).clicked() {
                self.select_all();
            }
        }
        if room >= 6.0 * ICON + 2.0 * DIVIDER {
            divider(ui);
            if icon_button(ui, Icon::Import, crate::i18n::tr("Import a file: drawing, picture or 3D model"), true, false).clicked() {
                self.dialog_import();
            }
            if icon_button(ui, Icon::Export, crate::i18n::tr("Export shapes"), true, false).clicked() {
                self.dialog_export();
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(6.0);
            let (rect, resp) = ui.allocate_exact_size(vec2(chip_width, 24.0), Sense::click());
            let lit = resp.hovered();
            ui.painter().rect(rect, 12.0, if lit { theme::BUTTON_HOVER() } else { theme::CARD() }, Stroke::NONE, StrokeKind::Inside);
            icons::paint(
                ui.painter(),
                Rect::from_center_size(rect.left_center() + vec2(15.0, 0.0), vec2(20.0, 20.0)),
                Icon::JobSetup,
                true,
            );
            ui.painter().galley(pos2(rect.left() + 29.0, rect.center().y - galley.size().y / 2.0), galley.clone(), TEXT());
            label_widget(&resp, crate::i18n::tr("Stock & origin..."));
            let tip = tf!("Stock & origin: change the size, thickness, units and origin.\nOrigin: {}", job.datum.label());
            if resp.on_hover_text(tip).clicked() {
                self.open_job_setup();
            }
            if sheet_chip {
                self.sheet_chip(ui, compact);
            }
        });
    }

    fn status_bar(&mut self, ui: &mut Ui) {
        let rect = ui.max_rect();
        let p = ui.painter();
        let font = FontId::proportional(12.0);
        let c = TEXT();
        // The status message gives way to the sketch state when the window is narrow.
        let state_width = self.definition_text().map_or(0.0, |(text, colour)| p.layout_no_wrap(text, font.clone(), colour).size().x + 18.0);
        let status_end = (rect.right() - 546.0 - state_width).max(rect.left() + 40.0);
        let status_area = Rect::from_min_max(rect.min, pos2(status_end, rect.bottom()));
        p.with_clip_rect(status_area).text(rect.left_center() + vec2(2.0, 0.0), Align2::LEFT_CENTER, &self.status, font.clone(), c);
        let x = rect.right() - 540.0;
        let y = rect.right() - 358.0;
        if self.view2d.grid && !self.view3d {
            let unit = self.doc.job.unit();
            p.text(
                pos2(y + 186.0, rect.center().y),
                Align2::LEFT_CENTER,
                tf!("Grid {} {unit}", toolpath::trim(self.grid_steps().0)),
                font.clone(),
                MUTED(),
            );
        }
        if let Some((text, colour)) = self.definition_text() {
            p.text(pos2(x - 12.0, rect.center().y), Align2::RIGHT_CENTER, text, font.clone(), colour);
        }
        let line = Stroke::new(1.0, LINE());
        p.line_segment([pos2(x - 6.0, rect.top()), pos2(x - 6.0, rect.bottom())], line);
        p.line_segment([pos2(y - 6.0, rect.top()), pos2(y - 6.0, rect.bottom())], line);
        if self.drawing_here() {
            if let Some(cursor) = self.view2d.cursor {
                let zero = self.doc.job.origin();
                p.text(
                    pos2(x, rect.center().y),
                    Align2::LEFT_CENTER,
                    format!("X: {:.4} Y: {:.4}", cursor[0] - zero[0], cursor[1] - zero[1]),
                    font.clone(),
                    c,
                );
            }
        }
        if let Some((lo, hi)) = self.selected_bbox() {
            let layer = self
                .doc
                .vectors
                .iter()
                .find(|v| self.selected.contains(&v.id))
                .and_then(|v| self.doc.layers.get(v.layer))
                .map_or("", |l| l.name.as_str());
            p.text(
                pos2(y, rect.center().y),
                Align2::LEFT_CENTER,
                format!("W:{:.4}  H:{:.4}  L:{layer}", hi[0] - lo[0], hi[1] - lo[1]),
                font,
                c,
            );
        }
    }

    // ----- Start screen -----

    fn ornament(&mut self, ctx: &egui::Context) -> egui::TextureId {
        self.surface
            .ornament
            .get_or_insert_with(|| {
                // A carved rosette, lit from the top left and blended with the panel grey.
                let (w, h) = (250usize, 340usize);
                let height = |x: f32, y: f32| -> f32 {
                    let (dx, dy) = (x - 125.0, y - 180.0);
                    let r = (dx * dx + dy * dy).sqrt();
                    let a = dy.atan2(dx);
                    let disc = ((118.0 - r) / 3.0).clamp(0.0, 1.0) * 5.0 - ((104.0 - r) / 3.0).clamp(0.0, 1.0) * 3.0;
                    let petals = (84.0 * (0.72 + 0.28 * (8.0 * a).cos()) - r).clamp(0.0, 16.0);
                    let centre = (16.0 - r).clamp(0.0, 8.0) * 1.2;
                    disc + petals * 0.7 + centre
                };
                let mut pixels = Vec::with_capacity(w * h);
                for y in 0..h {
                    for x in 0..w {
                        let (fx, fy) = (x as f32, y as f32);
                        let shade = (height(fx + 1.0, fy + 1.0) - height(fx - 1.0, fy - 1.0)) * 7.0;
                        let fade = (y as f32 / 90.0).min(1.0);
                        let v = (-shade * fade * 0.35).clamp(-16.0, 34.0) + 3.0 * fade;
                        pixels.push(Color32::from_rgb(
                            (PANEL().r() as f32 + v) as u8,
                            (PANEL().g() as f32 + v) as u8,
                            (PANEL().b() as f32 + v) as u8,
                        ));
                    }
                }
                ctx.load_texture("ornament", egui::ColorImage::new([w, h], pixels), egui::TextureOptions::LINEAR)
            })
            .id()
    }

    fn paint_ornament(&mut self, ui: &Ui, rect: Rect, top_limit: f32) {
        let tex = self.ornament(ui.ctx());
        let area = Rect::from_min_size(rect.left_bottom() - vec2(0.0, 340.0), vec2(rect.width().min(250.0), 340.0));
        // In short windows the ornament is cut off rather than running behind the controls.
        let clip = Rect::from_min_max(pos2(rect.left(), rect.top().max(area.top()).max(top_limit)), rect.max);
        ui.painter_at(clip).image(tex, area, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }

    /// The opening screen: just what can be done first, in the middle of the window.
    fn start_screen(&mut self, ui: &mut Ui) {
        egui::CentralPanel::default().frame(Frame::new().fill(theme::WORKSPACE())).show(ui, |ui| {
            let whole = ui.max_rect();
            let width = 460.0_f32.min(whole.width() - 32.0);
            let recent = self.recent.clone();
            let cards = |n: usize| if n == 0 { 0.0 } else { 34.0 + n.div_ceil(3) as f32 * 120.0 };
            let height = 340.0 + cards(recent.len()) + cards(crate::projtemplates::templates().len().min(6));
            let top = (whole.center().y - height / 2.0).max(whole.top() + 16.0);
            let column =
                Rect::from_min_max(pos2(whole.center().x - width / 2.0, top), pos2(whole.center().x + width / 2.0, whole.bottom()));
            let mut body = ui.new_child(egui::UiBuilder::new().max_rect(column));
            let ui = &mut body;
            let (logo, _) = ui.allocate_exact_size(vec2(width, 92.0), Sense::hover());
            // The logo on a cream ground in the light look, on slate in the dark one.
            if self.start_logo.as_ref().is_some_and(|(light, _)| *light != theme::light()) {
                self.start_logo = None;
            }
            let (_, picture) = self.start_logo.get_or_insert_with(|| {
                // Made small here, as its fine lines would shimmer if the screen did it.
                let full = if theme::light() {
                    image::load_from_memory(include_bytes!("../../release/burin-light.png"))
                        .expect("the light logo is part of the program")
                        .into_rgba8()
                } else {
                    let icon = crate::icon();
                    image::RgbaImage::from_raw(icon.width, icon.height, icon.rgba).expect("the icon has its full size")
                };
                let small = image::imageops::resize(&full, 184, 184, image::imageops::FilterType::Lanczos3);
                let colours = egui::ColorImage::from_rgba_unmultiplied([184, 184], small.as_raw());
                (theme::light(), ui.ctx().load_texture("burin-logo", colours, egui::TextureOptions::LINEAR))
            });
            let picture = picture.id();
            let p = ui.painter();
            let name = p.layout_no_wrap("Burin".to_string(), FontId::proportional(64.0), TEXT());
            let left = logo.center().x - (92.0 + 18.0 + name.size().x) / 2.0;
            let square = Rect::from_min_size(pos2(left, logo.top()), vec2(92.0, 92.0));
            p.image(picture, square, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            p.galley(pos2(square.right() + 18.0, logo.center().y - name.size().y / 2.0), name, TEXT());
            let (line, _) = ui.allocate_exact_size(vec2(width, 22.0), Sense::hover());
            ui.painter().text(
                line.center(),
                Align2::CENTER_CENTER,
                crate::i18n::tr("Design it, then carve it"),
                FontId::proportional(14.0),
                theme::MUTED(),
            );
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(tf!("Version {}", env!("CARGO_PKG_VERSION"))).size(12.0).color(theme::MUTED()));
            });
            self.update_notice(ui, width);
            ui.add_space(22.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let tile = (width - 12.0) / 2.0;
                if start_tile(ui, Icon::New, crate::i18n::tr("Start a new project"), tile) {
                    self.leave_for(Leave::New);
                }
                if start_tile(ui, Icon::Folder, crate::i18n::tr("Open a project"), tile) {
                    self.leave_for(Leave::Open);
                }
            });
            ui.add_space(24.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            if !recent.is_empty() {
                bold_sized(ui, crate::i18n::tr("Recently opened files"), 12.5, theme::MUTED());
                // Each as a card with a small drawing of it, three to a row.
                let card_w = (width - 2.0 * 10.0) / 3.0;
                for row in recent.chunks(3) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        for path in row {
                            if self.recent_card(ui, path, card_w) {
                                if let Err(e) = self.open_path(path.clone()) {
                                    self.message = Some(e);
                                }
                            }
                        }
                    });
                }
                ui.add_space(10.0);
            }
            if let Some(template) = self.template_cards(ui, width) {
                self.start_from(template);
            }
            // The sample, or one of the models to start from, drawn and with their toolpaths, two to a line.
            bold_sized(ui, crate::i18n::tr("Start from a model"), 12.5, theme::MUTED());
            let half = (width - 8.0) / 2.0;
            let mut choice: Option<Option<crate::starters::Starter>> = None;
            let models: Vec<(Option<crate::starters::Starter>, Icon, &str)> =
                std::iter::once((None, Icon::Sample, crate::i18n::tr("Open the sample project")))
                    .chain(
                        crate::starters::Starter::ALL
                            .into_iter()
                            .zip([Icon::Text, Icon::Circle, Icon::Nest])
                            .map(|(s, i)| (Some(s), i, s.name())),
                    )
                    .collect();
            for pair in models.chunks(2) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    for (which, icon, name) in pair {
                        ui.allocate_ui(vec2(half, 22.0), |ui| {
                            if self.start_link(ui, *icon, name) {
                                choice = Some(*which);
                            }
                        });
                    }
                });
            }
            match choice {
                Some(None) => self.load_sample(),
                Some(Some(which)) => self.load_starter(which),
                None => {}
            }
        });
    }

    /// A recent project on the start screen: its drawing on a small sheet, and its name.
    pub(crate) fn recent_card(&mut self, ui: &mut Ui, path: &std::path::Path, width: f32) -> bool {
        let thumb = self.thumbs.entry(path.to_path_buf()).or_insert_with(|| crate::thumbs::read(path)).clone();
        let name = path.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let (rect, resp) = ui.allocate_exact_size(vec2(width, 112.0), Sense::click());
        ui.painter().rect(
            rect,
            8.0,
            if resp.hovered() { theme::BUTTON() } else { CARD() },
            Stroke::new(1.0, if resp.hovered() { theme::HUE_ORANGE() } else { LINE() }),
            StrokeKind::Inside,
        );
        let room = Rect::from_min_max(rect.min + vec2(8.0, 8.0), pos2(rect.right() - 8.0, rect.bottom() - 26.0));
        // Shapes off the sheet are drawn too, but never past the card.
        let p = ui.painter().with_clip_rect(room);
        match &thumb {
            Some(t) => {
                // The sheet, as wide as the job, in the room left.
                let (sw, sh) = if t.aspect >= room.width() / room.height() {
                    (room.width(), room.width() / t.aspect)
                } else {
                    (room.height() * t.aspect, room.height())
                };
                let sheet = Rect::from_center_size(room.center(), vec2(sw, sh));
                p.rect_filled(sheet, 3.0, theme::SHEET);
                let side = sw.max(sh);
                let at = |q: &[f32; 2]| pos2(sheet.left() + q[0] * side, sheet.bottom() - q[1] * side);
                for line in &t.lines {
                    p.add(egui::Shape::line(line.iter().map(at).collect(), Stroke::new(1.0, theme::SHEET_INK)));
                }
            }
            None => icons::paint(&p, Rect::from_center_size(room.center(), vec2(30.0, 30.0)), Icon::Doc, true),
        }
        // One line, cut short with an ellipsis when the name is long.
        let fits = |t: &str| ui.painter().layout_no_wrap(t.to_string(), FontId::proportional(12.0), TEXT()).size().x <= width - 16.0;
        let mut shown = name.clone();
        if !fits(&shown) {
            let mut kept: Vec<char> = name.chars().collect();
            while kept.len() > 1 {
                kept.pop();
                shown = format!("{}…", kept.iter().collect::<String>().trim_end());
                if fits(&shown) {
                    break;
                }
            }
        }
        ui.painter().text(pos2(rect.left() + 8.0, rect.bottom() - 13.0), Align2::LEFT_CENTER, shown, FontId::proportional(12.0), TEXT());
        label_widget(&resp, &name);
        resp.on_hover_text(path.display().to_string()).clicked()
    }

    pub(crate) fn start_link(&mut self, ui: &mut Ui, icon: Icon, label: &str) -> bool {
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(rect, 6.0, CARD());
        }
        icons::paint(ui.painter(), Rect::from_center_size(rect.left_center() + vec2(14.0, 0.0), vec2(20.0, 20.0)), icon, true);
        ui.painter().text(rect.left_center() + vec2(32.0, 0.0), Align2::LEFT_CENTER, label, FontId::proportional(13.0), TEXT());
        label_widget(&resp, label);
        resp.clicked()
    }

    // ----- Left panel -----

    /// Goes to the workspace that what was just opened belongs to: a toolpath's form, the
    /// preview or the material to Machining; a drawing form or the job's setup to Design.
    fn follow_persona(&mut self) {
        let right = match self.right {
            RightMode::List => 0,
            RightMode::Op { .. } => 1,
            RightMode::Preview => 2,
            RightMode::Material(_) => 3,
            RightMode::Save => 4,
            RightMode::Machines => 5,
        };
        let left = match self.left {
            LeftForm::Job { .. } => 2,
            LeftForm::Draw(_) | LeftForm::Xform(_) | LeftForm::Shape(_) | LeftForm::Trace(_) | LeftForm::Relief(_) => 1,
            _ => 0,
        };
        let (was_right, was_left) = (self.persona_seen.0, self.persona_seen.1);
        self.persona_seen = (right, left);
        if self.persona == Persona::Both {
            return;
        }
        if right != was_right && right != 0 {
            self.set_persona(Persona::Machining);
        } else if left != was_left && left != 0 {
            self.set_persona(Persona::Design);
        }
    }

    /// Shows one workspace and puts the other's panels away.
    pub fn set_persona(&mut self, persona: Persona) {
        if self.persona != persona {
            self.view2d.auto_fit = true;
        }
        self.persona = persona;
        match persona {
            Persona::Design => self.left_open = true,
            Persona::Machining => self.right_open = true,
            Persona::Both => {}
        }
    }

    /// The two workspace buttons, at the far left as in Affinity.
    fn persona_switch(&mut self, ui: &mut Ui) {
        let both = [
            (Persona::Design, Icon::Curve, crate::i18n::tr("Design"), crate::i18n::tr("Draw and model: shapes, text, 3D")),
            (Persona::Machining, Icon::TpPocket, crate::i18n::tr("Machining"), crate::i18n::tr("Toolpaths, preview and machine files")),
        ];
        let (outer, _) = ui.allocate_exact_size(vec2(0.0, 26.0), Sense::hover());
        let mut x = outer.left();
        let mut rects = Vec::new();
        for (_, _, label, _) in both {
            let w = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(12.5), TEXT()).size().x + 34.0;
            rects.push(Rect::from_min_size(pos2(x, outer.top()), vec2(w, 26.0)));
            x += w;
        }
        let whole = Rect::from_min_max(rects[0].min, rects[rects.len() - 1].max);
        ui.allocate_rect(whole, Sense::hover());
        ui.painter().rect(whole, 7.0, CARD(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
        for ((persona, icon, label, tip), r) in both.into_iter().zip(rects) {
            let resp = ui.interact(r, ui.scope_id().with(("persona", label)), Sense::click()).on_hover_text(tip);
            let on = self.persona == persona;
            // Each workspace in its own colour: drawing in the logo's orange, machining in the gold of its top.
            let hue = if persona == Persona::Machining { theme::HUE_AMBER() } else { theme::HUE_ORANGE() };
            if on {
                ui.painter().rect_filled(r.shrink(2.0), 5.0, theme::hue_soft(hue));
                ui.painter().rect_stroke(r.shrink(2.0), 5.0, Stroke::new(1.0, hue.gamma_multiply(0.6)), StrokeKind::Inside);
            } else if resp.hovered() {
                ui.painter().rect_filled(r.shrink(2.0), 5.0, LINE());
            }
            icons::set_tint(Some(hue));
            icons::paint(ui.painter(), Rect::from_center_size(pos2(r.left() + 15.0, r.center().y), vec2(18.0, 18.0)), icon, true);
            icons::set_tint(None);
            ui.painter().text(
                pos2(r.left() + 27.0, r.center().y),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(12.5),
                if on && !theme::light() { Color32::WHITE } else { TEXT() },
            );
            label_widget(&resp, label);
            if resp.clicked() {
                self.set_persona(persona);
            }
        }
    }

    /// The sections of the left panel as a strip of icons along the window's edge, as drawing
    /// programs such as Affinity keep theirs, rather than tabs under the panel. Clicking the open
    /// one folds the panel away; any other opens it there. Burin's own.
    fn section_rail(&mut self, ui: &mut Ui) {
        if self.persona == Persona::Machining {
            self.machining_rail(ui);
            return;
        }
        egui::Panel::left("rail").exact_size(RAIL_W).resizable(false).frame(Frame::new().fill(CHROME())).show(ui, |ui| {
            let whole = ui.max_rect();
            let specs = [
                (LeftTab::Drawing, Icon::Curve, crate::i18n::tr("Draw"), theme::HUE_ORANGE()),
                (LeftTab::Modeling, Icon::Dome, crate::i18n::tr("3D Model"), theme::HUE_AMBER()),
                (LeftTab::Clipart, Icon::ImportModel, crate::i18n::tr("Library"), theme::HUE_VIOLET()),
                (LeftTab::Layers, Icon::Layer, crate::i18n::tr("Layers"), theme::HUE_BLUE()),
            ];
            let mut y = whole.top() + 8.0;
            for (tab, icon, label, hue) in specs {
                let r = Rect::from_min_size(pos2(whole.left() + 4.0, y), vec2(RAIL_W - 8.0, RAIL_W - 8.0));
                let resp = ui.interact(r, ui.make_persistent_id(("rail", label)), Sense::click());
                let active = self.left_open && self.left_tab == tab;
                if active {
                    ui.painter().rect_filled(r, 8.0, theme::hue_soft(hue));
                    ui.painter().line_segment(
                        [pos2(whole.left() + 1.0, r.top() + 6.0), pos2(whole.left() + 1.0, r.bottom() - 6.0)],
                        Stroke::new(3.0, hue),
                    );
                } else if resp.hovered() {
                    ui.painter().rect_filled(r, 8.0, theme::BUTTON());
                }
                crate::icons::set_tint(Some(hue));
                crate::icons::paint(ui.painter(), r.shrink(7.0), icon, true);
                crate::icons::set_tint(None);
                label_widget(&resp, label);
                let resp = resp.on_hover_text(label);
                if resp.clicked() {
                    if active {
                        self.left_open = false;
                    } else {
                        self.left_open = true;
                        self.left_tab = tab;
                        self.close_left_form();
                    }
                }
                y += RAIL_W - 4.0;
            }
        });
    }

    /// The same strip in Machining, for the toolpath panel that sits on the left there: the list,
    /// the preview and saving machine files.
    fn machining_rail(&mut self, ui: &mut Ui) {
        egui::Panel::left("rail").exact_size(RAIL_W).resizable(false).frame(Frame::new().fill(CHROME())).show(ui, |ui| {
            let whole = ui.max_rect();
            let specs = [
                (0, Icon::TpPocket, crate::i18n::tr("Toolpath list"), theme::HUE_AMBER()),
                (1, Icon::Preview, crate::i18n::tr("Toolpath preview"), theme::HUE_BLUE()),
                (2, Icon::SaveTp, crate::i18n::tr("Machine files"), theme::HUE_GREEN()),
                (3, Icon::Machine, crate::i18n::tr("CNC machines"), theme::HUE_VIOLET()),
            ];
            let showing = match self.right {
                RightMode::Preview => 1,
                RightMode::Save => 2,
                RightMode::Machines => 3,
                _ => 0,
            };
            let mut y = whole.top() + 8.0;
            for (which, icon, label, hue) in specs {
                let r = Rect::from_min_size(pos2(whole.left() + 4.0, y), vec2(RAIL_W - 8.0, RAIL_W - 8.0));
                let resp = ui.interact(r, ui.make_persistent_id(("rail-machining", label)), Sense::click());
                let active = self.right_open && showing == which;
                if active {
                    ui.painter().rect_filled(r, 8.0, theme::hue_soft(hue));
                    ui.painter().line_segment(
                        [pos2(whole.left() + 1.0, r.top() + 6.0), pos2(whole.left() + 1.0, r.bottom() - 6.0)],
                        Stroke::new(3.0, hue),
                    );
                } else if resp.hovered() {
                    ui.painter().rect_filled(r, 8.0, theme::BUTTON());
                }
                crate::icons::set_tint(Some(hue));
                crate::icons::paint(ui.painter(), r.shrink(7.0), icon, true);
                crate::icons::set_tint(None);
                label_widget(&resp, label);
                let resp = resp.on_hover_text(label);
                if resp.clicked() {
                    if active {
                        self.right_open = false;
                    } else {
                        self.right_open = true;
                        match which {
                            1 => {
                                self.right = RightMode::Preview;
                                self.view3d = true;
                            }
                            2 => self.right = RightMode::Save,
                            3 => self.right = RightMode::Machines,
                            // Back to the list, unless a form is half filled in.
                            _ if !matches!(self.right, RightMode::Op { .. } | RightMode::Material(_)) => self.right = RightMode::List,
                            _ => {}
                        }
                    }
                }
                y += RAIL_W - 4.0;
            }
        });
    }

    fn left_panel(&mut self, ui: &mut Ui) {
        self.section_rail(ui);
        if self.persona == Persona::Machining {
            return;
        }
        if !self.left_open {
            return;
        }
        let job_open = matches!(self.left, LeftForm::Job { .. });
        egui::Panel::left("left").exact_size(SIDE_W).resizable(false).frame(Frame::new().fill(PANEL())).show(ui, |ui| {
            let whole = ui.max_rect();
            if job_open {
                self.paint_ornament(ui, whole, whole.top() + 660.0);
                let inner = whole.shrink2(vec2(10.0, 8.0));
                let mut body = ui.new_child(egui::UiBuilder::new().max_rect(inner));
                self.job_setup(&mut body);
                return;
            }
            let header = Rect::from_min_size(whole.min, vec2(whole.width(), 22.0));
            let body = Rect::from_min_max(pos2(whole.left(), header.bottom()), whole.max);
            let title = match self.left_tab {
                LeftTab::Drawing => crate::i18n::tr("Draw"),
                LeftTab::Modeling => crate::i18n::tr("3D Model"),
                LeftTab::Clipart => crate::i18n::tr("Library"),
                LeftTab::Layers => crate::i18n::tr("Layers"),
            };
            self.panel_header(ui, header, title, true);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body.shrink2(vec2(10.0, 6.0))));
            egui::ScrollArea::vertical().auto_shrink(false).show(&mut child, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                let form_open = matches!(
                    self.left,
                    LeftForm::Draw(_) | LeftForm::Xform(_) | LeftForm::Shape(_) | LeftForm::Trace(_) | LeftForm::Relief(_)
                );
                if form_open {
                    self.left_form(ui);
                } else if self.tool == Tool2::Measure && self.drawing_here() && self.left_tab == LeftTab::Drawing {
                    self.measure_panel(ui);
                } else if self.tool == Tool2::Pencil && self.drawing_here() && self.left_tab == LeftTab::Drawing {
                    self.pencil_panel(ui);
                } else if self.tool == Tool2::Nodes && self.drawing_here() && self.left_tab == LeftTab::Drawing {
                    self.nodes_panel(ui);
                } else {
                    match self.left_tab {
                        LeftTab::Drawing => self.drawing_tab(ui),
                        LeftTab::Modeling => self.modeling_tab(ui),
                        LeftTab::Clipart => self.clipart_tab(ui),
                        LeftTab::Layers => self.layers_tab(ui),
                    }
                }
            });
            crate::icons::set_tint(None);
        });
    }

    fn collapsed_strip(&mut self, ui: &mut Ui, left: bool) {
        let panel = if left { egui::Panel::left("left_strip") } else { egui::Panel::right("right_strip") };
        let label = if left { crate::i18n::tr("Draw") } else { crate::i18n::tr("Toolpaths") };
        panel.exact_size(22.0).resizable(false).frame(Frame::new().fill(CHROME())).show(ui, |ui| {
            let r = ui.max_rect();
            let tab = Rect::from_min_size(r.min + vec2(1.0, 6.0), vec2(20.0, 70.0));
            let resp = ui.interact(tab, ui.scope_id().with("open"), Sense::click());
            ui.painter().rect(tab, 4.0, CARD(), Stroke::NONE, StrokeKind::Inside);
            let galley = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(12.0), TEXT());
            let at = tab.left_top() + vec2(16.0, 6.0);
            ui.painter().add(egui::epaint::TextShape::new(at, galley, TEXT()).with_angle(std::f32::consts::FRAC_PI_2));
            label_widget(&resp, label);
            if resp.clicked() {
                if left {
                    self.left_open = true;
                } else {
                    self.right_open = true;
                }
                self.view2d.auto_fit = true;
            }
        });
    }

    fn panel_header(&mut self, ui: &mut Ui, rect: Rect, title: &str, left: bool) {
        ui.painter().text(rect.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, title, FontId::proportional(12.5), TEXT());
        let b = Rect::from_center_size(pos2(rect.right() - 26.0, rect.center().y), vec2(16.0, 16.0));
        let name = if left {
            crate::i18n::tr("Hide left panel")
        } else if self.persona == Persona::Machining {
            crate::i18n::tr("Hide the toolpath panel")
        } else {
            crate::i18n::tr("Hide right panel")
        };
        let resp = ui.interact(b, ui.scope_id().with(name), Sense::click()).on_hover_text(name);
        icons::paint(ui.painter(), b, Icon::Collapse, true);
        icons::paint(ui.painter(), Rect::from_center_size(pos2(rect.right() - 9.0, rect.center().y), vec2(12.0, 12.0)), Icon::Pin, true);
        label_widget(&resp, name);
        if resp.clicked() {
            if left {
                self.left_open = false;
            } else {
                self.right_open = false;
            }
            self.view2d.auto_fit = true;
        }
    }

    pub fn open_job_setup(&mut self) {
        // Already open: keep the state it started from, so Cancel still goes all the way back.
        if !matches!(self.left, LeftForm::Job { .. }) {
            self.left = LeftForm::Job { backup: Some(Box::new(self.doc.clone())), first: false };
            // The form changes the job as it is typed: a step undone before can't be redone over
            // it, or Redo would bring back the old job and lose what was typed.
            self.redo.clear();
        }
        self.left_open = true;
        self.view2d.auto_fit = true;
        self.view3d = false;
    }

    fn job_setup(&mut self, ui: &mut Ui) {
        let before = serde_json::to_string(&self.doc.job).ok();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.job_setup_body(ui));
        // The form changes the job as it is typed: a step undone before can't be redone over it,
        // or Redo would bring back the old job and lose what was typed.
        if serde_json::to_string(&self.doc.job).ok() != before {
            self.redo.clear();
        }
    }

    fn job_setup_body(&mut self, ui: &mut Ui) {
        // Burin's own layout: the board drawn large, with its sizes along its edges and the zero
        // picked on it, then a few rows of pills and boxes, the rarer settings last.
        Frame::new().fill(PANEL()).corner_radius(6).inner_margin(Margin::same(6)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
                icons::paint(ui.painter(), r, Icon::JobSetup, true);
                bold_sized(ui, crate::i18n::tr("Stock & origin"), 15.0, TEXT());
            });
            let unit = self.doc.job.unit();
            let mut size_changed = false;
            self.stock_picture(ui);
            // Size, in one row, with the units beside it.
            icon_caps(ui, Icon::Measure, crate::i18n::tr("Size"));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (k, caption) in [(0, crate::i18n::tr("width")), (1, crate::i18n::tr("depth")), (2, crate::i18n::tr("thickness"))] {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        let value = match k {
                            0 => &mut self.doc.job.width,
                            1 => &mut self.doc.job.height,
                            _ => &mut self.doc.job.thickness,
                        };
                        // A size of nothing or less isn't taken: the box keeps its last good value.
                        let before = *value;
                        if number(ui, value, 50.0) {
                            if *value > 0.0 && value.is_finite() {
                                size_changed = true;
                            } else {
                                *value = before;
                            }
                        }
                        ui.label(RichText::new(caption).size(10.5).color(MUTED()));
                    });
                    if k < 2 {
                        ui.label(RichText::new("×").color(MUTED()));
                    }
                }
            });
            size_changed |= self.sheet_sizes(ui);
            // What the board lies on stays in sight: it decides when a cut too deep is warned about.
            if labelled(ui, crate::i18n::tr("Sacrificial board"), 0.0, &mut self.doc.job.spoil_board, 44.0, unit) {
                self.doc.job.spoil_board = self.doc.job.spoil_board.max(0.0);
            }
            ui.label(RichText::new(crate::i18n::tr("Cutting into it brings no warning; going past it does.")).size(11.0).color(MUTED()));
            ui.horizontal(|ui| {
                icon_caps(ui, Icon::Grid, crate::i18n::tr("Units"));
                ui.add_space(8.0);
                let inches = self.doc.job.units == Units::Inches;
                match pills(ui, &["mm", crate::i18n::tr("inches")], if inches { 1 } else { 0 }) {
                    Some(0) if inches => {
                        self.doc.set_units(Units::Mm);
                        size_changed = true;
                    }
                    Some(1) if !inches => {
                        self.doc.set_units(Units::Inches);
                        size_changed = true;
                    }
                    _ => {}
                }
            });
            ui.horizontal(|ui| {
                icon_caps(ui, Icon::SideTop, crate::i18n::tr("Faces"));
                ui.add_space(8.0);
                if let Some(k) = pictured_pills(
                    ui,
                    &[(Some(Pic::OneFace), crate::i18n::tr("One face")), (Some(Pic::TwoFaces), crate::i18n::tr("Two faces"))],
                    usize::from(self.doc.job.two_sided),
                ) {
                    self.doc.job.two_sided = k == 1;
                }
            });
            if self.doc.job.two_sided {
                ui.horizontal(|ui| {
                    icon_caps(
                        ui,
                        if self.doc.job.flip_around_y { Icon::FlipAroundY } else { Icon::FlipAroundX },
                        crate::i18n::tr("Turned"),
                    );
                    ui.add_space(8.0);
                    let around_y = self.doc.job.flip_around_y;
                    if let Some(k) = pictured_pills(
                        ui,
                        &[
                            (Some(Pic::FlipLeftRight), crate::i18n::tr("left to right")),
                            (Some(Pic::FlipTopBottom), crate::i18n::tr("top to bottom")),
                        ],
                        if around_y { 0 } else { 1 },
                    ) {
                        if (k == 0) != around_y {
                            self.change_flip_direction();
                        }
                    }
                });
            }
            // The rarer settings, folded away at first.
            egui::CollapsingHeader::new(RichText::new(crate::i18n::tr("More settings")).size(12.0).color(MUTED()))
                .id_salt("stock-more")
                .default_open(false)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    ui.checkbox(&mut self.doc.job.use_offset, crate::i18n::tr("Move the origin by"));
                    ui.add_enabled_ui(self.doc.job.use_offset, |ui| {
                        ui.horizontal(|ui| {
                            labelled(ui, "X", 14.0, &mut self.doc.job.offset[0], 46.0, "");
                            labelled(ui, "Y", 14.0, &mut self.doc.job.offset[1], 46.0, "");
                        });
                    });
                    ui.horizontal(|ui| {
                        ui.label(crate::i18n::tr("3D detail"));
                        let before = self.doc.job.resolution;
                        egui::ComboBox::from_id_salt("res").selected_text(tr(RESOLUTIONS[before.min(3)].0)).width(150.0).show_ui(
                            ui,
                            |ui| {
                                for (i, r) in RESOLUTIONS.iter().enumerate() {
                                    ui.selectable_value(&mut self.doc.job.resolution, i, tr(r.0));
                                }
                            },
                        );
                        if self.doc.job.resolution != before {
                            self.model_dirty = true;
                        }
                    });
                    ui.label(RichText::new(tr(RESOLUTIONS[self.doc.job.resolution.min(3)].1)).size(11.0).color(MUTED()));
                    ui.horizontal(|ui| {
                        ui.label(crate::i18n::tr("Looks like"));
                        self.look_choice(ui, false);
                    });
                    self.look_width(ui, false);
                });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if wide(ui, crate::i18n::tr("Cancel"), 74.0).clicked() {
                    self.cancel_job();
                }
                ui.add_space((ui.available_width() - 76.0).max(0.0));
                if primary(ui, "OK", 74.0).clicked() {
                    self.confirm_job();
                }
            });
            if size_changed {
                self.view2d.auto_fit = true;
                self.view2d.rect = Rect::NOTHING;
                self.carve.sim = None;
                self.model_dirty = true;
            }
        });
    }

    /// The board drawn large in the logo's colours, its sizes written along its edges. The zero
    /// on the sheet is picked by clicking a corner or the middle of its top, and the height zero
    /// by clicking the top or the foot of its front edge.
    fn stock_picture(&mut self, ui: &mut Ui) {
        let w = ui.available_width();
        let job = &self.doc.job;
        // The board in proportion, a thin one drawn thin (but never thinner than the two height
        // spots need): its depth goes back at an angle, shortened, as on a drawing of a part.
        let big = job.width.max(job.height).max(crate::geom::SAME);
        let (a, b) = ((job.width / big) as f32, (job.height / big) as f32);
        let (dx, dy) = (0.7 * 40f32.to_radians().cos(), -0.7 * 40f32.to_radians().sin());
        let (left, right, top, bottom) = (30.0, 74.0, 16.0, 38.0);
        let s = (w - left - right) / (a + b * dx);
        // A picture too narrow for its margins would ask for more than 0.3: it gets 0.3.
        let t = ((job.thickness / big) as f32).clamp((12.0 / s.max(1e-3)).min(0.3), 0.3);
        let raw = |x: f32, y: f32, z: f32| vec2(x + y * dx, y * dy - z);
        let tall = (b * -dy + t) * s;
        let (area, _) = ui.allocate_exact_size(vec2(w, tall + top + bottom), Sense::hover());
        let p = ui.painter_at(area);
        p.rect_filled(area, 8.0, theme::CARD());
        let offset = pos2(area.left() + left, area.top() + top + b * -dy * s + t * s);
        let at = |x: f32, y: f32, z: f32| offset + raw(x, y, z) * s;
        let edge = Stroke::new(1.0, Color32::from_rgb(90, 28, 0));
        let face = |pts: [egui::Pos2; 4], fill: Color32| {
            p.add(Shape::convex_polygon(pts.to_vec(), fill, edge));
        };
        face([at(0.0, 0.0, 0.0), at(a, 0.0, 0.0), at(a, 0.0, t), at(0.0, 0.0, t)], Color32::from_rgb(255, 122, 0));
        face([at(a, 0.0, 0.0), at(a, b, 0.0), at(a, b, t), at(a, 0.0, t)], Color32::from_rgb(224, 74, 0));
        face([at(0.0, 0.0, t), at(a, 0.0, t), at(a, b, t), at(0.0, b, t)], Color32::from_rgb(255, 180, 0));
        let unit = job.unit();
        let size = |v: f64| format!("{} {unit}", crate::toolpath::trim(v));
        let caption = |pos: egui::Pos2, text: String, align: Align2| {
            p.text(pos, align, text, FontId::proportional(11.5), TEXT());
        };
        // Width under the front, depth beside the receding right side, thickness right of the
        // front right edge.
        caption(at(a / 2.0, 0.0, 0.0) + vec2(0.0, 3.0), size(job.width), Align2::CENTER_TOP);
        let x_label = area.right() - right + 8.0;
        for (edge_mid, y, text) in [
            (at(a, b * 0.5, t), at(a, b * 0.75, t).y - 6.0, size(job.height)),
            (at(a + b * dx * 0.5, b * 0.5, t * 0.5) - vec2(b * dx * 0.5 * s, 0.0), at(a, b * 0.15, 0.0).y + 6.0, size(job.thickness)),
        ] {
            let label_at = pos2(x_label, y);
            p.line_segment([edge_mid, label_at - vec2(3.0, 0.0)], Stroke::new(1.0, MUTED()));
            caption(label_at, text, Align2::LEFT_CENTER);
        }
        let (edge_top, edge_foot) = (at(0.0, 0.0, t), at(0.0, 0.0, 0.0));
        // The height zero: level with the top or the foot of the front edge, just left of it.
        let z_on_bed = job.z_on_bed;
        let rail = edge_top.x - 16.0;
        p.line_segment([pos2(rail, edge_top.y), pos2(rail, edge_foot.y)], Stroke::new(1.0, MUTED()));
        for (spot, on_bed, name) in [(edge_top, false, "Z zero on the material surface"), (edge_foot, true, "Z zero on the machine bed")] {
            let dot = pos2(rail, spot.y);
            p.line_segment([dot, spot], Stroke::new(1.0, MUTED()));
            let resp = ui.interact(Rect::from_center_size(dot, vec2(16.0, 16.0)), ui.scope_id().with(name), Sense::click());
            let chosen = z_on_bed == on_bed;
            p.circle(
                dot,
                if chosen { 5.0 } else { 4.0 },
                if chosen { ACCENT } else { INPUT() },
                Stroke::new(1.0, if resp.hovered() { TEXT() } else { MUTED() }),
            );
            label_widget(&resp, crate::i18n::tr(name));
            if resp.on_hover_text(crate::i18n::tr(name)).clicked() {
                self.doc.job.z_on_bed = on_bed;
            }
        }
        // The zero on the sheet: four corners and the middle of the top.
        let datum = self.doc.job.datum;
        for (u, v, d) in [
            (0.0, 0.0, Datum::BottomLeft),
            (1.0, 0.0, Datum::BottomRight),
            (0.0, 1.0, Datum::TopLeft),
            (1.0, 1.0, Datum::TopRight),
            (0.5, 0.5, Datum::Centre),
        ] {
            let spot = at(u * a, v * b, t);
            let resp = ui.interact(
                Rect::from_center_size(spot, vec2(18.0, 18.0)),
                ui.scope_id().with(("datum", format!("{d:?}"))),
                Sense::click(),
            );
            if datum == d {
                p.circle_filled(spot, 7.0, theme::ON_ACCENT);
                p.circle_stroke(spot, 7.0, Stroke::new(2.0, Color32::WHITE));
                p.circle_filled(spot, 3.0, Color32::WHITE);
            } else {
                p.circle(spot, 4.5, Color32::from_white_alpha(if resp.hovered() { 230 } else { 150 }), Stroke::new(1.0, theme::ON_ACCENT));
            }
            label_widget(&resp, &format!("Datum {d:?}"));
            if resp.on_hover_text(crate::i18n::tr("Put the origin here")).clicked() {
                self.doc.job.datum = d;
            }
        }
        let where_ = match self.doc.job.datum {
            Datum::BottomLeft => crate::i18n::tr("front left"),
            Datum::BottomRight => crate::i18n::tr("front right"),
            Datum::TopLeft => crate::i18n::tr("back left"),
            Datum::TopRight => crate::i18n::tr("back right"),
            Datum::Centre => crate::i18n::tr("middle"),
            Datum::Left => crate::i18n::tr("middle of the left side"),
            Datum::Right => crate::i18n::tr("middle of the right side"),
            Datum::Top => crate::i18n::tr("middle of the back"),
            Datum::Bottom => crate::i18n::tr("middle of the front"),
        };
        let height = if self.doc.job.z_on_bed { crate::i18n::tr("on the bed") } else { crate::i18n::tr("on top") };
        p.text(
            area.left_bottom() + vec2(8.0, -6.0),
            Align2::LEFT_BOTTOM,
            crate::i18n::tr("Origin: {where}, Z {height}").replace("{where}", where_).replace("{height}", height),
            FontId::proportional(11.0),
            MUTED(),
        );
    }

    pub fn confirm_job(&mut self) {
        let j = &mut self.doc.job;
        j.width = j.width.max(0.01);
        j.height = j.height.max(0.01);
        j.thickness = j.thickness.max(0.001);
        // A new job's material is kept for the next new job (its 3D detail only below the
        // highest).
        if matches!(self.left, LeftForm::Job { first: true, .. }) {
            remember_new_job(&self.doc.job);
        }
        // Editing an existing job is one step of undo, and what it affects gets pointed out.
        if let LeftForm::Job { backup: Some(before), .. } = &self.left {
            let (old, new) = (&before.job, &self.doc.job);
            if serde_json::to_string(old).ok() != serde_json::to_string(new).ok() {
                let (w, h) = (new.width, new.height);
                let outside = crate::geom::bbox(self.doc.vectors.iter().flat_map(|v| v.paths.iter())).is_some_and(|(lo, hi)| {
                    lo[0] < -1e-6 || lo[1] < -1e-6 || hi[0] > w + crate::geom::NEAR || hi[1] > h + crate::geom::NEAR
                });

                self.status = if outside {
                    crate::i18n::tr("Job changed: some shapes are now outside the job.").into()
                } else {
                    crate::i18n::tr("Job changed.").into()
                };
                // The form open was just found to be this one, with its backup.
                let LeftForm::Job { backup: Some(mut before), .. } = std::mem::replace(&mut self.left, LeftForm::None) else {
                    unreachable!()
                };
                self.material_accepted(&before);
                self.undo.keep(&mut before);
                self.redo.clear();
                self.dirty = true;
            }
        }
        self.left = LeftForm::None;
        self.view2d.auto_fit = true;
        self.view2d.rect = Rect::NOTHING;
        self.model_dirty = true;
        self.carve.sim = None;
        self.bump_surface();
    }

    pub fn cancel_job(&mut self) {
        match std::mem::replace(&mut self.left, LeftForm::None) {
            LeftForm::Job { backup: Some(doc), .. } => {
                self.doc = *doc;
                self.view2d.auto_fit = true;
                self.view2d.rect = Rect::NOTHING;
                self.model_dirty = true;
                self.carve.sim = None;
            }
            LeftForm::Job { first: true, .. } => self.screen = Screen::Start,
            other => self.left = other,
        }
    }

    /// Opens the tool the one selected shape was drawn with (or looks drawn with), to change it.
    /// False when it is not a shape a tool can change.
    pub(crate) fn edit_selected_shape(&mut self) -> bool {
        if let Some(id) = self.chosen_curve_text() {
            self.open_curve_text(id);
            return true;
        }
        let Some(kind) = self.selected_shape_tool() else { return false };
        self.start_draw(kind);
        true
    }

    /// The tool that can change the one selected shape, if there is one.
    pub(crate) fn selected_shape_tool(&self) -> Option<DrawKind> {
        let [only] = self.selected.as_slice() else { return None };
        let v = self.doc.vectors.iter().find(|v| v.id == *only)?;
        let mut kinds = DrawForm::kind_of(&v.prim).into_iter().chain([DrawKind::Circle, DrawKind::Ellipse, DrawKind::Rect]);
        kinds.find(|k| DrawForm::new(*k, &self.doc.job).load_shape(v))
    }

    pub(crate) fn start_draw(&mut self, kind: DrawKind) {
        self.tool = Tool2::Select;
        let mut form = DrawForm::new(kind, &self.doc.job);
        form.use_dia = self.circle_use_dia;
        if let Some(last) = self.draw_memory.iter().find(|m| m.kind == kind) {
            form.take_settings(&last.clone());
        }
        // With one shape of this kind selected, the tool edits it rather than making another.
        let chosen = match self.selected.as_slice() {
            [only] => self.doc.vectors.iter().find(|v| v.id == *only),
            _ => None,
        };
        // A text keeps the shapes chosen before it: it can be fitted into them. A new shape
        // keeps their box, to be placed from it.
        let editing = chosen.is_some_and(|v| form.load_shape(v));
        if editing {
            self.doc.formulas_into_form(&mut form);
        }
        if !editing {
            form.reference = geom::bbox(self.chosen_vectors().flat_map(|v| v.paths.iter()));
            if kind != DrawKind::Text {
                self.selected.clear();
            }
        }
        self.left = LeftForm::Draw(form);
        self.show_drawing();
        self.last_draw = Some(kind);
    }

    fn left_form(&mut self, ui: &mut Ui) {
        match self.left.clone() {
            LeftForm::Draw(f) => self.draw_form(ui, f),
            LeftForm::Xform(f) => self.xform_form(ui, f),
            LeftForm::Shape(f) => self.shape_form(ui, f),
            LeftForm::Trace(f) => self.trace_form(ui, *f),
            LeftForm::Relief(f) => self.relief_form_ui(ui, *f),
            _ => {}
        }
    }

    /// Whether Enter applies the open form this frame. Not while a
    /// value typed during a drag is being finished with Enter; in a text of several lines Enter
    /// starts a new line, so there Ctrl+Enter applies.
    pub(crate) fn enter_applies(&self, ui: &Ui) -> bool {
        if matches!(
            self.view2d.drag,
            crate::canvas::Drag::Move { .. }
                | crate::canvas::Drag::Rotate { .. }
                | crate::canvas::Drag::Scale { .. }
                | crate::canvas::Drag::Node { .. }
        ) {
            return false;
        }
        let multiline = matches!(&self.left, LeftForm::Draw(f) if f.kind == DrawKind::Text) && ui.ctx().text_edit_focused();
        ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift && !i.modifiers.alt && (i.modifiers.command || !multiline))
    }

    pub(crate) fn form_buttons(&mut self, ui: &mut Ui, apply: &str) -> bool {
        let mut pressed = self.enter_applies(ui);
        ui.horizontal(|ui| {
            pressed |= primary(ui, apply, 74.0).clicked();
            ui.add_space((ui.available_width() - 80.0).max(0.0));
            if wide(ui, crate::i18n::tr("Close"), 74.0).clicked() {
                self.left = LeftForm::None;
            }
        });
        pressed
    }

    fn draw_form(&mut self, ui: &mut Ui, mut f: DrawForm) {
        if matches!(f.kind, DrawKind::Polyline | DrawKind::Curve) {
            self.line_form(ui, f);
            return;
        }
        let icon = match f.kind {
            DrawKind::Circle => Icon::Circle,
            DrawKind::Ellipse => Icon::Ellipse,
            DrawKind::Rect => Icon::Rect,
            DrawKind::Polygon => Icon::Polygon,
            DrawKind::Star => Icon::Star,
            DrawKind::Polyline => Icon::Lines,
            DrawKind::Arc => Icon::Arc,
            DrawKind::Curve => Icon::Curve,
            DrawKind::Spiral => Icon::Spiral,
            DrawKind::Text => Icon::Text,
        };
        let editing = f.editing.is_some_and(|id| self.doc.vectors.iter().any(|v| v.id == id));
        let mut to_points = false;
        // Burin's own head: the shape's icon and its name, and whether a shape is being changed.
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
            icons::paint(ui.painter(), r, icon, true);
            let name = match f.kind {
                DrawKind::Circle => crate::i18n::tr("Circle"),
                DrawKind::Ellipse => crate::i18n::tr("Ellipse"),
                DrawKind::Rect => crate::i18n::tr("Rectangle"),
                DrawKind::Polygon => crate::i18n::tr("Polygon"),
                DrawKind::Star => crate::i18n::tr("Star"),
                DrawKind::Polyline => crate::i18n::tr("Lines"),
                DrawKind::Arc => crate::i18n::tr("Arc"),
                DrawKind::Curve => crate::i18n::tr("Curve"),
                DrawKind::Spiral => crate::i18n::tr("Spiral"),
                DrawKind::Text => crate::i18n::tr("Text"),
            };
            bold_sized(ui, name, 15.0, TEXT());
            if editing {
                ui.label(RichText::new(crate::i18n::tr("changing it")).size(11.0).color(ACCENT));
            }
        });
        let unit = self.doc.job.unit();
        let line_tool = matches!(f.kind, DrawKind::Polyline | DrawKind::Curve);
        if line_tool {
            card(ui, |ui| {
                ui.label(crate::i18n::tr("Click on the sheet to add points."));
                ui.label(crate::i18n::tr("Double click or press Enter to finish."));
                ui.label(crate::i18n::tr("Click the first point to close the shape."));
                ui.add_space(4.0);
                ui.label(tf!("Points: {}", f.points.len()));
            });
        } else {
            shape_preview(ui, &f);
            card(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                let zero = self.doc.job.origin();
                if f.kind == DrawKind::Text {
                    icon_caps(ui, Icon::Move, crate::i18n::tr("Starts at"));
                    ui.horizontal(|ui| {
                        ui.label("X");
                        number_from(ui, &mut f.c[0], zero[0], 54.0);
                        ui.add_space(4.0);
                        ui.label("Y");
                        number_from(ui, &mut f.c[1], zero[1], 54.0);
                    });
                } else {
                    // X and Y place the chosen point of the shape's box (a corner, the middle of a
                    // side, or the middle), counted from the job's zero or from the same point of
                    // the other selected shapes. The shape is still kept by its middle.
                    let reach = f.prim().and_then(|p| geom::bbox(&p.paths()));
                    let others = geom::bbox(self.chosen_vectors().filter(|v| Some(v.id) != f.editing).flat_map(|v| v.paths.iter()));
                    let base = others.or(f.reference).map(|(lo, hi)| crate::edit::anchor_point(lo, hi, f.anchor));
                    if base.is_none() {
                        f.relative = false;
                    }
                    ui.horizontal(|ui| {
                        icon_caps(ui, Icon::Move, crate::i18n::tr("Placed by"));
                        ui.add_space(12.0);
                        crate::panels::anchor_grid(ui, &mut f.anchor, crate::i18n::tr("Placed by"));
                    });
                    let choices = [
                        (Some(Pic::MoveTo), crate::i18n::tr("From the job's zero")),
                        (Some(Pic::MoveBy), crate::i18n::tr("From the selection")),
                    ];
                    if let Some(k) = pictured_pills(ui, &choices, usize::from(f.relative)) {
                        f.relative = k == 1 && base.is_some();
                        if k == 1 && base.is_none() {
                            self.status = crate::i18n::tr("Select the shape to measure from first, then draw.").into();
                        }
                    }
                    let off = reach.map_or([0.0, 0.0], |(lo, hi)| {
                        let a = crate::edit::anchor_point(lo, hi, f.anchor);
                        [a[0] - f.c[0], a[1] - f.c[1]]
                    });
                    let from = if f.relative { base.unwrap_or([0.0, 0.0]) } else { zero };
                    let mut at = [f.c[0] + off[0] - from[0], f.c[1] + off[1] - from[1]];
                    let mut typed = false;
                    ui.horizontal(|ui| {
                        // From the job's zero a place can be a sum, kept with the shape; from the
                        // selection it is a plain number.
                        if f.relative {
                            f.formulas.remove("x");
                            f.formulas.remove("y");
                            ui.label("X");
                            typed |= number(ui, &mut at[0], 54.0);
                            ui.add_space(4.0);
                            ui.label("Y");
                            typed |= number(ui, &mut at[1], 54.0);
                        } else {
                            ui.label("X");
                            typed |= crate::ui::number_formula(ui, &mut at[0], slot(&mut f.formulas, "x"), 54.0);
                            ui.add_space(4.0);
                            ui.label("Y");
                            typed |= crate::ui::number_formula(ui, &mut at[1], slot(&mut f.formulas, "y"), 54.0);
                        }
                    });
                    if typed {
                        f.c = [at[0] + from[0] - off[0], at[1] + from[1] - off[1]];
                    }
                }
                ui.add_space(4.0);
                if f.kind == DrawKind::Text {
                    icon_caps(ui, Icon::Text, crate::i18n::tr("Text"));
                } else {
                    icon_caps(ui, Icon::Measure, crate::i18n::tr("Size"));
                }
                match f.kind {
                    DrawKind::Circle => {
                        if let Some(k) = pictured_pills(
                            ui,
                            &[(Some(Pic::Radius), crate::i18n::tr("Radius")), (Some(Pic::Diameter), crate::i18n::tr("Diameter"))],
                            usize::from(f.use_dia),
                        ) {
                            f.use_dia = k == 1;
                            self.circle_use_dia = f.use_dia;
                            // A sum typed for the one is no longer what the box shows.
                            f.formulas.remove("r");
                            f.formulas.remove("d");
                        }
                        ui.horizontal(|ui| {
                            let mut shown = if f.use_dia { f.r * 2.0 } else { f.r };
                            let key = if f.use_dia { "d" } else { "r" };
                            if crate::ui::number_formula(ui, &mut shown, slot(&mut f.formulas, key), 54.0) {
                                f.r = if f.use_dia { shown / 2.0 } else { shown };
                            }
                            ui.label(unit);
                        });
                    }
                    DrawKind::Ellipse => {
                        labelled_formula(ui, crate::i18n::tr("Across"), 54.0, &mut f.rx, slot(&mut f.formulas, "rx"), 54.0, unit);
                        labelled_formula(ui, crate::i18n::tr("Up"), 54.0, &mut f.ry, slot(&mut f.formulas, "ry"), 54.0, unit);
                    }
                    DrawKind::Rect => {
                        labelled_formula(ui, crate::i18n::tr("Width"), 54.0, &mut f.w, slot(&mut f.formulas, "w"), 54.0, unit);
                        labelled_formula(ui, crate::i18n::tr("Height"), 54.0, &mut f.h, slot(&mut f.formulas, "h"), 54.0, unit);
                        labelled_formula(
                            ui,
                            crate::i18n::tr("Rounded corners"),
                            54.0,
                            &mut f.corner,
                            slot(&mut f.formulas, "corner"),
                            54.0,
                            unit,
                        );
                    }
                    DrawKind::Polygon => {
                        labelled_formula(ui, crate::i18n::tr("Radius"), 54.0, &mut f.r, slot(&mut f.formulas, "r"), 54.0, unit);
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("Sides"));
                            count_box(ui, &mut f.sides, 54.0);
                        });
                        // The length of one side, which sets the radius for the number of sides.
                        let mut side = DrawForm::side_of(f.r, f.sides);
                        if labelled(ui, crate::i18n::tr("Side length"), 54.0, &mut side, 54.0, unit) && side > 0.0 {
                            f.r = DrawForm::radius_for_side(side, f.sides);
                            f.formulas.remove("r");
                        }
                    }
                    DrawKind::Star => {
                        labelled_formula(ui, crate::i18n::tr("Tips at"), 54.0, &mut f.r, slot(&mut f.formulas, "r"), 54.0, unit);
                        labelled_formula(ui, crate::i18n::tr("Hollows at"), 54.0, &mut f.inner, slot(&mut f.formulas, "inner"), 54.0, unit);
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("Points"));
                            count_box(ui, &mut f.sides, 54.0);
                        });
                    }
                    DrawKind::Spiral => {
                        labelled_formula(ui, crate::i18n::tr("Radius"), 54.0, &mut f.r, slot(&mut f.formulas, "r"), 54.0, unit);
                        labelled_formula(ui, crate::i18n::tr("Turns"), 54.0, &mut f.turns, slot(&mut f.formulas, "turns"), 54.0, "");
                    }
                    DrawKind::Arc => {
                        labelled_formula(ui, crate::i18n::tr("Radius"), 54.0, &mut f.r, slot(&mut f.formulas, "r"), 54.0, unit);
                        labelled_formula(
                            ui,
                            crate::i18n::tr("Starts at angle"),
                            54.0,
                            &mut f.start,
                            slot(&mut f.formulas, "start"),
                            54.0,
                            crate::i18n::tr("degrees"),
                        );
                        labelled_formula(
                            ui,
                            crate::i18n::tr("Goes round"),
                            54.0,
                            &mut f.sweep,
                            slot(&mut f.formulas, "sweep"),
                            54.0,
                            crate::i18n::tr("degrees"),
                        );
                    }
                    DrawKind::Text => {
                        ui.add(TextEdit::multiline(&mut f.text).desired_rows(2).desired_width(f32::INFINITY));
                        self.check_spelling(ui, &mut f.text);
                        crate::fontpick::style_picker(ui, &mut f.text_style);
                        labelled_formula(
                            ui,
                            crate::i18n::tr("Height"),
                            54.0,
                            &mut f.text_height,
                            slot(&mut f.formulas, "text_height"),
                            54.0,
                            unit,
                        );
                        // Filling a shape: the selected shapes that aren't this text.
                        let target = geom::bbox(
                            self.doc
                                .vectors
                                .iter()
                                .filter(|v| {
                                    self.selected.contains(&v.id) && Some(v.id) != f.editing && !matches!(v.prim, Prim::Text { .. })
                                })
                                .flat_map(|v| v.paths.iter()),
                        );
                        ui.horizontal(|ui| {
                            let fit = ui
                                .add_enabled(target.is_some(), egui::Button::new(crate::i18n::tr("Fit to Selected Shape")))
                                .on_disabled_hover_text(crate::i18n::tr("Select the shape to fill first."));
                            number(ui, &mut f.fill_percent, 40.0);
                            ui.label("%");
                            if fit.clicked() {
                                let layout = crate::fonts::BoxLayout {
                                    percent: f.fill_percent,
                                    margin: f.text_margin,
                                    spread_letters: f.spread_letters,
                                    centre_across: false,
                                };
                                if let Some((at, height, spacing)) =
                                    target.and_then(|(lo, hi)| crate::fonts::lay_out_in_box(&f.text, &f.text_style, lo, hi, &layout))
                                {
                                    f.c = at;
                                    f.text_height = height;
                                    f.text_style.spacing = spacing;
                                }
                            }
                        });
                        ui.label(crate::i18n::tr("Margin Size"));
                        {
                            use crate::fonts::Margin;
                            let margins = [Margin::None, Margin::Normal, Margin::Wide];
                            let at = margins.iter().position(|m| *m == f.text_margin).unwrap_or(1);
                            if let Some(k) = pictured_pills(
                                ui,
                                &[
                                    (Some(Pic::MarginNone), crate::i18n::tr("None")),
                                    (Some(Pic::MarginNormal), crate::i18n::tr("Normal")),
                                    (Some(Pic::MarginWide), crate::i18n::tr("Wide")),
                                ],
                                at,
                            ) {
                                f.text_margin = margins[k];
                            }
                        }
                        ui.checkbox(&mut f.spread_letters, crate::i18n::tr("Spread the letters to the width"));
                    }
                    _ => {}
                }
            });
            if editing && f.kind != DrawKind::Text {
                to_points = worded_button(ui, true, Icon::Nodes, crate::i18n::tr("Edit its points"))
                    .on_hover_text(crate::i18n::tr("Closes this form and shows the shape's points, to move, add or take away (N)."))
                    .clicked();
            }
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                icons::paint(ui.painter(), r, Icon::Select, true);
                let hint = if editing {
                    crate::i18n::tr("Changes go to the selected shape. Draw on the sheet for a new one.")
                } else {
                    crate::i18n::tr("Shift-click a shape to change it here.")
                };
                ui.vertical(|ui| {
                    ui.add(egui::Label::new(RichText::new(hint).size(11.5).color(MUTED())).wrap());
                    ui.add(
                        egui::Label::new(
                            RichText::new(crate::i18n::tr("A right click on the sheet leaves the form.")).size(11.5).color(MUTED()),
                        )
                        .wrap(),
                    );
                });
            });
        }
        if to_points {
            self.form_to_nodes();
            return;
        }
        // Keep typed values, then apply them.
        let same_kind = matches!(&self.left, LeftForm::Draw(now) if now.kind == f.kind);
        if same_kind {
            if let LeftForm::Draw(now) = &self.left {
                f.points = now.points.clone();
            }
            // Kept for the next time this kind of shape is drawn.
            self.draw_memory.retain(|m| m.kind != f.kind);
            self.draw_memory.push(f.clone());
            self.left = LeftForm::Draw(f);
        }
        if self.form_buttons(ui, crate::i18n::tr("Apply")) {
            self.apply_draw();
        }
    }

    // ----- Right panel -----

    fn right_panel(&mut self, ui: &mut Ui) {
        if self.persona == Persona::Design {
            return;
        }
        // In Machining the toolpath panel sits on the left, by the strip that opens it again.
        let on_left = self.persona == Persona::Machining;
        if !self.right_open {
            if !on_left {
                self.collapsed_strip(ui, false);
            }
            return;
        }
        let panel = if on_left { egui::Panel::left("toolpaths-left") } else { egui::Panel::right("right") };
        panel.exact_size(RIGHT_W).resizable(false).frame(Frame::new().fill(PANEL())).show(ui, |ui| {
            let whole = ui.max_rect();
            let header = Rect::from_min_size(whole.min, vec2(whole.width(), 22.0));
            self.panel_header(ui, header, crate::i18n::tr("Toolpaths"), false);
            let body = Rect::from_min_max(pos2(whole.left(), header.bottom()), whole.max);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body));
            match self.right.clone() {
                RightMode::List => {
                    self.toolpath_ops(&mut child);
                    self.toolpath_list(&mut child);
                }
                RightMode::Op { op, editing, tab, error } => self.op_form(&mut child, *op, editing, tab, error),
                RightMode::Save => {
                    self.save_form(&mut child);
                    self.toolpath_list(&mut child);
                }
                RightMode::Preview => {
                    self.preview_panel(&mut child);
                    self.toolpath_list(&mut child);
                }
                RightMode::Material(backup) => self.material_form(&mut child, backup),
                RightMode::Machines => self.machines_panel(&mut child),
            }
            crate::icons::set_tint(None);
        });
    }

    fn toolpath_list(&mut self, ui: &mut Ui) {
        let rect = ui.available_rect_before_wrap();
        ui.painter().line_segment([rect.left_top(), rect.right_top()], Stroke::new(3.0, LINE()));
        let width = rect.width();
        ui.add_space(6.0);
        Frame::new().inner_margin(Margin { left: 12, right: 2, top: 2, bottom: 2 }).show(ui, |ui| {
            ui.set_width(width - 14.0);
            ui.horizontal(|ui| {
                let side = |d: &Doc, t: &Toolpath| d.toolpath_on_side(t);
                let all = self.doc.toolpaths.iter().any(|t| side(&self.doc, t))
                    && self.doc.toolpaths.iter().filter(|t| side(&self.doc, t)).all(|t| t.visible);
                let mut toggle = all;
                if ui.checkbox(&mut toggle, "").on_hover_text(crate::i18n::tr("Show or hide all toolpaths")).changed() {
                    let doc = &mut self.doc;
                    let (two, face) = (doc.job.two_sided, doc.active_face);
                    for t in doc.toolpaths.iter_mut().filter(|t| !two || t.face == face) {
                        t.visible = toggle;
                    }
                }
                // A two-sided job lists one side's toolpaths, and says which.
                let title = match (self.doc.job.two_sided, self.doc.active_face) {
                    (false, _) => crate::i18n::tr("Toolpaths").to_string(),
                    (true, 0) => crate::i18n::tr("Toolpaths (Top)").to_string(),
                    (true, _) => crate::i18n::tr("Toolpaths (Bottom)").to_string(),
                };
                let r = bold_sized(ui, &title, 13.5, TEXT());
                label_widget(&r, &title);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let some = self.selected_tp.is_some_and(|i| i > 0);
                    if icon_button(ui, Icon::Up, crate::i18n::tr("Move toolpath up"), some, false).clicked() {
                        if let Some(i) = self.selected_tp {
                            self.checkpoint();
                            self.doc.toolpaths.swap(i, i - 1);
                            self.selected_tp = Some(i - 1);
                            self.tidy_toolpath_groups();
                        }
                    }
                    // Only toolpaths with the same tool make a group.
                    let any = self.doc.toolpaths.iter().any(|t| t.visible && self.doc.toolpath_on_side(t)) && self.visible_share_a_tool();
                    let resp = icon_button(ui, Icon::TpGroup, crate::i18n::tr("Group the visible toolpaths"), any, false);
                    if !any {
                        resp.on_disabled_hover_text(crate::i18n::tr("The visible toolpaths must all use the same tool to make a group."));
                    } else if resp.clicked() {
                        self.group_visible_toolpaths();
                    }
                });
            });
            let r = ui.available_rect_before_wrap();
            ui.painter().line_segment([r.left_top(), r.right_top() - vec2(0.0, 0.0)], Stroke::new(1.0, LINE()));
            ui.add_space(4.0);
            if self.doc.sheet_count() < 2 && !self.doc.toolpaths.iter().any(|t| self.doc.toolpath_on_side(t)) {
                let rest = ui.available_rect_before_wrap();
                ui.painter().text(
                    rest.center(),
                    Align2::CENTER_CENTER,
                    crate::i18n::tr("No Toolpaths Created Yet"),
                    FontId::proportional(13.5),
                    MUTED(),
                );
                return;
            }
            let mut clicked_edit = None;
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                // Several sheets: a line for each, named after it, the one shown open with its toolpaths.
                let sheets = self.doc.sheet_count();
                for k in 0..sheets {
                    if sheets > 1 && !self.sheet_header(ui, k) {
                        continue;
                    }
                    if sheets > 1 && k != self.doc.active_sheet as usize {
                        continue;
                    }
                    if sheets > 1 && !self.doc.toolpaths.iter().any(|t| self.doc.toolpath_on_side(t)) {
                        ui.label(RichText::new(crate::i18n::tr("No Toolpaths Created Yet")).size(12.0).color(MUTED()));
                    }
                    self.toolpath_rows(ui, &mut clicked_edit);
                }
                // Dropped under the list: last, in no group.
                let rest = ui.allocate_response(vec2(ui.available_width(), ui.available_height().max(30.0)), Sense::hover());
                if rest.dnd_hover_payload::<usize>().is_some() {
                    let y = rest.rect.top() + 1.0;
                    ui.painter()
                        .line_segment([egui::pos2(rest.rect.left() + 4.0, y), egui::pos2(rest.rect.right(), y)], Stroke::new(2.0, ACCENT));
                }
                if let Some(src) = rest.dnd_release_payload::<usize>() {
                    self.tp_list.drop = Some((*src, crate::tpgroups::TpDrop::End));
                }
            });
            if let Some((src, drop)) = self.tp_list.drop.take() {
                self.drop_toolpath(src, drop);
            }
            if let Some(i) = clicked_edit {
                self.selected_tp = Some(i);
                self.edit_toolpath();
            }
        });
    }

    /// The toolpaths of the side being worked on, each group under its own line.
    fn toolpath_rows(&mut self, ui: &mut Ui, clicked_edit: &mut Option<usize>) {
        let mut shown_groups: Vec<String> = Vec::new();
        for i in 0..self.doc.toolpaths.len() {
            if !self.doc.toolpath_on_side(&self.doc.toolpaths[i]) {
                continue;
            }
            if let Some(g) = self.doc.toolpaths[i].group.clone() {
                if shown_groups.contains(&g) {
                    continue;
                }
                shown_groups.push(g.clone());
                if self.group_header(ui, &g) {
                    let members: Vec<usize> = (i..self.doc.toolpaths.len())
                        .filter(|k| self.doc.toolpaths[*k].group.as_ref() == Some(&g) && self.doc.toolpath_on_side(&self.doc.toolpaths[*k]))
                        .collect();
                    for k in members {
                        self.toolpath_row(ui, k, 22.0, clicked_edit);
                    }
                }
                continue;
            }
            self.toolpath_row(ui, i, 4.0, clicked_edit);
        }
    }

    /// A sheet's line in the toolpath list: its name and how many toolpaths it has, open when it's
    /// the sheet shown; a click shows it. True when it's the one shown.
    fn sheet_header(&mut self, ui: &mut Ui, k: usize) -> bool {
        let active = k == self.doc.active_sheet as usize;
        let count = self.doc.toolpaths.iter().filter(|t| t.sheet as usize == k).count();
        let name = self.doc.sheet_name(k);
        let resp = ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(14.0, 20.0), Sense::hover());
            let c = r.center();
            let pts = if active {
                vec![c + vec2(-4.0, -2.0), c + vec2(4.0, -2.0), c + vec2(0.0, 3.0)]
            } else {
                vec![c + vec2(-2.0, -4.0), c + vec2(3.0, 0.0), c + vec2(-2.0, 4.0)]
            };
            ui.painter().add(egui::Shape::convex_polygon(pts, if active { ACCENT } else { MUTED() }, Stroke::NONE));
            let label =
                ui.add(egui::Label::new(RichText::new(&name).strong().color(if active { ACCENT } else { TEXT() })).sense(Sense::click()));
            ui.label(RichText::new(format!("({count})")).size(12.0).color(MUTED()));
            label
        });
        let clicked = resp.inner.on_hover_text(crate::i18n::tr("Show this sheet and its toolpaths")).clicked();
        if clicked && !active {
            self.show_sheet(k);
        }
        active
    }

    /// One toolpath's line in the list, set in by `indent`.
    fn toolpath_row(&mut self, ui: &mut Ui, i: usize, indent: f32, clicked_edit: &mut Option<usize>) {
        if i >= self.doc.toolpaths.len() {
            return;
        }
        let row = ui
            .horizontal(|ui| {
                ui.add_space(indent);
                ui.checkbox(&mut self.doc.toolpaths[i].visible, "");
                let kind = self.doc.toolpaths[i].op.kind;
                let (r, kind_resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                icons::paint(ui.painter(), r, crate::panels::op_icon(kind), true);
                label_widget(&kind_resp, kind.title());
                kind_resp.on_hover_text(kind.title());
                let name = self.doc.toolpaths[i].op.name.clone();
                let selected = self.selected_tp == Some(i);
                let behind = self.stale.behind.contains(&i);
                let colour = if behind {
                    theme::ERROR
                } else if selected {
                    ACCENT
                } else {
                    TEXT()
                };
                let galley = ui.painter().layout_no_wrap(name.clone(), FontId::proportional(13.5), colour);
                // Dragged by its name, it moves in the list (and into or out of a group).
                let (rect, resp) = ui.allocate_exact_size(galley.size() + vec2(6.0, 2.0), Sense::click_and_drag());
                if resp.drag_started() {
                    egui::DragAndDrop::set_payload(ui.ctx(), i);
                }
                if resp.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                }
                if selected {
                    ui.painter().rect_filled(rect, 3.0, theme::ACCENT_SOFT());
                }
                ui.painter().galley(rect.min + vec2(3.0, 1.0), galley, TEXT());
                label_widget(&resp, &name);
                let resp = if behind {
                    resp.on_hover_text(crate::i18n::tr(
                        "Its shapes have changed since it was calculated. Use Recalculate when you're ready.",
                    ))
                } else {
                    resp
                };
                if resp.clicked() {
                    self.selected_tp = Some(i);
                }
                if resp.double_clicked() {
                    *clicked_edit = Some(i);
                }
                resp.context_menu(|ui| self.toolpath_group_menu(ui, i));
                // Its allowance, when it leaves some (or cuts past the line), in plain sight.
                let op = &self.doc.toolpaths[i].op;
                if let Some(on) = allowance_on(op).filter(|_| op.allowance.abs() > crate::geom::NIL) {
                    let unit = self.doc.job.unit();
                    let badge = ui.label(RichText::new(allowance_short(op.allowance, unit)).size(11.5).color(ACCENT));
                    badge.on_hover_text(tf!("Allowance: {}", allowance_says(op.allowance, on, unit)));
                }
            })
            .response;
        // Another toolpath dragged over it: a line where it would go, above or below.
        if let Some(src) = row.dnd_hover_payload::<usize>() {
            if *src != i {
                let below = ui.input(|inp| inp.pointer.hover_pos()).is_some_and(|p| p.y > row.rect.center().y);
                let y = if below { row.rect.bottom() } else { row.rect.top() };
                ui.painter()
                    .line_segment([egui::pos2(row.rect.left() + indent, y), egui::pos2(row.rect.right(), y)], Stroke::new(2.0, ACCENT));
            }
        }
        if let Some(src) = row.dnd_release_payload::<usize>() {
            let below = ui.input(|inp| inp.pointer.interact_pos()).is_some_and(|p| p.y > row.rect.center().y);
            self.tp_list.drop = Some((*src, crate::tpgroups::TpDrop::Row { target: i, after: below }));
        }
    }

    /// The board as layers in the carve preview: plain, a painted top, or plies, each layer's
    /// thickness and colour. Burin's own extra.
    fn board_layers_card(&mut self, ui: &mut Ui) {
        use crate::layers::{BoardLayers, Coat, LayerKind};
        let unit = self.doc.job.unit();
        let thickness = self.doc.job.thickness;
        let layers = &mut self.doc.job.layers;
        let chosen = match layers.kind {
            LayerKind::Plain => 0,
            LayerKind::Painted => 1,
            LayerKind::Laminated => 2,
            LayerKind::Backlit => 3,
        };
        ui.label(RichText::new(crate::i18n::tr("The board")).size(12.0).color(MUTED()));
        if let Some(k) = pictured_pills(
            ui,
            &[
                (Some(Pic::BoardPlain), crate::i18n::tr("one material")),
                (Some(Pic::BoardPainted), crate::i18n::tr("painted")),
                (Some(Pic::BoardLaminated), crate::i18n::tr("plies")),
                (Some(Pic::BoardBacklit), crate::i18n::tr("lit from behind")),
            ],
            chosen,
        ) {
            *layers = match k {
                1 if layers.kind != LayerKind::Painted => BoardLayers::painted(thickness),
                2 if layers.kind != LayerKind::Laminated => BoardLayers::laminated(thickness),
                3 if layers.kind != LayerKind::Backlit => BoardLayers::backlit(thickness),
                0 => BoardLayers::default(),
                _ => layers.clone(),
            };
        }
        if layers.kind == LayerKind::Plain {
            return;
        }
        if layers.kind == LayerKind::Backlit {
            explain(
                ui,
                Pic::BoardBacklit,
                crate::i18n::tr(
                    "A lamp behind the board, as a lithophane is seen: thin spots glow, thick ones stay dark. Burin's own extra.",
                ),
            );
            if let Some(lamp) = layers.coats.first_mut() {
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Lamp"));
                    ui.color_edit_button_srgb(&mut lamp.colour);
                });
                ui.label(crate::i18n::tr("Half the light gets through"));
                ui.horizontal(|ui| {
                    crate::ui::number(ui, &mut lamp.thickness, 54.0);
                    lamp.thickness = lamp.thickness.max(0.0);
                    ui.label(unit);
                });
            }
            return;
        }
        explain(
            ui,
            if layers.kind == LayerKind::Painted { Pic::BoardPainted } else { Pic::BoardLaminated },
            if layers.kind == LayerKind::Painted {
                crate::i18n::tr("Coats on top of the board, from the top down: the carving shows the wood wherever it cuts through them. Burin's own extra.")
            } else {
                crate::i18n::tr(
                    "Layers that repeat all the way down, from the top: each cut shows the layer it reaches. Burin's own extra.",
                )
            },
        );
        let mut gone = None;
        for (i, coat) in layers.coats.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.color_edit_button_srgb(&mut coat.colour);
                crate::ui::number(ui, &mut coat.thickness, 54.0);
                coat.thickness = coat.thickness.max(0.0);
                ui.label(unit);
                if ui.small_button("×").on_hover_text(crate::i18n::tr("Remove this layer")).clicked() {
                    gone = Some(i);
                }
            });
        }
        if let Some(i) = gone.filter(|_| layers.coats.len() > 1) {
            layers.coats.remove(i);
        }
        if worded_button(ui, true, Icon::Layer, crate::i18n::tr("Add a layer")).clicked() {
            let last = layers.coats.last().copied().unwrap_or(Coat { thickness: thickness / 20.0, colour: [200, 200, 200] });
            layers.coats.push(Coat { colour: last.colour.map(|v| 255 - v), ..last });
        }
    }

    pub(crate) fn profile_cards(&mut self, ui: &mut Ui, op: &mut crate::toolpath::Op, unit: &str, tab: &mut usize) {
        // Burin's own layout: pills for the side and the direction, then what to leave on the wall.
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::TpProfile, crate::i18n::tr("Cut"));
            let side = match op.side {
                Side::Outside => 0,
                Side::Inside => 1,
                Side::On => 2,
            };
            if let Some(k) = pictured_pills(
                ui,
                &[
                    (Some(Pic::SideOutside), crate::i18n::tr("Outside")),
                    (Some(Pic::SideInside), crate::i18n::tr("Inside")),
                    (Some(Pic::SideOn), crate::i18n::tr("On the line")),
                ],
                side,
            ) {
                op.side = [Side::Outside, Side::Inside, Side::On][k];
            }
            explain(
                ui,
                [Pic::SideOutside, Pic::SideInside, Pic::SideOn][side.min(2)],
                match op.side {
                    Side::Outside => crate::i18n::tr("The tool runs outside the line: the part keeps its size."),
                    Side::Inside => crate::i18n::tr("The tool runs inside the line: the hole keeps its size."),
                    Side::On => crate::i18n::tr("The middle of the tool follows the line."),
                },
            );
            icon_caps(ui, Icon::Rotate, crate::i18n::tr("Direction"));
            if let Some(k) = pictured_pills(
                ui,
                &[(Some(Pic::Climb), crate::i18n::tr("Climb")), (Some(Pic::Conventional), crate::i18n::tr("Conventional"))],
                if op.climb { 0 } else { 1 },
            ) {
                op.climb = k == 0;
            }
            explain_direction(ui, op.climb);
            let on = match op.side {
                Side::Outside => AllowanceOn::Part,
                Side::Inside => AllowanceOn::Hole,
                Side::On => AllowanceOn::Line,
            };
            allowance_box(ui, &mut op.allowance, &mut op.formulas.allowance, on, unit);
        });
        if !self.show_advanced {
            return;
        }
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.checkbox(&mut op.last_pass, crate::i18n::tr("Finishing pass"));
            if op.last_pass {
                labelled(ui, crate::i18n::tr("It takes off"), 0.0, &mut op.last_allowance, 50.0, unit);
                ui.checkbox(&mut op.last_reverse, crate::i18n::tr("The other way round"));
            }
            ui.checkbox(&mut op.tabs, crate::i18n::tr("Tabs to hold the part"));
            if op.tabs {
                ui.horizontal_wrapped(|ui| {
                    labelled(ui, crate::i18n::tr("Length"), 0.0, &mut op.tab_length, 44.0, unit);
                    labelled(ui, crate::i18n::tr("Thickness"), 0.0, &mut op.tab_thickness, 44.0, unit);
                });
                if op.tab_spots.is_empty() {
                    ui.horizontal(|ui| {
                        ui.label(crate::i18n::tr("Tabs per shape"));
                        count_box(ui, &mut op.tab_count, 44.0);
                    });
                    ui.checkbox(&mut op.tabs_off_corners, crate::i18n::tr("Keep them off corners and curves"))
                        .on_hover_text(crate::i18n::tr(
                        "Each tab moves to the nearest straight side, clear of its corners: it holds better and cleans off more easily.",
                    ));
                } else {
                    ui.label(RichText::new(tf!("{} tabs put on the shapes", op.tab_spots.len())).size(11.5).color(MUTED()));
                }
                // Edit Tabs: on the drawing, a click on a shape puts a tab there,
                // a click on a tab takes it off, and a tab dragged slides along its shape.
                ui.horizontal_wrapped(|ui| {
                    let label = if self.tp_list.placing_tabs { crate::i18n::tr("Done placing") } else { crate::i18n::tr("Place by hand") };
                    if ui
                        .button(label)
                        .on_hover_text(crate::i18n::tr(
                            "Click a shape to put a tab there, click a tab to take it off, drag a tab to slide it along",
                        ))
                        .clicked()
                    {
                        self.tp_list.placing_tabs = !self.tp_list.placing_tabs;
                        if self.tp_list.placing_tabs && op.tab_spots.is_empty() {
                            op.tab_spots = crate::toolpath::spread_tabs(&op.paths, op.tab_count);
                        }
                    }
                    if !op.tab_spots.is_empty()
                        && ui
                            .button(crate::i18n::tr("Spread evenly"))
                            .on_hover_text(crate::i18n::tr("Back to the number of tabs per shape, spread evenly"))
                            .clicked()
                    {
                        op.tab_spots.clear();
                        self.tp_list.placing_tabs = false;
                    }
                });
                if self.tp_list.placing_tabs {
                    ui.label(
                        RichText::new(crate::i18n::tr(
                            "Click a shape to put a tab there, click a tab to take it off, drag a tab to slide it along",
                        ))
                        .size(11.5)
                        .color(MUTED()),
                    );
                }
            }
        });
        // Open lines: how a line that doesn't close is gone over.
        let has_open = op.paths.iter().any(|p| !p.closed)
            || self.selected.iter().any(|id| self.doc.vectors.iter().any(|v| v.id == *id && v.paths.iter().any(|p| !p.closed)));
        if has_open {
            card(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                icon_caps(ui, Icon::Lines, crate::i18n::tr("Open lines"));
                ui.checkbox(&mut op.zigzag_open, crate::i18n::tr("There and back, without lifting"));
                if op.zigzag_open {
                    explain(
                        ui,
                        Pic::OpenThereAndBack,
                        crate::i18n::tr(
                            "Each pass goes back along the line from where the last one ended, instead of lifting to start again.",
                        ),
                    );
                }
                ui.checkbox(&mut op.open_either_way, crate::i18n::tr("From whichever end is nearer"));
                if op.open_either_way {
                    explain(
                        ui,
                        Pic::OpenEitherWay,
                        crate::i18n::tr("A line is started from its end nearer the tool: less travel between lines. Burin's own extra."),
                    );
                }
            });
        }
        // The rarer choices, one section open at a time.
        for (i, name) in [
            crate::i18n::tr("Ramps"),
            crate::i18n::tr("Leads"),
            crate::i18n::tr("Order"),
            crate::i18n::tr("Start point"),
            crate::i18n::tr("Corners"),
        ]
        .into_iter()
        .enumerate()
        {
            let shown = egui::CollapsingHeader::new(RichText::new(name).strong()).id_salt(("op-section", i)).open(Some(*tab == i)).show(ui, |ui| match i {
            0 => {
                ui.spacing_mut().item_spacing.y = 2.0;
                use crate::toolpath::RampKind;
                ui.checkbox(&mut op.ramp, crate::i18n::tr("Ramp down instead of plunging"));
                if op.ramp {
                    let kinds = [RampKind::Smooth, RampKind::ZigZag, RampKind::Spiral];
                    if let Some(k) = pictured_pills(ui, &[(Some(Pic::RampSmooth), crate::i18n::tr("Smooth")), (Some(Pic::RampZigZag), crate::i18n::tr("Zig Zag")), (Some(Pic::RampSpiral), crate::i18n::tr("Spiral"))], kinds.iter().position(|k| *k == op.ramp_kind).unwrap_or(0)) {
                        op.ramp_kind = kinds[k];
                    }
                    explain(ui, [Pic::RampSmooth, Pic::RampZigZag, Pic::RampSpiral][kinds.iter().position(|k| *k == op.ramp_kind).unwrap_or(0)], match op.ramp_kind {
                        RampKind::Smooth => crate::i18n::tr("Goes down along the cut in one slope."),
                        RampKind::ZigZag => crate::i18n::tr("Goes down back and forth over a short stretch."),
                        RampKind::Spiral => crate::i18n::tr("Goes down little by little all the way round."),
                    });
                    if op.ramp_kind == RampKind::Spiral {
                        ui.label(RichText::new(crate::i18n::tr("Slopes all the way around each closed shape.")).size(11.5).color(MUTED()));
                    } else {
                        ui.add_enabled_ui(op.lead, |ui| {
                            ui.checkbox(&mut op.ramp_on_lead, crate::i18n::tr("Ramp on Lead In"));
                        });
                        ui.add_enabled_ui(!(op.lead && op.ramp_on_lead), |ui| {
                            if let Some(k) = pictured_pills(ui, &[(Some(Pic::RampDistance), crate::i18n::tr("Distance")), (Some(Pic::RampAngle), crate::i18n::tr("Angle"))], usize::from(op.ramp_by_angle)) {
                                op.ramp_by_angle = k == 1;
                            }
                            if op.ramp_by_angle {
                                labelled(ui, crate::i18n::tr("Angle"), 96.0, &mut op.ramp_angle, 50.0, crate::i18n::tr("degrees"));
                                labelled(ui, crate::i18n::tr("Longest"), 96.0, &mut op.ramp_angle_limit, 50.0, unit);
                            } else {
                                labelled(ui, crate::i18n::tr("Distance"), 96.0, &mut op.ramp_distance, 50.0, unit);
                            }
                        });
                    }
                }
            }
            1 => {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.checkbox(&mut op.lead, crate::i18n::tr("Come in from the side"));
                if op.lead {
                    if let Some(k) = pictured_pills(ui, &[(Some(Pic::LeadStraight), crate::i18n::tr("Straight")), (Some(Pic::LeadCircular), crate::i18n::tr("Circular"))], usize::from(op.lead_circular)) {
                        op.lead_circular = k == 1;
                    }
                    explain(ui, if op.lead_circular { Pic::LeadCircular } else { Pic::LeadStraight }, if op.lead_circular { crate::i18n::tr("Curves into the cut: no mark where it starts.") } else { crate::i18n::tr("Comes in on a straight line from the waste side.") });
                    if op.lead_circular {
                        labelled(ui, crate::i18n::tr("Radius"), 96.0, &mut op.lead_radius, 50.0, unit);
                        // How far it reaches: its length, or how far round it turns on the edge.
                        if let Some(k) = pictured_pills(ui, &[(Some(Pic::RampDistance), crate::i18n::tr("Length")), (Some(Pic::RampAngle), crate::i18n::tr("Turn"))], usize::from(op.lead_by_angle)) {
                            op.lead_by_angle = k == 1;
                        }
                        if op.lead_by_angle {
                            labelled(ui, crate::i18n::tr("Turn"), 96.0, &mut op.lead_sweep, 50.0, crate::i18n::tr("degrees"));
                            op.lead_sweep = op.lead_sweep.clamp(1.0, 90.0);
                            ui.label(RichText::new(tf!("A quarter turn at most. That's {} {} of lead.", toolpath::trim((op.lead_length() * 1000.0).round() / 1000.0), unit)).size(11.5).color(MUTED()));
                        } else {
                            labelled(ui, crate::i18n::tr("Lead"), 96.0, &mut op.lead_distance, 50.0, unit);
                        }
                    } else {
                        labelled(ui, crate::i18n::tr("Angle"), 96.0, &mut op.lead_angle, 50.0, crate::i18n::tr("degrees"));
                        labelled(ui, crate::i18n::tr("Lead"), 96.0, &mut op.lead_distance, 50.0, unit);
                    }
                    ui.checkbox(&mut op.lead_out, crate::i18n::tr("Leave the same way"));
                    labelled(ui, crate::i18n::tr("Overcut"), 96.0, &mut op.overcut, 50.0, unit);
                }
            }
            2 => {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new(crate::i18n::tr("Select one or more ways to try. With several, the one with the shortest travel between shapes is used.")).size(11.5).color(MUTED()));
                let mut c = op.order_choices.unwrap_or_default();
                ui.checkbox(&mut c.selection, crate::i18n::tr("Vector Selection Order"));
                ui.checkbox(&mut c.left_to_right, crate::i18n::tr("Left to Right"));
                ui.checkbox(&mut c.bottom_to_top, crate::i18n::tr("Bottom to Top"));
                ui.checkbox(&mut c.grid, crate::i18n::tr("Grid"));
                ui.checkbox(&mut c.shortest, crate::i18n::tr("Shortest Path"));
                op.order_choices = Some(c);
                // Keeping the order of clicks needs the shapes gathered that way.
                op.order = if c.selection { Order::AsDrawn } else { Order::Nearest };
            }
            3 => {
                use crate::toolpath::StartAt;
                ui.spacing_mut().item_spacing.y = 2.0;
                let chosen = match op.start_at {
                    StartAt::Keep => 0,
                    StartAt::Optimize => 1,
                    StartAt::Near(_) => 2,
                };
explain(ui, [Pic::StartDrawn, Pic::StartNearest, Pic::StartPoint][chosen], match chosen {
                    0 => crate::i18n::tr("Each shape starts where it was drawn from."),
                    1 => crate::i18n::tr("Each shape starts at its point nearest the tool."),
                    _ => crate::i18n::tr("Each shape starts nearest the point picked below."),
                });
                                match pictured_pills(ui, &[(Some(Pic::StartDrawn), crate::i18n::tr("As drawn")), (Some(Pic::StartNearest), crate::i18n::tr("Nearest")), (Some(Pic::StartPoint), crate::i18n::tr("Near a point"))], chosen) {
                    Some(0) => {
                        op.start_at = StartAt::Keep;
                        op.start_mid_span = false;
                    }
                    Some(1) => op.start_at = StartAt::Optimize,
                    Some(2) if chosen != 2 => op.start_at = StartAt::Near(0),
                    _ => {}
                }
                let placed = matches!(op.start_at, StartAt::Near(_));
                ui.add_enabled_ui(placed, |ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(96.0, 70.0), Sense::hover());
                    let inner = rect.shrink(9.0);
                    ui.painter().rect_stroke(inner, 0.0, Stroke::new(1.0, LINE()), StrokeKind::Inside);
                    let (l, r, t, b, cx, cy) = (inner.left(), inner.right(), inner.top(), inner.bottom(), inner.center().x, inner.center().y);
                    let spots = [pos2(l, t), pos2(cx, t), pos2(r, t), pos2(r, cy), pos2(r, b), pos2(cx, b), pos2(l, b), pos2(l, cy)];
                    for (i, spot) in spots.iter().enumerate() {
                        let hit = Rect::from_center_size(*spot, vec2(14.0, 14.0));
                        let resp = ui.interact(hit, ui.scope_id().with(("start_spot", i)), if placed { Sense::click() } else { Sense::hover() });
                        ui.painter().circle(*spot, 5.0, INPUT(), Stroke::new(1.0, MUTED()));
                        if op.start_at == StartAt::Near(i as u8) {
                            ui.painter().circle_filled(*spot, 3.0, ACCENT);
                        }
                        label_widget(&resp, &tf!("Start point {}", i + 1));
                        if resp.clicked() {
                            op.start_at = StartAt::Near(i as u8);
                        }
                    }
                });
            }
            _ => {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.add_enabled_ui(op.side == Side::Outside, |ui| {
                    ui.checkbox(&mut op.sharp_corners, crate::i18n::tr("Sharp external corners"));
                });
                if op.side != Side::Outside {
                    ui.label(RichText::new(crate::i18n::tr("Only for cuts on the outside of a shape.")).size(11.5).color(MUTED()));
                } else {
                    ui.label(RichText::new(crate::i18n::tr("The tool goes all the way into each outside corner, instead of rounding it. Shapes inside each other stay rounded.")).size(11.5).color(MUTED()));
                }
            }
            });
            if shown.header_response.clicked() {
                *tab = if *tab == i { 99 } else { i };
            }
        }
    }

    pub(crate) fn quality_list(&mut self, ui: &mut Ui) {
        for q in Quality3d::ALL {
            if ui.selectable_label(self.surface.quality == q, tr(q.name())).on_hover_text(q.hint()).clicked() {
                self.set_quality3d(q);
                ui.close();
            }
        }
    }

    fn preview_panel(&mut self, ui: &mut Ui) {
        // Burin's own layout: say what to carve, carve it, then a player bar; the looks of the
        // carving come last.
        let width = ui.available_width();
        Frame::new().inner_margin(Margin { left: 12, right: 12, top: 8, bottom: 6 }).show(ui, |ui| {
            ui.set_width(width - 24.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
                icons::paint(ui.painter(), r, Icon::Preview, true);
                bold_sized(ui, crate::i18n::tr("Simulation"), 15.0, TEXT());
            });
            // In a two-sided job these are the active side's toolpaths, as the list shows.
            let all: Vec<usize> = (0..self.doc.toolpaths.len()).filter(|i| self.doc.toolpath_on_side(&self.doc.toolpaths[*i])).collect();
            let visible: Vec<usize> = all.iter().copied().filter(|i| self.doc.toolpaths[*i].visible).collect();
            let two = self.doc.job.two_sided && !self.doc.toolpaths.is_empty();
            let scope_id = ui.make_persistent_id("carve-scope");
            let default_scope = if self.selected_tp.is_some() { 0 } else { 1 };
            let mut scope: usize = ui.data(|d| d.get_temp(scope_id)).unwrap_or(default_scope);
            if scope == 3 && !two {
                scope = 2;
            }
            icon_caps(ui, Icon::TpPocket, crate::i18n::tr("Carve"));
            let mut options = vec![(Some(Pic::Icon(Icon::TpProfile)), crate::i18n::tr("Selected")), (Some(Pic::Icon(Icon::Eye)), crate::i18n::tr("Visible")), (Some(Pic::Icon(Icon::SelectAll)), crate::i18n::tr("All"))];
            if two {
                options.push((Some(Pic::TwoFaces), crate::i18n::tr("Both faces")));
            }
            if let Some(k) = pictured_pills(ui, &options, scope) {
                scope = k;
            }
            ui.data_mut(|d| d.insert_temp(scope_id, scope));
            let can = match scope {
                0 => self.selected_tp.is_some(),
                1 => !visible.is_empty(),
                2 => !all.is_empty(),
                _ => two,
            };
            let carve = ui.add_enabled(can, egui::Button::new(RichText::new(format!("        {}", crate::i18n::tr("Carve it"))).color(theme::ON_ACCENT).strong()).fill(ACCENT).min_size(vec2(ui.available_width(), 28.0)));
            label_widget(&carve, crate::i18n::tr("Carve it"));
            // A play mark before the words, drawn as the font has none.
            {
                let tip = pos2(carve.rect.left() + 20.0, carve.rect.center().y);
                let colour = if can { theme::ON_ACCENT } else { MUTED() };
                ui.painter().add(Shape::convex_polygon(vec![tip + vec2(-9.0, -6.0), tip + vec2(0.0, 0.0), tip + vec2(-9.0, 6.0)], colour, Stroke::NONE));
            }
            if carve.clicked() {
                if scope < 3 {
                    // One side at a time again: a carve that joined both is started afresh.
                    if scope > 0 && self.carve.floor.take().is_some() {
                        self.carve.sim = None;
                    }
                }
                match scope {
                    0 => {
                        if let Some(i) = self.selected_tp {
                            self.preview(vec![i]);
                        }
                    }
                    1 => self.preview(visible.clone()),
                    2 => self.preview(all.clone()),
                    _ => self.preview_all_sides(),
                }
            }
            // The player: one rounded bar, its speed beside it.
            let running = !self.carve.anim.queue.is_empty();
            Frame::new().fill(theme::INPUT()).corner_radius(14).inner_margin(Margin::symmetric(6, 3)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for (icon, tip) in [(Icon::Rewind, crate::i18n::tr("Back to start")), (Icon::Play, crate::i18n::tr("Play")), (Icon::Pause, crate::i18n::tr("Pause")), (Icon::Step, crate::i18n::tr("Step")), (Icon::End, crate::i18n::tr("Go to end"))] {
                        let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 22.0), if running { Sense::click() } else { Sense::hover() });
                        if resp.hovered() && running {
                            ui.painter().circle_filled(rect.center(), 11.0, theme::BUTTON());
                        }
                        icons::paint(ui.painter(), Rect::from_center_size(rect.center(), vec2(15.0, 15.0)), icon, running);
                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, running, tip));
                        if resp.on_hover_text(tip).clicked() {
                            match icon {
                                Icon::Play => {
                                    if self.carve.anim.at >= self.carve.anim.queue.len() {
                                        self.rewind_preview();
                                    }
                                    self.carve.anim.playing = true;
                                }
                                Icon::Pause => self.carve.anim.playing = false,
                                Icon::Step => {
                                    self.carve.anim.playing = false;
                                    self.advance_preview(1);
                                    self.bump_surface();
                                }
                                Icon::End => self.rush_preview(),
                                _ => self.rewind_preview(),
                            }
                        }
                    }
                    ui.add_space(6.0);
                    ui.spacing_mut().slider_width = (ui.available_width() - 8.0).max(30.0);
                    ui.spacing_mut().slider_rail_height = 3.0;
                    let w = &mut ui.visuals_mut().widgets;
                    w.inactive.bg_fill = LINE();
                    w.hovered.bg_fill = LINE();
                    w.active.bg_fill = LINE();
                    ui.add(egui::Slider::new(&mut self.carve.speed, 0.0..=1.0).show_value(false)).on_hover_text(crate::i18n::tr("Speed"));
                });
            });
            let has_sim = self.carve.sim.is_some();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if worded_button(ui, has_sim, Icon::JobSetup, crate::i18n::tr("Start over")).on_hover_text(crate::i18n::tr("Back to the uncut board")).clicked() {
                    self.reset_preview();
                }
                if worded_button(ui, has_sim, Icon::Undo, crate::i18n::tr("Undo last")).clicked() {
                    self.undo_preview();
                }
                if worded_button(ui, true, Icon::Save, crate::i18n::tr("Save picture...")).clicked() {
                    self.save_preview = crate::platform::FileDialog::new().add_filter(crate::i18n::tr("Picture"), &["png"]).set_file_name("preview.png").save_file();
                }
                if worded_button(ui, !self.doc.toolpaths.is_empty(), Icon::Export, crate::i18n::tr("Export pieces (STEP, STL)..."))
                    .on_hover_text(crate::i18n::tr("Each part the toolpaths cut out, as a solid in millimetres, in a new folder of the name you give (STEP and STL), named after its piece in the drawing: its outline from the drawing, less its holes, pockets, drillings and grooves cut flat to their depth, as a CAD program models it. A name already taken gets a number, nothing is written over. V-carves and 3D are left out. Burin's own extra."))
                    .clicked()
                {
                    self.export_carved_pieces();
                }
                // A web page can't start a program.
                if !crate::platform::WEB && worded_button(ui, !self.doc.toolpaths.is_empty() && self.solidcraft_job.is_none(), Icon::Export, crate::i18n::tr("Open in SolidCraft..."))
                    .on_hover_text(crate::i18n::tr("The same parts as a SolidCraft design you can change: a thickness parameter and one per depth, each part a component with its outline sketched in lines, arcs and circles and extruded, its pockets, drillings and grooves sketched and cut down from the top. Change a parameter in SolidCraft and the parts follow. Opens in SolidCraft when it is on this computer. Burin's own extra."))
                    .clicked()
                {
                    self.open_in_solidcraft();
                }
            });
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                icons::paint(ui.painter(), r, Icon::Select, true);
                ui.add(egui::Label::new(RichText::new(crate::i18n::tr("Double-click a loose offcut in the 3D view to take it away.")).size(11.0).color(MUTED())).wrap());
            });
            if let Some(picture) = self.surface.picture_seconds {
                let whole = self.surface.preview_seconds.map_or(String::new(), |s| tf!(", whole preview {s:.1} s"));
                ui.label(RichText::new(tf!("Last picture {picture:.1} s{whole}")).size(11.0).color(MUTED()));
            }
            // How the carving looks.
            ui.add_space(4.0);
            icon_caps(ui, Icon::Eye, crate::i18n::tr("Look"));
            ui.horizontal(|ui| {
                self.look_choice(ui, true);
            });
            self.look_width(ui, true);
            self.board_layers_card(ui);
            ui.label(RichText::new(crate::i18n::tr("Cut areas")).size(12.0).color(MUTED()));
            let chosen = match self.carve.machined {
                Machined::Material => 0,
                Machined::Global => 1,
                Machined::Toolpath => 2,
            };
            if let Some(k) = pictured_pills(ui, &[(Some(Pic::CutBoard), crate::i18n::tr("as the board")), (Some(Pic::CutOneColour), crate::i18n::tr("one colour")), (Some(Pic::CutByToolpath), crate::i18n::tr("by toolpath"))], chosen) {
                self.carve.machined = [Machined::Material, Machined::Global, Machined::Toolpath][k];
            }
            match self.carve.machined {
                Machined::Global => {
                    ui.horizontal(|ui| {
                        ui.color_edit_button_srgb(&mut self.carve.fill);
                        if ui.small_button(crate::i18n::tr("Give it to every toolpath")).clicked() {
                            for t in &mut self.doc.toolpaths {
                                t.color = self.carve.fill;
                            }
                        }
                    });
                }
                Machined::Toolpath => {
                    ui.horizontal(|ui| {
                        let mut chosen = self.selected_tp.and_then(|i| self.doc.toolpaths.get(i)).map(|t| t.color).unwrap_or(self.carve.fill);
                        if ui.color_edit_button_srgb(&mut chosen).changed() {
                            if let Some(tp) = self.selected_tp.and_then(|i| self.doc.toolpaths.get_mut(i)) {
                                tp.color = chosen;
                            }
                        }
                        ui.label(RichText::new(crate::i18n::tr("the selected toolpath's colour")).size(11.0).color(MUTED()));
                    });
                }
                Machined::Material => {}
            }
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.carve.animate, crate::i18n::tr("Animate"));
                ui.checkbox(&mut self.shown.tool, crate::i18n::tr("Show the tool"));
            });
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("3D quality"));
                egui::ComboBox::from_id_salt("quality3d").selected_text(tr(self.surface.quality.name())).width(100.0).show_ui(ui, |ui| self.quality_list(ui));
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add_space((ui.available_width() - 80.0).max(0.0));
                if wide(ui, crate::i18n::tr("Close"), 74.0).clicked() {
                    self.right = RightMode::List;
                }
            });
        });
    }

    fn centre(&mut self, ui: &mut Ui) {
        let whole = ui.max_rect();
        // In narrow windows the view tools get a row of their own.
        let two_rows = whole.width() < 700.0;
        let top = Rect::from_min_size(whole.min, vec2(whole.width(), if two_rows { 60.0 } else { 32.0 }));
        let view = Rect::from_min_max(pos2(whole.left() + 5.0, top.bottom()), whole.max);
        self.top_row(ui, top, view, two_rows);
        let Some(tiling) = self.tiled else {
            if self.view3d {
                self.view_3d(ui, view);
                self.view_rect = view;
            } else {
                self.view_2d(ui, view);
            }
            return;
        };
        let (first, second) = tile_rects(view, tiling);
        let (r2, r3) = if self.view3d { (second, first) } else { (first, second) };
        // A press in the other view makes it the one in use, as clicking a window does.
        if let Some(p) = ui.input(|i| if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None }) {
            if r3.contains(p) {
                self.view3d = true;
            } else if r2.contains(p) {
                self.view3d = false;
            }
        }
        self.view_2d(ui, r2);
        self.view_3d(ui, r3);
        if self.view3d {
            self.view_rect = r3;
        }
        // The view in use has its edge lit.
        let (on, off) = if self.view3d { (r3, r2) } else { (r2, r3) };
        ui.painter().rect_stroke(off, 0.0, Stroke::new(1.0, LINE()), egui::StrokeKind::Inside);
        ui.painter().rect_stroke(on, 0.0, Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Inside);
    }

    /// Makes one side of a two-sided job the one worked on: only
    /// its shapes and toolpaths show, and what's drawn or made goes on it.
    pub(crate) fn set_active_face(&mut self, face: u8) {
        if !self.doc.job.two_sided || self.doc.active_face == face {
            return;
        }
        self.doc.active_face = face;
        if self.doc.components.iter().any(|c| c.face.is_some()) {
            self.model_dirty = true;
            self.selected_comp = self.selected_comp.filter(|i| self.doc.components.get(*i).is_some_and(|c| self.doc.component_on_side(c)));
        }
        self.selected.clear();
        self.handles_on = None;
        self.selected_tp = None;
        self.carve.sim = None;
        self.carve.floor = None;
        self.status =
            if face == 0 { crate::i18n::tr("Working on the top side.") } else { crate::i18n::tr("Working on the bottom side.") }.into();
    }

    /// Swaps the two faces of a two-sided job: what's drawn and cut on the top goes to the bottom,
    /// and the other way round, on every two-sided sheet. Each face is drawn as seen from its own
    /// side, so nothing moves on the screen but the side it's on.
    pub(crate) fn swap_faces(&mut self) {
        if !self.doc.job.two_sided {
            return;
        }
        self.checkpoint();
        let sheets: Vec<bool> = (0..self.doc.sheet_count()).map(|k| self.doc.sheet_job(k).two_sided).collect();
        let swaps = |sheet: u8| sheets.get(sheet as usize).copied().unwrap_or(false);
        for v in self.doc.vectors.iter_mut().filter(|v| swaps(v.sheet)) {
            v.each_mut(&mut |v| v.face = 1 - v.face.min(1));
        }
        for t in self.doc.toolpaths.iter_mut().filter(|t| swaps(t.sheet)) {
            t.face = 1 - t.face.min(1);
        }
        for c in &mut self.doc.components {
            c.face = c.face.map(|f| 1 - f.min(1));
        }
        self.model_dirty = true;
        self.selected.clear();
        self.handles_on = None;
        self.selected_tp = None;
        self.carve.sim = None;
        self.carve.floor = None;
        self.dirty = true;
        self.status = crate::i18n::tr("The two faces have been swapped.").into();
    }

    /// Change flip direction: the bottom side's shapes are drawn as seen once the block is turned
    /// over, so turning it the other way puts each of them half a turn round the job's middle,
    /// keeping it over the same spot of the material.
    pub(crate) fn change_flip_direction(&mut self) {
        self.checkpoint();
        let (w, h) = (self.doc.job.width, self.doc.job.height);
        for v in self.doc.vectors.iter_mut().filter(|v| v.face == 1) {
            v.each_mut(&mut |v| {
                for q in v.paths.iter_mut().flat_map(|q| q.pts.iter_mut()) {
                    *q = [w - q[0], h - q[1]];
                }
                v.prim = Prim::Free;
            });
        }
        self.doc.job.flip_around_y = !self.doc.job.flip_around_y;
        self.dirty = true;
    }

    /// The same key again goes back to one view, like a maximised window.
    pub(crate) fn tile(&mut self, tiling: crate::app::Tiling) {
        self.tiled = if self.tiled == Some(tiling) { None } else { Some(tiling) };
        self.view2d.auto_fit = true;
    }

    /// The layer drawn on and the others, in the view's bar.
    fn layer_menu(&mut self, ui: &mut Ui) {
        let name = self.doc.layers.get(self.doc.active_layer).map_or(String::new(), |l| l.name.clone());
        // One line, however long the name: the whole of it shows when asked for, and in the list.
        let shown = egui::ComboBox::from_id_salt("layer").selected_text(name.clone()).truncate().width(78.0).show_ui(ui, |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            for (i, l) in self.doc.layers.iter().enumerate() {
                ui.selectable_value(&mut self.doc.active_layer, i, l.name.as_str());
            }
        });
        shown.response.on_hover_text(name);
    }

    fn top_row(&mut self, ui: &mut Ui, top: Rect, view: Rect, two_rows: bool) {
        ui.painter().rect_filled(top, 0.0, CHROME());
        let tab_y = top.top() + 8.0;
        let two = Rect::from_min_size(pos2(top.left() + 12.0, tab_y), vec2(76.0, 22.0));
        let three = Rect::from_min_size(pos2(two.right() - 4.0, tab_y), vec2(66.0, 22.0));
        if side_tab(ui, two, crate::i18n::tr("2D View"), !self.view3d).clicked() {
            self.view3d = false;
        }
        if side_tab(ui, three, crate::i18n::tr("3D View"), self.view3d).clicked() {
            self.view3d = true;
        }
        let layer_at = pos2(three.right() + 42.0, top.top() + 6.0);
        ui.painter().line_segment([layer_at - vec2(5.0, -2.0), layer_at + vec2(-5.0, 22.0)], Stroke::new(1.0, LINE()));
        icons::paint(ui.painter(), Rect::from_min_size(layer_at, vec2(22.0, 22.0)), Icon::Layer, true);
        let mut layer_ui =
            ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(layer_at + vec2(22.0, 1.0), vec2(120.0, 24.0))));
        if self.view3d && !self.doc.levels.is_empty() {
            self.level_menu(&mut layer_ui);
        } else {
            self.layer_menu(&mut layer_ui);
        }
        // View tools, placed as in the pictures.
        let (start, tools_y) = if two_rows {
            (top.left() + 12.0, top.top() + 33.0)
        } else {
            ((top.left() + top.width() * 0.482).max(layer_at.x + 138.0), top.top() + 4.0)
        };
        let view3d = self.view3d;
        let items: [(Icon, &str, bool, bool, f32); 14] = [
            (Icon::Snap, crate::i18n::tr("Snap to grid"), true, self.view2d.snap, 27.0),
            (Icon::SnapShapes, crate::i18n::tr("Snap to shapes"), !view3d, self.view2d.snap_shapes, 27.0),
            (Icon::SnapObjects, crate::i18n::tr("Show model outlines in 2D"), true, self.shown.model2d, 27.0),
            (Icon::Grid, crate::i18n::tr("Show grid"), true, self.view2d.grid, 34.0),
            (Icon::Pan, crate::i18n::tr("Pan"), !view3d, self.tool == Tool2::Pan, 27.0),
            (Icon::ZoomBox, crate::i18n::tr("Zoom to box"), !view3d, self.tool == Tool2::ZoomBox, 27.0),
            (Icon::ZoomFit, crate::i18n::tr("Zoom to job"), true, false, 27.0),
            (Icon::ZoomSel, crate::i18n::tr("Zoom to selection"), !view3d, false, 34.0),
            (Icon::ShowVectors, crate::i18n::tr("Show shapes"), true, self.shown.vectors, 27.0),
            (Icon::ShowPaths, crate::i18n::tr("Show toolpaths"), true, self.shown.toolpaths, 34.0),
            (Icon::ShowModel, crate::i18n::tr("Show the 3D model"), true, false, 27.0),
            (Icon::Eye, crate::i18n::tr("What's shown"), true, false, 36.0),
            // The view toolbar ends with Tile Vertical, then Tile Horizontal.
            (Icon::TileSide, crate::i18n::tr("Tile Windows Vertical"), true, self.tiled == Some(crate::app::Tiling::SideBySide), 27.0),
            (Icon::TileStacked, crate::i18n::tr("Tile Windows Horizontal"), true, self.tiled == Some(crate::app::Tiling::Stacked), 27.0),
        ];
        // In a narrow window the gaps between groups close up first, so every tool stays clear of
        // the panel on the right.
        let wanted: f32 = items.iter().map(|i| i.4).sum();
        let start = if two_rows { start } else { start.min(top.right() - 8.0 - wanted).max(layer_at.x + 138.0) };
        let room = top.right() - 8.0 - start;
        let squeeze = if wanted > room { room / wanted } else { 1.0 };
        let mut x = start;
        // The view's own tools in blue, apart from the drawing and machining ones.
        icons::set_tint(Some(theme::HUE_BLUE()));
        for (i, (icon, tip, enabled, active, step)) in items.into_iter().enumerate() {
            let step = (step * squeeze).max(21.0);
            let rect = Rect::from_min_size(pos2(x, tools_y), vec2(step.min(24.0), 24.0));
            let resp = ui
                .interact(rect, ui.scope_id().with(("toolbar", i)), if enabled { Sense::click() } else { Sense::hover() })
                .on_hover_text(tip);
            if active {
                ui.painter().rect_filled(rect, 6.0, theme::ACCENT_SOFT());
            } else if enabled && resp.hovered() {
                ui.painter().rect_filled(rect, 6.0, theme::BUTTON());
            }
            icons::paint(ui.painter(), rect.shrink(1.0), icon, enabled);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, tip));
            if icon == Icon::Eye {
                icons::set_tint(None);
                egui::Popup::menu(&resp).width(270.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    self.shown_menu(ui);
                });
                icons::set_tint(Some(theme::HUE_BLUE()));
            }
            if resp.clicked() {
                match icon {
                    Icon::Snap => self.view2d.snap = !self.view2d.snap,
                    Icon::SnapShapes => self.view2d.snap_shapes = !self.view2d.snap_shapes,
                    Icon::SnapObjects => self.shown.model2d = !self.shown.model2d,
                    Icon::Grid => self.view2d.grid = !self.view2d.grid,
                    Icon::Pan => self.tool = if self.tool == Tool2::Pan { Tool2::Select } else { Tool2::Pan },
                    Icon::ZoomBox => self.tool = if self.tool == Tool2::ZoomBox { Tool2::Select } else { Tool2::ZoomBox },
                    Icon::ZoomFit => self.zoom_to_job(),
                    Icon::ZoomSel => {
                        let inner = Rect::from_min_max(view.min + vec2(25.0, 25.0), view.max - vec2(16.0, 16.0));
                        self.fit_selection(inner);
                    }
                    Icon::ShowVectors => self.shown.vectors = !self.shown.vectors,
                    Icon::ShowPaths => self.shown.toolpaths = !self.shown.toolpaths,
                    Icon::ShowModel => {
                        self.view3d = true;
                        self.carve.sim = None;
                        self.carve.anim = Anim::default();
                        self.bump_surface();
                    }
                    Icon::TileSide => self.tile(crate::app::Tiling::SideBySide),
                    Icon::TileStacked => self.tile(crate::app::Tiling::Stacked),
                    _ => {}
                }
            }
            x += step;
        }
        icons::set_tint(None);
        // A two-sided job adds two buttons: which way the block turns over, and which side is in use
        // ("Change flip direction" and "Toggle Top / Bottom Side").
        if self.doc.job.two_sided {
            // When they don't fit after the tools, they go at the end of the row above.
            let (mut x, tools_y) = if x + 7.0 + 2.0 * 27.0 > top.right() - 4.0 && two_rows {
                (top.right() - 7.0 - 2.0 * 27.0 - 4.0, top.top() + 4.0)
            } else {
                (x, tools_y)
            };
            let flip = if self.doc.job.flip_around_y { Icon::FlipAroundY } else { Icon::FlipAroundX };
            let side = if self.doc.active_face == 0 { Icon::SideTop } else { Icon::SideBottom };
            for (i, (icon, tip)) in [(flip, crate::i18n::tr("Change flip direction")), (side, crate::i18n::tr("Toggle Top / Bottom Side"))]
                .into_iter()
                .enumerate()
            {
                let rect = Rect::from_min_size(pos2(x + 7.0, tools_y), vec2(24.0, 24.0));
                let resp = ui.interact(rect, ui.scope_id().with(("sides", i)), Sense::click()).on_hover_text(tip);
                if resp.hovered() {
                    ui.painter().rect_filled(rect, 6.0, theme::BUTTON());
                }
                icons::paint(ui.painter(), rect.shrink(1.0), icon, true);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
                if resp.clicked() {
                    if i == 0 {
                        self.change_flip_direction();
                    } else {
                        self.set_active_face(1 - self.doc.active_face);
                    }
                }
                x += 27.0;
            }
        }
    }

    // ----- Floating windows -----

    fn windows(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.dim_editor(&ctx);
        self.keep_template_window(&ctx);
        self.op_windows(&ctx);
        self.recalc_window(&ctx);
        self.no_go_window(&ctx);
        self.inlay_window(&ctx);
        if self.tool_list.open {
            self.tool_list(&ctx);
        }
        if self.time_open {
            let mut open = true;
            egui::Window::new(crate::i18n::tr("Machining Time")).open(&mut open).collapsible(false).resizable(false).show(&ctx, |ui| {
                let mut total = 0.0;
                let rapid = self.usual_rapid();
                for t in self.doc.toolpaths.iter().filter(|t| t.visible && self.doc.toolpath_on_side(t)) {
                    let s = self.toolpath_seconds(t, rapid);
                    total += s;
                    ui.label(format!("{}: {}", t.op.name, duration(s)));
                }
                ui.separator();
                bold(ui, &tf!("Visible toolpaths: {}", duration(total)));
                // Optimised groups go in the file in a shorter order: the time that order takes.
                let chosen: Vec<&Toolpath> = self.doc.toolpaths.iter().filter(|t| t.visible && self.doc.toolpath_on_side(t)).collect();
                if let Some(list) = self.optimized_for_output(&chosen) {
                    let optimised: f64 = list.iter().map(|t| self.toolpath_seconds(t, rapid)).sum();
                    bold(ui, &tf!("In the optimised order: {}", duration(optimised)));
                    if total - optimised >= 1.0 {
                        ui.label(RichText::new(tf!("{} saved by the optimised groups.", duration(total - optimised))).color(theme::ACCENT));
                    }
                }
                match self.machine_in_use().filter(|_| self.machine_rates().is_some()) {
                    Some(m) => ui.label(RichText::new(tf!("An estimate for {}: its fast moves, fastest cut and acceleration, slowing down for each turn.", m.name)).size(11.5)),
                    None => ui.label(RichText::new(crate::i18n::tr("An estimate: cutting and lifting count double, and fast moves go at 100 mm/s. For your machine's own speeds and acceleration, choose it in CNC machines.")).size(11.5)),
                };
            });
            self.time_open = open;
        }
        if self.about_open {
            let mut open = true;
            egui::Window::new(crate::i18n::tr("About Burin")).open(&mut open).collapsible(false).resizable(false).show(&ctx, |ui| {
                // The version, then how the 3D view is drawn.
                let drawing = crate::startup::drawing_name(&crate::startup::graphics_line(), crate::platform::WEB);
                ui.label(RichText::new(tf!("Burin {} ({})", env!("CARGO_PKG_VERSION"), drawing)).strong().size(16.0));
                ui.label(crate::i18n::tr("Design, model and cut for CNC carving."));
                ui.label(RichText::new(crate::i18n::tr("Free software under the GNU GPL, version 3 or later.")).color(theme::MUTED()));
                ui.hyperlink_to("burin.cc", "https://burin.cc");
                ui.add_space(4.0);
                ui.label(crate::i18n::tr("Check every machine file in a simulator or above the material before cutting."));
            });
            self.about_open = open;
        }
        if let Some(text) = self.message.clone() {
            egui::Window::new("Burin").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(
                &ctx,
                |ui| {
                    ui.label(text);
                    ui.vertical_centered(|ui| {
                        if primary(ui, "OK", 74.0).clicked() {
                            self.message = None;
                        }
                    });
                },
            );
        }
    }
}

pub(crate) fn duration(seconds: f64) -> String {
    let s = seconds.round() as u64;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// A small slab of wood, used as the picture in several panels.
/// A point on the top of the wood block: 0,0 is the job's bottom left corner, 1,1 its top right.
pub(crate) fn wood_top_point(r: Rect, u: f32, v: f32) -> egui::Pos2 {
    let c = r.center();
    let (w, h) = (r.width() * 0.46, r.height() * 0.36);
    let (bottom_left, bottom_right) = (c + vec2(-w, h * 0.1), c + vec2(w * 0.55, h * 0.1));
    let (top_left, top_right) = (c + vec2(-w * 0.55, -h), c + vec2(w, -h));
    let low = bottom_left.lerp(bottom_right, u);
    let high = top_left.lerp(top_right, u);
    low.lerp(high, v)
}

/// The material as a slab, coloured like the logo's block: a gold top face on orange sides, with a
/// dark brown outline. Burin's own picture of the job, wherever the material is shown small.
pub(crate) fn wood_block(p: &egui::Painter, r: Rect) {
    let c = r.center();
    let (w, h) = (r.width() * 0.46, r.height() * 0.36);
    let top = vec![c + vec2(-w * 0.55, -h), c + vec2(w, -h), c + vec2(w * 0.55, h * 0.1), c + vec2(-w, h * 0.1)];
    let side = vec![c + vec2(-w, h * 0.1), c + vec2(w * 0.55, h * 0.1), c + vec2(w * 0.55, h), c + vec2(-w, h)];
    let end = vec![c + vec2(w * 0.55, h * 0.1), c + vec2(w, -h), c + vec2(w, h * 0.1), c + vec2(w * 0.55, h)];
    let edge = Stroke::new(1.0, Color32::from_rgb(90, 28, 0));
    p.add(Shape::convex_polygon(side, Color32::from_rgb(255, 122, 0), edge));
    p.add(Shape::convex_polygon(end, Color32::from_rgb(224, 74, 0), edge));
    p.add(Shape::convex_polygon(top, Color32::from_rgb(255, 180, 0), edge));
}

/// Where the machine's zero is, on the slab: a white crosshair in a ring.
pub(crate) fn zero_marker(p: &egui::Painter, at: egui::Pos2) {
    let white = Stroke::new(1.4, Color32::WHITE);
    p.circle_stroke(at, 4.0, white);
    p.line_segment([at - vec2(7.0, 0.0), at + vec2(7.0, 0.0)], white);
    p.line_segment([at - vec2(0.0, 7.0), at + vec2(0.0, 7.0)], white);
}

/// The two halves of the view area, the first one for the view in use, with a small gap between.
pub(crate) fn tile_rects(view: Rect, tiling: crate::app::Tiling) -> (Rect, Rect) {
    let gap = TILE_GAP / 2.0;
    match tiling {
        crate::app::Tiling::SideBySide => {
            let mid = view.center().x;
            (Rect::from_min_max(view.min, pos2(mid - gap, view.bottom())), Rect::from_min_max(pos2(mid + gap, view.top()), view.max))
        }
        crate::app::Tiling::Stacked => {
            let mid = view.center().y;
            (Rect::from_min_max(view.min, pos2(view.right(), mid - gap)), Rect::from_min_max(pos2(view.left(), mid + gap), view.max))
        }
    }
}

/// Space between two tiled views, in points.
const TILE_GAP: f32 = 4.0;

/// The icon for a group of keyboard shortcuts.
fn section_icon(section: &str) -> Icon {
    match section {
        "Files" => Icon::Doc,
        "Shapes" => Icon::Circle,
        "Editing" => Icon::Edit,
        "Groups" => Icon::Group,
        "Pieces" => Icon::MakePiece,
        "Mirror and turn" => Icon::Mirror,
        "Tools" => Icon::Tools,
        _ => Icon::ViewFit,
    }
}

/// A key drawn as a key cap: a raised top over a darker edge.
fn key_cap(ui: &mut Ui, text: &str, waiting: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(128.0, 22.0), Sense::click());
    let p = ui.painter();
    let edge = if waiting { ACCENT } else { LINE() };
    if text.is_empty() {
        p.rect_stroke(r.shrink(1.0), 5.0, Stroke::new(1.0, LINE()), StrokeKind::Inside);
        p.text(r.center(), Align2::CENTER_CENTER, "–", FontId::proportional(12.0), MUTED());
    } else {
        p.rect_filled(r, 5.0, edge);
        let top = Rect::from_min_max(r.min, r.max - vec2(0.0, 3.0));
        p.rect(
            top,
            5.0,
            if waiting {
                theme::ACCENT_SOFT()
            } else if resp.hovered() {
                theme::BUTTON_HOVER()
            } else {
                theme::BUTTON()
            },
            Stroke::new(1.0, edge),
            StrokeKind::Inside,
        );
        p.text(top.center(), Align2::CENTER_CENTER, text, FontId::proportional(12.0), TEXT());
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    resp
}

/// A small drawing of the window in the dark or light look, to pick by its look.
fn look_tile(ui: &mut Ui, light: bool, name: &str, chosen: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(96.0, 74.0), Sense::click());
    let p = ui.painter();
    let shot = Rect::from_min_size(r.min + vec2(4.0, 4.0), vec2(r.width() - 8.0, 48.0));
    let (ground, panel, sheet, text) = if light {
        (
            Color32::from_rgb(244, 236, 220),
            Color32::from_rgb(230, 218, 196),
            Color32::from_rgb(255, 252, 245),
            Color32::from_rgb(70, 60, 50),
        )
    } else {
        (Color32::from_rgb(30, 36, 44), Color32::from_rgb(40, 47, 57), Color32::from_rgb(250, 248, 244), Color32::from_rgb(220, 224, 230))
    };
    if chosen {
        p.rect(r, 8.0, theme::ACCENT_SOFT(), Stroke::new(1.5, ACCENT), StrokeKind::Inside);
    } else if resp.hovered() {
        p.rect_filled(r, 8.0, theme::BUTTON_HOVER());
    }
    p.rect(shot, 4.0, ground, Stroke::new(1.0, LINE()), StrokeKind::Inside);
    p.rect_filled(Rect::from_min_size(shot.min, vec2(shot.width(), 7.0)), 3.0, panel);
    p.circle_filled(shot.min + vec2(6.0, 3.5), 2.0, ACCENT);
    let side = Rect::from_min_size(shot.min + vec2(2.0, 9.0), vec2(22.0, shot.height() - 11.0));
    p.rect_filled(side, 2.0, panel);
    for k in 0..3 {
        let y = side.top() + 6.0 + k as f32 * 9.0;
        p.line_segment([pos2(side.left() + 4.0, y), pos2(side.right() - 4.0, y)], Stroke::new(1.5, text));
    }
    let page = Rect::from_min_max(pos2(side.right() + 5.0, side.top() + 2.0), shot.max - vec2(5.0, 4.0));
    p.rect_filled(page, 1.0, sheet);
    p.circle_stroke(page.center(), 8.0, Stroke::new(1.2, ACCENT));
    let colour = if chosen { TEXT() } else { MUTED() };
    p.text(pos2(r.center().x, r.bottom() - 10.0), Align2::CENTER_CENTER, name, FontId::proportional(11.5), colour);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, chosen, name));
    resp
}

/// The place a box keeps its sum in, for one field of a shape's form.
fn slot<'a>(sums: &'a mut std::collections::BTreeMap<String, String>, key: &str) -> &'a mut String {
    sums.entry(key.to_string()).or_default()
}

/// What a shortcut check needs: the context, the keys as the person set them, and an action
/// chosen in the command search (which counts as its key pressed).
struct KeyPress {
    ctx: egui::Context,
    keys: crate::keys::Keys,
    forced: Option<Action>,
}

impl KeyPress {
    fn fired(&self, action: Action) -> bool {
        self.forced == Some(action) || self.ctx.input(|i| self.keys.fired(action, i))
    }

    fn pressed(&self, key: egui::Key) -> bool {
        self.ctx.input(|i| i.key_pressed(key))
    }
}

/// What an allowance is left on: decides what "bigger" and "smaller" mean.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum AllowanceOn {
    /// A profile outside a part: the part keeps the allowance.
    Part,
    /// A profile inside: the hole.
    Hole,
    /// A profile on the line.
    Line,
    /// A pocket's walls.
    Pocket,
    /// A 3D roughing: over the model.
    Model,
}

/// What an allowance does, in plain words.
pub(crate) fn allowance_says(v: f64, on: AllowanceOn, unit: &str) -> String {
    let n = |x: f64| toolpath::trim((x.abs() * 10_000.0).round() / 10_000.0);
    if v.abs() < crate::geom::NIL {
        return crate::i18n::tr("No allowance: cut to the size drawn.").to_string();
    }
    let (one, two) = (n(v), n(2.0 * v));
    if v > 0.0 {
        match on {
            AllowanceOn::Part => {
                tf!("{} {} left on the wall: the part comes out {} {} bigger across, for a finishing pass.", one, unit, two, unit)
            }
            AllowanceOn::Hole => {
                tf!("{} {} left on the wall: the hole comes out {} {} smaller across, for a finishing pass.", one, unit, two, unit)
            }
            AllowanceOn::Pocket => {
                tf!("{} {} left on the walls: the pocket comes out {} {} smaller across, for a finishing pass.", one, unit, two, unit)
            }
            AllowanceOn::Line => tf!("The tool keeps {} {} away from the line.", one, unit),
            AllowanceOn::Model => tf!("{} {} left over the model, for the finishing pass.", one, unit),
        }
    } else {
        match on {
            AllowanceOn::Part => {
                tf!("{} {} past the line: the part comes out {} {} smaller across (for a tight fit).", one, unit, two, unit)
            }
            AllowanceOn::Hole => {
                tf!("{} {} past the line: the hole comes out {} {} bigger across (for an easy fit).", one, unit, two, unit)
            }
            AllowanceOn::Pocket => {
                tf!("{} {} past the line: the pocket comes out {} {} bigger across (for an easy fit).", one, unit, two, unit)
            }
            AllowanceOn::Line => tf!("The tool goes {} {} past the line.", one, unit),
            AllowanceOn::Model => tf!("{} {} cut into the model.", one, unit),
        }
    }
}

/// The allowance box: its value (a number or a sum), and what it does, with a picture.
pub(crate) fn allowance_box(ui: &mut Ui, value: &mut f64, formula: &mut String, on: AllowanceOn, unit: &str) -> bool {
    let says = allowance_says(*value, on, unit);
    let boxed = ui.scope(|ui| labelled_formula(ui, crate::i18n::tr("Allowance"), 0.0, value, formula, 50.0, unit));
    let changed = boxed.inner;
    boxed.response.on_hover_text(&says);
    // With none, the box alone (its tip says so); with some, what it does to the part, in sight.
    if value.abs() >= crate::geom::NIL {
        // The part (or hole, pocket, line, model) in wood, the line drawn dashed, the cut solid.
        let pic = Pic::Allowance { on, more: *value > 0.0 };
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(60.0, 60.0), Sense::hover());
            ui.painter().rect_filled(r, 6.0, CARD());
            draw_pic(ui.painter(), r.shrink(5.0), pic, ACCENT);
            ui.add(egui::Label::new(RichText::new(says).size(11.5).color(MUTED())).wrap());
        });
        allowance_key(ui);
    }
    changed
}

/// What a toolpath's allowance is left on, for the kinds that have one.
pub(crate) fn allowance_on(op: &toolpath::Op) -> Option<AllowanceOn> {
    use toolpath::OpKind;
    Some(match op.kind {
        OpKind::Profile => match op.side {
            Side::Outside => AllowanceOn::Part,
            Side::Inside => AllowanceOn::Hole,
            Side::On => AllowanceOn::Line,
        },
        OpKind::Pocket => AllowanceOn::Pocket,
        OpKind::Rough3D => AllowanceOn::Model,
        _ => return None,
    })
}

/// An allowance as a short signed value: "+0.5 mm", "-0.2 mm".
pub(crate) fn allowance_short(v: f64, unit: &str) -> String {
    format!("{}{} {}", if v > 0.0 { "+" } else { "-" }, toolpath::trim((v.abs() * 10_000.0).round() / 10_000.0), unit)
}

/// The key under an allowance picture: each colour with what it stands for.
fn allowance_key(ui: &mut Ui) {
    let ink = Color32::from_rgb(20, 20, 24);
    // Each colour and its word stay together when the line wraps.
    let entry = |ui: &mut Ui, t: &str, draw: &dyn Fn(&egui::Painter, Rect)| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            let (r, _) = ui.allocate_exact_size(vec2(18.0, 12.0), Sense::hover());
            draw(ui.painter(), r);
            ui.label(RichText::new(t).size(10.5).color(TEXT()));
        });
    };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        entry(ui, crate::i18n::tr("material"), &|p, r| {
            p.rect(r.shrink2(vec2(2.0, 1.0)), 1.0, ALLOWANCE_WOOD, Stroke::new(1.0, Color32::from_rgb(150, 105, 62)), StrokeKind::Inside);
        });
        entry(ui, crate::i18n::tr("line drawn"), &|p, r| {
            let pts = [r.left_center(), r.right_center()];
            p.extend(Shape::dashed_line(&pts, Stroke::new(3.0, ink), 3.5, 2.5));
            p.extend(Shape::dashed_line(&pts, Stroke::new(1.4, Color32::WHITE), 3.5, 2.5));
        });
        entry(ui, crate::i18n::tr("cut"), &|p, r| {
            p.line_segment([r.left_center(), r.right_center()], Stroke::new(3.6, ink));
            p.line_segment([r.left_center(), r.right_center()], Stroke::new(2.2, ALLOWANCE_CUT));
        });
        entry(ui, crate::i18n::tr("tool"), &|p, r| {
            p.circle(r.center(), 4.5, ALLOWANCE_TOOL, Stroke::new(1.2, ink));
        });
    });
}
