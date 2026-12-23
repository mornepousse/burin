//! The left panel's drawing forms: choosing a form, the shape forms and their size and place fields.

use super::bitmap::trace_form::trace_form;
use super::spellcheck::Spelling;
use crate::fonts::Margin;
use crate::geom;
use crate::project::{DrawForm, DrawKind};
use crate::ui::drawing::curvetextform;
use crate::ui::icons::{self, Icon};
use crate::ui::theme::{ACCENT, MUTED, TEXT};
use crate::ui::*;
use egui::{vec2, RichText, Sense, TextEdit, Ui};

impl ShapeForms {
    fn draw_form_size(&mut self, work: &Work, spelling: &mut Spelling, ui: &mut Ui, f: &mut DrawForm, unit: &str) {
        match f.kind {
            DrawKind::Circle => self.circle_size_fields(ui, f, unit),
            DrawKind::Ellipse => ellipse_size_fields(ui, f, unit),
            DrawKind::Rect => rect_size_fields(ui, f, unit),
            DrawKind::Polygon => polygon_size_fields(ui, f, unit),
            DrawKind::Star => star_size_fields(ui, f, unit),
            DrawKind::Spiral => spiral_size_fields(ui, f, unit),
            DrawKind::Arc => arc_size_fields(ui, f, unit),
            DrawKind::Text => spelling.text_fields(work, ui, f, unit),
            DrawKind::Code => crate::ui::drawing::codes::code_size_fields(work, ui, f, unit),
            _ => {}
        }
    }

    fn circle_size_fields(&mut self, ui: &mut Ui, f: &mut DrawForm, unit: &str) {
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
}

impl Spelling {
    /// The text's box, its style and height, filling a chosen shape, and its margin.
    fn text_fields(&mut self, work: &Work, ui: &mut Ui, f: &mut DrawForm, unit: &str) {
        ui.add(TextEdit::multiline(&mut f.text).desired_rows(2).desired_width(f32::INFINITY));
        self.check_spelling(ui, &mut f.text);
        crate::ui::drawing::fontpick::style_picker(ui, &mut f.text_style, &f.text);
        // Flush left, as the style's rows above it.
        labelled_formula(
            ui,
            crate::i18n::tr("Height"),
            crate::ui::theme::LABEL_AUTO,
            &mut f.text_height,
            slot(&mut f.formulas, "text_height"),
            54.0,
            unit,
        );
        // Filling a shape: the selected shapes that aren't this text.
        let target = geom::bbox(
            work.doc
                .vectors
                .iter()
                .filter(|v| work.selection.shapes.contains(&v.id()) && Some(v.id()) != f.editing && !v.prim().is_text())
                .flat_map(|v| v.paths.iter()),
        );
        fit_text_row(ui, f, target);
        ui.label(crate::i18n::tr("Margin Size"));
        text_margin_pills(ui, f);
        ui.checkbox(&mut f.spread_letters, crate::i18n::tr("Spread the letters to the width"));
    }
}

impl App {
    /// Opens the tool the one selected shape was drawn with (or looks drawn with), to change it.
    /// False when it is not a shape a tool can change.
    pub(crate) fn edit_selected_shape(&mut self) -> bool {
        if self.work.selection.shapes.len() == 1 && self.shape_windows.ask_for_its_font(&self.work, self.work.selection.shapes[0]) {
            return true;
        }
        if let Some(id) = curvetextform::chosen_curve_text(&self.work) {
            self.open_curve_text(id);
            return true;
        }
        let Some(kind) = selected_shape_tool(&self.work) else { return false };
        self.start_draw(kind);
        true
    }

    pub(crate) fn start_draw(&mut self, kind: DrawKind) {
        self.drawing.in_hand.tool = Tool2::Select;
        let mut form = DrawForm::new(kind, &self.work.doc.job);
        form.use_dia = self.shape_forms.circle_use_dia;
        // As last left, in a job of this unit: 50 mm aren't 50 inches.
        let units = self.work.doc.job.units;
        if let Some((_, last)) = self.shape_forms.draw_memory.iter().find(|(u, m)| *u == units && m.kind == kind) {
            form.take_settings(&last.clone());
        }
        // With one shape of this kind selected, the tool edits it rather than making another.
        let chosen = match self.work.selection.shapes.as_slice() {
            [only] => self.work.doc.vectors.iter().find(|v| v.id() == *only),
            _ => None,
        };
        // A text keeps the shapes chosen before it: it can be fitted into them. A new shape
        // keeps their box, to be placed from it.
        let editing = chosen.is_some_and(|v| form.load_shape(v));
        if editing {
            self.work.doc.shape_formulas.into_form(&mut form);
        }
        if !editing {
            form.reference = geom::bbox(self.work.chosen_vectors().flat_map(|v| v.paths.iter()));
            if kind != DrawKind::Text {
                self.work.selection.shapes.clear();
            }
        }
        self.drawing.in_hand.form = LeftForm::Draw(form);
        self.layout.show_drawing();
        self.shape_forms.last_draw = Some(kind);
    }

    pub(crate) fn left_form(&mut self, ui: &mut Ui) {
        match self.drawing.in_hand.form.clone() {
            LeftForm::Draw(f) => self.draw_form(ui, f),
            LeftForm::Xform(f) => self.xform_form(ui, f),
            LeftForm::Shape(f) => self.shape_form(ui, f),
            LeftForm::Trace(f) => trace_form(&mut self.drawing, &mut self.work, &mut self.layout, ui, *f),
            LeftForm::Relief(f) => self.relief_form_ui(ui, *f),
            _ => {}
        }
    }

    fn draw_form(&mut self, ui: &mut Ui, mut f: DrawForm) {
        if matches!(f.kind, DrawKind::Polyline | DrawKind::Curve) {
            self.drawing.in_hand.line_form(&mut self.work, &self.drawing.view2d, ui, f);
            return;
        }
        let edited = f.editing.and_then(|id| self.work.doc.vectors.iter().find(|v| v.id() == id));
        let editing = edited.is_some();
        // Turned, moved or undone while its form is open: the form goes by what it is now.
        if let Some(v) = edited.filter(|v| *v.prim() != *f.loaded) {
            f.load_shape(v);
        }
        let closing = draw_form_head(ui, f.kind, editing);
        let unit = self.work.doc.job.unit();
        if f.kind == DrawKind::Code {
            self.shape_windows.codes.code_preview(ui, &f.code);
            card(ui, |ui| self.shape_windows.codes.code_text_fields(ui, &mut f.code));
        } else {
            shape_preview(ui, &f);
        }
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            draw_form_place(&mut self.work, ui, &mut f);
            ui.add_space(4.0);
            if f.kind == DrawKind::Text {
                icon_caps(ui, Icon::Text, crate::i18n::tr("Text"));
            } else {
                icon_caps(ui, Icon::Measure, crate::i18n::tr("Size"));
            }
            self.shape_forms.draw_form_size(&self.work, &mut self.shape_windows.spelling, ui, &mut f, unit);
            if editing {
                put_back_row(ui, &mut f);
            }
        });
        let mut to_points = false;
        if editing && !matches!(f.kind, DrawKind::Text | DrawKind::Code) {
            to_points = worded_button(ui, true, Icon::Nodes, crate::i18n::tr("Edit its points"))
                .on_hover_text(crate::i18n::tr("Closes this form and shows the shape's points, to move, add or take away (N)."))
                .clicked();
        }
        draw_form_hint(ui, editing);
        if to_points {
            self.drawing.in_hand.form_to_nodes(&mut self.work);
            return;
        }
        self.draw_form_keep(ui, f, closing);
    }

    /// Keeps the typed values for the next time this kind of shape is drawn, then applies them.
    /// `closing`: the cross at the form's top was clicked.
    fn draw_form_keep(&mut self, ui: &mut Ui, mut f: DrawForm, closing: bool) {
        let same_kind = matches!(&self.drawing.in_hand.form, LeftForm::Draw(now) if now.kind == f.kind);
        if same_kind {
            if let LeftForm::Draw(now) = &self.drawing.in_hand.form {
                f.points.clone_from(&now.points);
            }
            // Kept for the next time this kind of shape is drawn.
            let units = self.work.doc.job.units;
            self.shape_forms.draw_memory.retain(|(u, m)| !(*u == units && m.kind == f.kind));
            self.shape_forms.draw_memory.push((units, f.clone()));
            self.drawing.in_hand.form = LeftForm::Draw(f);
        }
        if form_buttons(&mut self.drawing, ui, crate::i18n::tr("Apply"), closing) {
            self.drawing.apply_draw(&mut self.work, &mut self.shape_windows.codes);
        }
    }
}

/// The tool that can change the one selected shape, if there is one.
pub(in crate::ui) fn selected_shape_tool(work: &Work) -> Option<DrawKind> {
    let [only] = work.selection.shapes.as_slice() else { return None };
    let v = work.doc.vectors.iter().find(|v| v.id() == *only)?;
    let mut kinds = DrawForm::kind_of(v).into_iter().chain([DrawKind::Circle, DrawKind::Ellipse, DrawKind::Rect]);
    kinds.find(|k| DrawForm::new(*k, &work.doc.job).load_shape(v))
}

/// Where the shape goes: the starting point of a text, or X and Y of the chosen point of the
/// shape's box.
fn draw_form_place(work: &mut Work, ui: &mut Ui, f: &mut DrawForm) {
    let zero = work.doc.job.origin();
    if f.kind == DrawKind::Text {
        text_start_fields(ui, f, zero);
        return;
    }
    // X and Y place the chosen point of the shape's box (a corner, the middle of a
    // side, or the middle), counted from the job's zero or from the same point of
    // the other selected shapes. The shape is still kept by its middle.
    let reach = f.prim().and_then(|p| geom::bbox(&p.paths()));
    let others = geom::bbox(work.chosen_vectors().filter(|v| Some(v.id()) != f.editing).flat_map(|v| v.paths.iter()));
    let base = others.or(f.reference).map(|(lo, hi)| f.anchor.of_box(lo, hi));
    if base.is_none() {
        f.relative = false;
    }
    ui.horizontal(|ui| {
        icon_caps(ui, Icon::Move, crate::i18n::tr("Placed by"));
        ui.add_space(12.0);
        crate::ui::panels::anchor_grid(ui, &mut f.anchor, crate::i18n::tr("Placed by"));
    });
    let choices = [(Some(Pic::MoveTo), crate::i18n::tr("From the job's zero")), (Some(Pic::MoveBy), crate::i18n::tr("From the selection"))];
    if let Some(k) = pictured_pills(ui, &choices, usize::from(f.relative)) {
        f.relative = k == 1 && base.is_some();
        if k == 1 && base.is_none() {
            work.notices.status = crate::i18n::tr("Select the shape to measure from first, then draw.").into();
        }
    }
    let off = reach.map_or([0.0, 0.0], |(lo, hi)| {
        let a = f.anchor.of_box(lo, hi);
        [a[0] - f.c[0], a[1] - f.c[1]]
    });
    let from = if f.relative { base.unwrap_or([0.0, 0.0]) } else { zero };
    let mut at = [f.c[0] + off[0] - from[0], f.c[1] + off[1] - from[1]];
    let typed = place_boxes(ui, f, &mut at);
    if typed {
        f.c = [at[0] + from[0] - off[0], at[1] + from[1] - off[1]];
    }
}

/// Where a text starts, from the job's zero.
fn text_start_fields(ui: &mut Ui, f: &mut DrawForm, zero: [f64; 2]) {
    icon_caps(ui, Icon::Move, crate::i18n::tr("Starts at"));
    ui.horizontal(|ui| {
        ui.label("X");
        number_from(ui, &mut f.c[0], zero[0], 54.0);
        ui.add_space(4.0);
        ui.label("Y");
        number_from(ui, &mut f.c[1], zero[1], 54.0);
    });
}

/// The X and Y boxes of a shape's place. Says whether one was typed in.
fn place_boxes(ui: &mut Ui, f: &mut DrawForm, at: &mut [f64; 2]) -> bool {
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
    typed
}

/// The place a box keeps its sum in, for one field of a shape's form.
fn slot<'a>(sums: &'a mut std::collections::BTreeMap<String, String>, key: &str) -> &'a mut String {
    sums.entry(key.to_string()).or_default()
}

/// The shape's icon and name at the head of its form, and whether a shape is being changed.
/// Whether its cross was clicked.
fn draw_form_head(ui: &mut Ui, kind: DrawKind, editing: bool) -> bool {
    let (icon, name) = match kind {
        DrawKind::Circle => (Icon::Circle, crate::i18n::tr("Circle")),
        DrawKind::Ellipse => (Icon::Ellipse, crate::i18n::tr("Ellipse")),
        DrawKind::Rect => (Icon::Rect, crate::i18n::tr("Rectangle")),
        DrawKind::Polygon => (Icon::Polygon, crate::i18n::tr("Polygon")),
        DrawKind::Star => (Icon::Star, crate::i18n::tr("Star")),
        DrawKind::Polyline => (Icon::Lines, crate::i18n::tr("Lines")),
        DrawKind::Arc => (Icon::Arc, crate::i18n::tr("Arc")),
        DrawKind::Curve => (Icon::Curve, crate::i18n::tr("Curve")),
        DrawKind::Spiral => (Icon::Spiral, crate::i18n::tr("Spiral")),
        DrawKind::Text => (Icon::Text, crate::i18n::tr("Text")),
        DrawKind::Code => (Icon::Code, crate::i18n::tr("Code")),
    };
    head_with_close(ui, |ui| {
        let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
        icons::paint(ui.painter(), r, icon, true);
        bold_sized(ui, name, 15.0, TEXT());
        if editing {
            ui.label(RichText::new(crate::i18n::tr("changing it")).size(11.0).color(ACCENT));
        }
    })
}

fn ellipse_size_fields(ui: &mut Ui, f: &mut DrawForm, unit: &str) {
    labelled_formula(ui, crate::i18n::tr("Across"), 54.0, &mut f.rx, slot(&mut f.formulas, "rx"), 54.0, unit);
    labelled_formula(ui, crate::i18n::tr("Up"), 54.0, &mut f.ry, slot(&mut f.formulas, "ry"), 54.0, unit);
}

fn rect_size_fields(ui: &mut Ui, f: &mut DrawForm, unit: &str) {
    labelled_formula(ui, crate::i18n::tr("Width"), 54.0, &mut f.w, slot(&mut f.formulas, "w"), 54.0, unit);
    labelled_formula(ui, crate::i18n::tr("Height"), 54.0, &mut f.h, slot(&mut f.formulas, "h"), 54.0, unit);
    labelled_formula(ui, crate::i18n::tr("Rounded corners"), 54.0, &mut f.corner, slot(&mut f.formulas, "corner"), 54.0, unit);
}

fn polygon_size_fields(ui: &mut Ui, f: &mut DrawForm, unit: &str) {
    labelled_formula(ui, crate::i18n::tr("Radius"), 54.0, &mut f.r, slot(&mut f.formulas, "r"), 54.0, unit);
    labelled_count(ui, crate::i18n::tr("Sides"), 54.0, &mut f.sides, 54.0);
    // The length of one side, which sets the radius for the number of sides.
    let mut side = DrawForm::side_of(f.r, f.sides);
    if labelled(ui, crate::i18n::tr("Side length"), 54.0, &mut side, 54.0, unit) && side > 0.0 {
        f.r = DrawForm::radius_for_side(side, f.sides);
        f.formulas.remove("r");
    }
}

fn star_size_fields(ui: &mut Ui, f: &mut DrawForm, unit: &str) {
    labelled_formula(ui, crate::i18n::tr("Tips at"), 54.0, &mut f.r, slot(&mut f.formulas, "r"), 54.0, unit);
    labelled_formula(ui, crate::i18n::tr("Hollows at"), 54.0, &mut f.inner, slot(&mut f.formulas, "inner"), 54.0, unit);
    labelled_count(ui, crate::i18n::tr("Points"), 54.0, &mut f.sides, 54.0);
}

fn spiral_size_fields(ui: &mut Ui, f: &mut DrawForm, unit: &str) {
    labelled_formula(ui, crate::i18n::tr("Radius"), 54.0, &mut f.r, slot(&mut f.formulas, "r"), 54.0, unit);
    labelled_formula(ui, crate::i18n::tr("Turns"), 54.0, &mut f.turns, slot(&mut f.formulas, "turns"), 54.0, "");
}

fn arc_size_fields(ui: &mut Ui, f: &mut DrawForm, unit: &str) {
    labelled_formula(ui, crate::i18n::tr("Radius"), 54.0, &mut f.r, slot(&mut f.formulas, "r"), 54.0, unit);
    let degrees = crate::i18n::tr("degrees");
    labelled_formula(ui, crate::i18n::tr("Starts at angle"), 54.0, &mut f.start, slot(&mut f.formulas, "start"), 54.0, degrees);
    labelled_formula(ui, crate::i18n::tr("Goes round"), 54.0, &mut f.sweep, slot(&mut f.formulas, "sweep"), 54.0, degrees);
}

/// Of a shape turned or stretched since it was drawn: that it is, and putting it back straight.
fn put_back_row(ui: &mut Ui, f: &mut DrawForm) {
    if f.by.is_none() {
        return;
    }
    ui.add_space(4.0);
    icon_caps(ui, Icon::Rotate, crate::i18n::tr("Turned or stretched"));
    let text = crate::i18n::tr("It stays turned and stretched as it is when you change it here.");
    ui.add(egui::Label::new(RichText::new(text).size(11.5).color(MUTED())).wrap());
    if worded_button(ui, true, Icon::Undo, crate::i18n::tr("Put it back straight"))
        .on_hover_text(crate::i18n::tr("Press Apply to keep it straight, as it was drawn at first."))
        .clicked()
    {
        f.by = geom::Linear::NONE;
    }
}

/// The button that fits the text into the chosen shape, and the share of it the text fills.
fn fit_text_row(ui: &mut Ui, f: &mut DrawForm, target: Option<(geom::P, geom::P)>) {
    ui.horizontal_wrapped(|ui| {
        let fit = ui
            .add_enabled(target.is_some(), egui::Button::new(crate::i18n::tr("Fit to Selected Shape")))
            .on_disabled_hover_text(crate::i18n::tr("Select the shape to fill first."));
        // The box and its unit go to the next line together, never apart.
        ui.horizontal(|ui| {
            number(ui, &mut f.fill_percent, 40.0);
            ui.label("%");
        });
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
                f.by = geom::Linear::NONE;
            }
        }
    });
}

fn text_margin_pills(ui: &mut Ui, f: &mut DrawForm) {
    let margins = [Margin::None, Margin::Normal, Margin::Wide];
    let at = margins.iter().position(|m| *m == f.text_margin).unwrap_or(1);
    if let Some(k) = pictured_pills(
        ui,
        &[
            (Some(Pic::MarginNone), crate::i18n::tr_in("margin", "None")),
            (Some(Pic::MarginNormal), crate::i18n::tr("Normal")),
            (Some(Pic::MarginWide), crate::i18n::tr("Wide")),
        ],
        at,
    ) {
        f.text_margin = margins[k];
    }
}

/// What the form says about changing shapes, and about leaving it.
fn draw_form_hint(ui: &mut Ui, editing: bool) {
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
                egui::Label::new(RichText::new(crate::i18n::tr("A right click on the sheet leaves the form.")).size(11.5).color(MUTED()))
                    .wrap(),
            );
        });
    });
}

/// Whether Enter applies the open form this frame. Not while a
/// value typed during a drag is being finished with Enter; in a text of several lines Enter
/// starts a new line, so there Ctrl+Enter applies.
pub(super) fn enter_applies(board: &DrawingBoard, ui: &Ui) -> bool {
    if matches!(
        board.view2d.drag,
        crate::ui::drawing::types::Drag::Move { .. }
            | crate::ui::drawing::types::Drag::Rotate { .. }
            | crate::ui::drawing::types::Drag::Scale { .. }
            | crate::ui::drawing::types::Drag::Node { .. }
    ) {
        return false;
    }
    let multiline = matches!(&board.in_hand.form, LeftForm::Draw(f) if matches!(f.kind, DrawKind::Text | DrawKind::Code))
        && ui.ctx().text_edit_focused();
    ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift && !i.modifiers.alt && (i.modifiers.command || !multiline))
}

/// The Apply and Close buttons at a form's foot: whether it is applied. `closing`: the cross at the
/// form's top was clicked, which closes it as Close does.
pub(in crate::ui) fn form_buttons(board: &mut DrawingBoard, ui: &mut Ui, apply: &str, closing: bool) -> bool {
    let mut pressed = enter_applies(board, ui);
    ui.horizontal(|ui| {
        pressed |= primary(ui, apply, 74.0).clicked();
        ui.add_space((ui.available_width() - 80.0).max(0.0));
        if wide(ui, crate::i18n::tr("Close"), 74.0).clicked() || closing {
            board.in_hand.form = LeftForm::None;
        }
    });
    pressed
}
