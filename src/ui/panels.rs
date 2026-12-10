//! The left panel's tabs and forms, and the right panel's toolpath forms and tool list.

use crate::app::*;
use crate::edit::{DimKind, Edge, FilletKind};
use crate::geom::{self, BoolOp};
use crate::icons::Icon;
use crate::keys::Action;
use crate::relief::ToolKind;
use crate::theme;
use crate::toolpath::{self, Boundary, Op, OpKind, ProfilePass, Tool, POSTS};
use crate::ui::{
    bold, card, count_box, icon_button, icon_button_saying, icon_row, label_widget, labelled, labelled_formula, labelled_from, number,
    number_from, primary, wide, wood_block,
};
use egui::{vec2, Rect, RichText, Sense, Stroke, StrokeKind, TextEdit, Ui};

pub(crate) fn note(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(11.5).color(theme::MUTED()));
}

/// Picks a point of a box: a corner, the middle of a side, or the middle.
pub fn anchor_grid(ui: &mut Ui, value: &mut Datum, name: &str) {
    anchor_spots(ui, value, name, &ALL_SPOTS);
}

/// The job's zero: a corner or the middle.
pub fn datum_grid(ui: &mut Ui, value: &mut Datum, name: &str) {
    anchor_spots(ui, value, name, &[Datum::TopLeft, Datum::TopRight, Datum::Centre, Datum::BottomLeft, Datum::BottomRight]);
}

/// Every point a shape can be held or placed by.
const ALL_SPOTS: [Datum; 9] = [
    Datum::TopLeft,
    Datum::Top,
    Datum::TopRight,
    Datum::Left,
    Datum::Centre,
    Datum::Right,
    Datum::BottomLeft,
    Datum::Bottom,
    Datum::BottomRight,
];

/// How the grid of copies will look: one square per copy, the rows and columns shifted as asked.
pub(crate) fn copies_grid_preview(ui: &mut Ui, rows: usize, cols: usize, shift: [f64; 2]) {
    let w = ui.available_width();
    let (area, _) = ui.allocate_exact_size(vec2(w, 74.0), Sense::hover());
    let p = ui.painter_at(area);
    p.rect_filled(area, 8.0, theme::CARD());
    let (r, c) = (rows.min(8), cols.min(12));
    let cell = ((area.width() - 24.0) / c as f32).min((area.height() - 16.0) / r as f32).min(18.0);
    let lean = [if shift[0] != 0.0 { cell * 0.3 } else { 0.0 }, if shift[1] != 0.0 { cell * 0.3 } else { 0.0 }];
    let start = area.center() - vec2(cell * c as f32 / 2.0, -cell * r as f32 / 2.0);
    for i in 0..r {
        for j in 0..c {
            let at = start + vec2(j as f32 * cell + i as f32 * lean[0], -(i as f32 * cell + j as f32 * lean[1]) - cell);
            let sq = Rect::from_min_size(at, vec2(cell * 0.72, cell * 0.72));
            let first = i == 0 && j == 0;
            p.rect(
                sq,
                2.0,
                if first { theme::ACCENT } else { theme::ACCENT_SOFT() },
                egui::Stroke::new(1.0, theme::ACCENT),
                egui::StrokeKind::Inside,
            );
        }
    }
}

/// How the copies round a point will look: one square per copy on a circle, turned or not.
fn copies_round_preview(ui: &mut Ui, count: usize, turned: bool) {
    let w = ui.available_width();
    let (area, _) = ui.allocate_exact_size(vec2(w, 84.0), Sense::hover());
    let p = ui.painter_at(area);
    p.rect_filled(area, 8.0, theme::CARD());
    let n = count.min(36);
    let rad = 28.0;
    p.circle_filled(area.center(), 2.0, theme::MUTED());
    for k in 0..n {
        let a = std::f32::consts::TAU * k as f32 / n as f32;
        let at = area.center() + vec2(a.cos(), -a.sin()) * rad;
        let side = 7.0;
        let pts: Vec<egui::Pos2> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .iter()
            .map(|(x, y)| {
                let (x, y) = (x * side / 2.0, y * side / 2.0);
                let t = if turned { -a } else { 0.0 };
                at + vec2(x * t.cos() - y * t.sin(), x * t.sin() + y * t.cos())
            })
            .collect();
        let fill = if k == 0 { theme::ACCENT } else { theme::ACCENT_SOFT() };
        p.add(egui::Shape::convex_polygon(pts, fill, egui::Stroke::new(1.0, theme::ACCENT)));
    }
}

/// The corners, with or without the middle: nesting starts from one of the four corners only.
pub fn anchor_grid_with(ui: &mut Ui, value: &mut Datum, name: &str, centre: bool) {
    if centre {
        datum_grid(ui, value, name);
    } else {
        anchor_spots(ui, value, name, &[Datum::TopLeft, Datum::TopRight, Datum::BottomLeft, Datum::BottomRight]);
    }
}

/// A small square with a dot for each of `spots` on it, the chosen one filled.
fn anchor_spots(ui: &mut Ui, value: &mut Datum, name: &str, spots: &[Datum]) {
    let (square, _) = ui.allocate_exact_size(vec2(58.0, 54.0), Sense::hover());
    let inner = square.shrink(7.0);
    ui.painter().rect_stroke(inner, 0.0, Stroke::new(1.0, theme::LINE()), StrokeKind::Inside);
    for &datum in spots {
        let spot = match datum {
            Datum::TopLeft => inner.left_top(),
            Datum::Top => inner.center_top(),
            Datum::TopRight => inner.right_top(),
            Datum::Left => inner.left_center(),
            Datum::Centre => inner.center(),
            Datum::Right => inner.right_center(),
            Datum::BottomLeft => inner.left_bottom(),
            Datum::Bottom => inner.center_bottom(),
            Datum::BottomRight => inner.right_bottom(),
        };
        let hit = Rect::from_center_size(spot, vec2(12.0, 12.0));
        let resp = ui.interact(hit, ui.make_persistent_id((name, format!("{datum:?}"))), Sense::click());
        let ring = if resp.hovered() { theme::ACCENT } else { theme::MUTED() };
        ui.painter().circle(spot, 5.0, theme::INPUT(), Stroke::new(1.0, ring));
        if *value == datum {
            ui.painter().circle_filled(spot, 3.0, theme::ACCENT);
        }
        label_widget(&resp, &format!("{name} {datum:?}"));
        if resp.on_hover_text(datum.label()).clicked() {
            *value = datum;
        }
    }
}

/// The tool in a small rounded box of its own, with buttons to change it or adjust it there.
fn tool_card(ui: &mut Ui, tool: &Tool) -> (bool, bool) {
    let mut result = (false, false);
    crate::ui::icon_caps(ui, crate::icons::Icon::Tools, crate::i18n::tr("Tool"));
    egui::Frame::new().fill(theme::INPUT()).corner_radius(8).inner_margin(egui::Margin::symmetric(8, 5)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add(egui::Label::new(RichText::new(tool.label()).strong()).truncate());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            result.0 = crate::ui::worded_button(ui, true, crate::icons::Icon::Tools, crate::i18n::tr("Change...")).clicked();
            result.1 = crate::ui::worded_button(ui, true, crate::icons::Icon::Edit, crate::i18n::tr("Adjust")).clicked();
        });
    });
    result
}

/// The icon and the name an Xform form shows at its head.
fn xform_title(kind: Xform) -> (Icon, &'static str) {
    match kind {
        Xform::Move => (Icon::Move, crate::i18n::tr("Move")),
        Xform::Scale => (Icon::Scale, crate::i18n::tr("Size")),
        Xform::Rotate => (Icon::Rotate, crate::i18n::tr("Rotate")),
        Xform::Mirror => (Icon::Mirror, crate::i18n::tr("Mirror")),
        Xform::Align => (Icon::Align, crate::i18n::tr("Line up")),
        Xform::Offset => (Icon::Offset, crate::i18n::tr("Offset")),
        Xform::BlockCopy => (Icon::BlockCopy, crate::i18n::tr("Copies in a grid")),
        Xform::CircularCopy => (Icon::CircularCopy, crate::i18n::tr("Copies round a point")),
        Xform::CopyAlong => (Icon::CopyAlong, crate::i18n::tr("Copy Along Vectors")),
        Xform::Join => (Icon::Join, crate::i18n::tr("Join Vectors")),
        Xform::Fillet => (Icon::Fillet, crate::i18n::tr("Create Fillets")),
        Xform::Trim => (Icon::Trim, crate::i18n::tr("Interactive Vector Trim")),
        Xform::Validate => (Icon::Validate, crate::i18n::tr("Check the drawing")),
        Xform::Dimension => (Icon::Dimension, crate::i18n::tr("Dimensions")),
        Xform::Nest => (Icon::Nest, crate::i18n::tr("Nest Parts")),
        Xform::TextOnCurve => (Icon::TextCurve, crate::i18n::tr("Text On A Curve")),
        Xform::Bulk => (Icon::Bulk, crate::i18n::tr("Modify Several Shapes")),
        Xform::Constraints => (Icon::Constraint, crate::i18n::tr("Dimensions and Rules")),
        Xform::Distort => (Icon::Distort, crate::i18n::tr("Distort Object")),
        Xform::WaveTexture => (Icon::TpTexture, crate::i18n::tr("Create Vector Texture")),
    }
}

/// The offset form: outward or inward, the distance, and the corners.
fn xform_offset(ui: &mut Ui, f: &mut XformForm, unit: &'static str) {
    use crate::ui::{explain, pictured_pills, Pic};
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        if let Some(k) = pictured_pills(
            ui,
            &[(Some(Pic::OffsetOut), crate::i18n::tr("Outward")), (Some(Pic::OffsetIn), crate::i18n::tr("Inward"))],
            if f.outward { 0 } else { 1 },
        ) {
            f.outward = k == 0;
        }
        explain(
            ui,
            if f.outward { Pic::OffsetOut } else { Pic::OffsetIn },
            if f.outward {
                crate::i18n::tr("A new outline around the shape, this far out.")
            } else {
                crate::i18n::tr("A new outline inside the shape, this far in.")
            },
        );
        labelled(ui, crate::i18n::tr("Distance"), theme::LABEL_AUTO, &mut f.distance, theme::FIELD_FORM_WIDE, unit);
        crate::ui::icon_caps(ui, Icon::Fillet, crate::i18n::tr("Corners"));
        if let Some(k) = pictured_pills(
            ui,
            &[(Some(Pic::CornersRound), crate::i18n::tr("Round corners")), (Some(Pic::CornersSharp), crate::i18n::tr("Sharp corners"))],
            usize::from(f.sharp_corners),
        ) {
            f.sharp_corners = k == 1;
        }
    });
}

/// The title of the machine file form.
fn save_head(ui: &mut Ui) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), egui::Sense::hover());
        crate::icons::paint(ui.painter(), r, Icon::SaveTp, true);
        crate::ui::bold_sized(ui, crate::i18n::tr("Machine file"), 15.0, theme::TEXT());
    });
}

impl App {
    pub fn start_xform(&mut self, kind: Xform) {
        let mut form = XformForm::new(kind, &self.doc.job);
        if let Some((lo, hi)) = self.selected_bbox() {
            let middle = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
            match kind {
                Xform::Move => (form.dx, form.dy) = (middle[0], middle[1]),
                Xform::Rotate => {
                    let (a, b) = self.moving_bbox().unwrap_or((lo, hi));
                    form.pivot = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
                }
                Xform::CircularCopy => (form.dx, form.dy) = (self.doc.job.width / 2.0, self.doc.job.height / 2.0),
                Xform::BlockCopy => {
                    form.dx = (hi[0] - lo[0]) * 0.25;
                    form.dy = (hi[1] - lo[1]) * 0.25;
                }
                Xform::Bulk => self.prefill_bulk(&mut form),
                _ => {}
            }
        } else if kind == Xform::CircularCopy {
            (form.dx, form.dy) = (self.doc.job.width / 2.0, self.doc.job.height / 2.0);
        }
        self.tool = Tool2::Select;
        self.left = LeftForm::Xform(form);
        self.show_drawing();
    }

    /// Fills the bulk form with the size of the first selected shape of each kind.
    pub fn prefill_bulk(&self, f: &mut XformForm) {
        use crate::bulk::{classify, Class};
        for v in self.chosen_vectors() {
            match classify(v) {
                Some(Class::Circle { d }) if f.bulk_d == 0.0 => f.bulk_d = d,
                Some(Class::Rectangle { w, h } | Class::Other { w, h }) if f.bulk_w == 0.0 => (f.bulk_w, f.bulk_h) = (w, h),
                _ => {}
            }
        }
    }

    pub fn drawing_tab(&mut self, ui: &mut Ui) {
        let some = !self.selected.is_empty();
        let many = self.selected.len() >= 2;
        self.shapes_section(ui);
        ui.add_space(theme::GAP_SECTION);
        self.transform_section(ui, some);
        ui.add_space(theme::GAP_SECTION);
        self.edit_shapes_section(ui, some, many);
        ui.add_space(theme::GAP_SECTION);
        self.offset_section(ui, some);
        ui.add_space(theme::GAP_SECTION);
        self.sketch_section(ui, some);
    }

    fn shapes_section(&mut self, ui: &mut Ui) {
        if self.section_open(ui, crate::i18n::tr("Shapes")) {
            icon_row(ui, |ui| {
                for (icon, tip, kind) in [
                    (Icon::Circle, crate::i18n::tr("Draw circle"), DrawKind::Circle),
                    (Icon::Ellipse, crate::i18n::tr("Draw ellipse"), DrawKind::Ellipse),
                    (Icon::Rect, crate::i18n::tr("Draw rectangle"), DrawKind::Rect),
                    (Icon::Polygon, crate::i18n::tr("Draw polygon"), DrawKind::Polygon),
                    (Icon::Star, crate::i18n::tr("Draw star"), DrawKind::Star),
                ] {
                    if icon_button(ui, icon, tip, true, false).clicked() {
                        self.start_draw(kind);
                    }
                }
            });
            icon_row(ui, |ui| {
                for (icon, tip, kind) in [
                    (Icon::Lines, crate::i18n::tr("Draw lines"), DrawKind::Polyline),
                    (Icon::Arc, crate::i18n::tr("Draw arc"), DrawKind::Arc),
                    (Icon::Curve, crate::i18n::tr("Draw curve"), DrawKind::Curve),
                    (Icon::Spiral, crate::i18n::tr("Draw spiral"), DrawKind::Spiral),
                ] {
                    if icon_button(ui, icon, tip, true, false).clicked() {
                        self.start_draw(kind);
                    }
                }
                if icon_button(ui, Icon::Pencil, crate::i18n::tr("Pencil: draw by hand"), true, self.tool == Tool2::Pencil).clicked() {
                    self.tool = Tool2::Pencil;
                    self.left = LeftForm::None;
                    self.show_drawing();
                }
            });
            icon_row(ui, |ui| {
                if icon_button(ui, Icon::Text, crate::i18n::tr("Draw text"), true, false).clicked() {
                    self.start_draw(DrawKind::Text);
                }
                if icon_button(ui, Icon::TextCurve, crate::i18n::tr("Text on a curve"), true, false).clicked() {
                    self.start_xform(Xform::TextOnCurve);
                }
                if icon_button(ui, Icon::Measure, crate::i18n::tr("Measure distance"), true, self.tool == Tool2::Measure).clicked() {
                    self.tool = Tool2::Measure;
                    self.left = LeftForm::None;
                    self.show_drawing();
                }
                if icon_button(ui, Icon::Dimension, crate::i18n::tr("Dimensions"), true, false).clicked() {
                    self.start_xform(Xform::Dimension);
                }
            });
        }
    }

    fn edit_shapes_section(&mut self, ui: &mut Ui, some: bool, many: bool) {
        if self.section_open(ui, crate::i18n::tr("Edit Shapes")) {
            self.edit_rows(ui, some, many);
            icon_row(ui, |ui| {
                let weldable = self.can_combine(BoolOp::Weld);
                if icon_button(ui, Icon::Weld, crate::i18n::tr("Weld shapes"), weldable, false).clicked() {
                    self.boolean_selected(BoolOp::Weld);
                }
                if icon_button(ui, Icon::Subtract, crate::i18n::tr("Subtract shapes"), many, false).clicked() {
                    self.boolean_selected(BoolOp::Subtract);
                }
                if icon_button(ui, Icon::Intersect, crate::i18n::tr("Keep the overlap"), many, false).clicked() {
                    self.boolean_selected(BoolOp::Intersect);
                }
                if icon_button(ui, Icon::Trim, crate::i18n::tr("Trim lines"), true, false).clicked() {
                    self.start_xform(Xform::Trim);
                }
                if icon_button(ui, Icon::Join, crate::i18n::tr("Join vectors"), true, false).clicked() {
                    self.start_xform(Xform::Join);
                }
            });
            icon_row(ui, |ui| {
                if icon_button(ui, Icon::Fillet, crate::i18n::tr("Create fillets"), true, false).clicked() {
                    self.start_xform(Xform::Fillet);
                }
                if icon_button(ui, Icon::Close, crate::i18n::tr("Close open lines"), some, false).clicked() {
                    self.close_selected();
                }
                if icon_button(ui, Icon::Validate, crate::i18n::tr("Vector validator"), true, false).clicked() {
                    self.start_xform(Xform::Validate);
                }
            });
            icon_row(ui, |ui| {
                if icon_button(ui, Icon::Similar, crate::i18n::tr("Select similar shapes"), some, false).clicked() {
                    let tol = self.default_similar_tolerance();
                    self.select_similar(tol);
                }
                if icon_button(ui, Icon::Bulk, crate::i18n::tr("Modify several shapes"), true, false).clicked() {
                    self.start_xform(Xform::Bulk);
                }
                if icon_button(ui, Icon::Trace, crate::i18n::tr("Trace bitmap"), true, false).clicked() {
                    self.start_trace();
                }
                if icon_button(ui, Icon::TpTexture, crate::i18n::tr("Create vector texture"), true, false).clicked() {
                    self.start_xform(Xform::WaveTexture);
                }
            });
        }
    }

    fn offset_section(&mut self, ui: &mut Ui, some: bool) {
        if self.section_open(ui, crate::i18n::tr("Offset and Repeat")) {
            icon_row(ui, |ui| {
                if icon_button(ui, Icon::Offset, crate::i18n::tr("Offset"), some, false).clicked() {
                    self.start_xform(Xform::Offset);
                }
                self.array_buttons(ui, some);
                if icon_button(ui, Icon::Nest, crate::i18n::tr("Nest parts"), some, false).clicked() {
                    self.start_xform(Xform::Nest);
                }
                if icon_button(ui, Icon::BlockCopy, crate::i18n::tr("Plates from data"), some, false).clicked() {
                    self.open_plates();
                }
            });
        }
    }

    fn sketch_section(&mut self, ui: &mut Ui, some: bool) {
        if self.section_open(ui, crate::i18n::tr("Sketch")) {
            use crate::constraints::{relation_icon, RELATIONS};
            icon_row(ui, |ui| {
                if icon_button(ui, Icon::RDimension, crate::i18n::tr("Smart dimension"), true, false).clicked() {
                    self.start_sketch_tool(None, true);
                }
                // Every rule in one menu, each with its picture and its name.
                let rules = icon_button(ui, Icon::RCoincident, crate::i18n::tr("Rules"), true, false);
                egui::Popup::menu(&rules).width(230.0).show(|ui| {
                    for kind in RELATIONS.into_iter().chain([crate::constraints::Kind::Angle]) {
                        if crate::ui::worded_button(ui, true, relation_icon(kind), kind.name()).clicked() {
                            self.start_sketch_tool(Some(kind), false);
                            ui.close();
                        }
                    }
                });
                let all_guides = some && self.chosen_vectors().all(|v| v.construction);
                if icon_button(ui, Icon::RConstruction, crate::i18n::tr("Normal / construction"), some, all_guides).clicked() {
                    self.set_construction(!all_guides);
                }
                let on = matches!(&self.left, LeftForm::Xform(f) if f.kind == Xform::Constraints);
                if icon_button(ui, Icon::Constraint, crate::i18n::tr("Drawing constraints"), true, on).clicked() {
                    self.start_constraint_form();
                }
                // Showing the rules on the drawing, on or off.
                let shown = self.rules.shown;
                if icon_button(
                    ui,
                    if shown { Icon::Eye } else { Icon::EyeOff },
                    crate::i18n::tr("Show the drawing constraints"),
                    true,
                    shown,
                )
                .clicked()
                {
                    self.rules.shown = !shown;
                }
            });
            icon_row(ui, |ui| {
                let vars_open = self.variables_form.is_some();
                if icon_button(ui, Icon::Variables, crate::i18n::tr("Document Variables..."), true, vars_open).clicked() {
                    self.open_variables();
                }
                if !self.doc.constraints.is_empty() {
                    // The count opens the list of the rules.
                    if ui
                        .add(
                            egui::Label::new(RichText::new(tf!("{} rules", self.doc.constraints.len())).color(theme::MUTED()).underline())
                                .sense(Sense::click()),
                        )
                        .on_hover_text(crate::i18n::tr("The list of the rules made: what each ties, their values, and removing them."))
                        .clicked()
                    {
                        self.rules.open = !self.rules.open;
                    }
                }
            });
        }
    }

    fn transform_section(&mut self, ui: &mut Ui, some: bool) {
        if self.section_open(ui, crate::i18n::tr("Move and Size")) {
            icon_row(ui, |ui| {
                for (icon, tip, kind) in [
                    (Icon::Move, crate::i18n::tr("Move"), Xform::Move),
                    (Icon::Scale, crate::i18n::tr("Set size"), Xform::Scale),
                    (Icon::Rotate, crate::i18n::tr("Rotate"), Xform::Rotate),
                    (Icon::Mirror, crate::i18n::tr("Mirror"), Xform::Mirror),
                    (Icon::Align, crate::i18n::tr("Alignment tools"), Xform::Align),
                    (Icon::Distort, crate::i18n::tr("Distort object"), Xform::Distort),
                ] {
                    if icon_button(ui, icon, tip, some, false).clicked() {
                        self.start_xform(kind);
                    }
                }
            });
        }
    }

    fn edit_rows(&mut self, ui: &mut Ui, some: bool, many: bool) {
        let apart = self.can_ungroup();
        let (can_make, in_piece) = (self.can_make_piece(), self.selection_in_piece());
        icon_row(ui, |ui| {
            if icon_button(ui, Icon::Select, crate::i18n::tr("Select"), true, self.tool == Tool2::Select).clicked() {
                self.tool = Tool2::Select;
                self.left = LeftForm::None;
            }
            if icon_button(ui, Icon::Nodes, crate::i18n::tr("Edit points"), true, self.tool == Tool2::Nodes).clicked() {
                self.tool = Tool2::Nodes;
                self.left = LeftForm::None;
                self.show_drawing();
            }
            if icon_button_saying(
                ui,
                Icon::Group,
                crate::i18n::tr("Group"),
                &tf!("Group ({})\nHold the selected shapes together. Select two or more.", self.keys.text(Action::Group)),
                many,
                false,
            )
            .clicked()
            {
                self.group_selected();
            }
            let wording = tf!(
                "Ungroup ({})\nTake the selected groups apart by one level, each shape back on its own \
                layer.\n{}: they stay on the group's layer.",
                self.keys.text(Action::Ungroup),
                self.keys.text(Action::UngroupStay)
            );
            if icon_button_saying(ui, Icon::Ungroup, crate::i18n::tr("Ungroup"), &wording, apart, false).clicked() {
                self.ungroup_selected();
            }
            if icon_button_saying(
                ui,
                Icon::UngroupAll,
                crate::i18n::tr("Ungroup All"),
                &tf!("Ungroup All ({})\nTake the selected groups apart, and the groups inside them.", self.keys.text(Action::UngroupAll)),
                apart,
                false,
            )
            .clicked()
            {
                self.ungroup_with(true, true);
            }
        });
        icon_row(ui, |ui| {
            let wording = tf!(
                "Make Piece ({})\nEach shape can still be selected alone, for its toolpaths, but moving \
                one moves them all. A group in the selection comes apart. Select two or more shapes, or a group.",
                self.keys.text(Action::MakePiece)
            );
            if icon_button_saying(ui, Icon::MakePiece, crate::i18n::tr("Make Piece"), &wording, can_make, false).clicked() {
                self.make_piece();
            }
            if icon_button_saying(
                ui,
                Icon::SelectPiece,
                crate::i18n::tr("Select Piece"),
                &tf!("Select Piece ({})\nSelect all the shapes of this piece.", self.keys.text(Action::SelectPiece)),
                in_piece,
                false,
            )
            .clicked()
            {
                self.select_piece();
            }
            let wording = tf!(
                "Adjust Alone ({})\nWhile this is on, moving or turning a shape of a piece leaves the \
                rest where it is, to adjust its place in the piece. Its size can always be changed alone.",
                self.keys.text(Action::AdjustPiece)
            );
            if icon_button_saying(
                ui,
                Icon::AdjustPiece,
                crate::i18n::tr("Adjust Alone"),
                &wording,
                in_piece || self.adjust_piece,
                self.adjust_piece,
            )
            .clicked()
            {
                self.adjust_piece = !self.adjust_piece;
            }
            if icon_button_saying(
                ui,
                Icon::ReleasePiece,
                crate::i18n::tr("Release Piece"),
                &tf!("Release Piece ({})\nThe shapes stay as they are, but no longer move together.", self.keys.text(Action::ReleasePiece)),
                in_piece,
                false,
            )
            .clicked()
            {
                self.release_piece();
            }
            if icon_button(ui, Icon::Delete, crate::i18n::tr("Delete"), some, false).clicked() {
                self.delete_selected();
            }
        });
    }

    fn array_buttons(&mut self, ui: &mut Ui, some: bool) {
        for (icon, tip, kind) in [
            (Icon::BlockCopy, crate::i18n::tr("Array copy"), Xform::BlockCopy),
            (Icon::CircularCopy, crate::i18n::tr("Circular copy"), Xform::CircularCopy),
            (Icon::CopyAlong, crate::i18n::tr("Copy along vectors"), Xform::CopyAlong),
        ] {
            if icon_button(ui, icon, tip, some, false).clicked() {
                self.start_xform(kind);
            }
        }
        // Copies each worked out with its own values: variables stepped, texts from data.
        if icon_button(ui, Icon::Variables, crate::i18n::tr("Copy with Variables"), some, self.var_copy.is_some()).clicked() {
            self.open_var_copy();
        }
    }

    pub fn open_shape_form(&mut self, editing: Option<usize>) {
        let form = match editing.and_then(|i| Some((self.doc.components.get(i)?, i))) {
            Some((c, i)) => ShapeForm::of(c, i),
            None => ShapeForm {
                profile: crate::relief::Profile::Round,
                height: self.doc.job.thickness * 0.5,
                base: 0.0,
                combine: crate::relief::Combine::Add,
                shaping: Default::default(),
                editing: None,
            },
        };
        self.left_tab = LeftTab::Modeling;
        self.left = LeftForm::Shape(form);
    }

    pub fn modeling_tab(&mut self, ui: &mut Ui) {
        let some = !self.selected.is_empty();
        let many = self.selected.len() >= 2;
        let comp = self.selected_comp.is_some();
        if self.section_open(ui, crate::i18n::tr("3D Shapes")) {
            icon_row(ui, |ui| {
                if icon_button(ui, Icon::Dome, crate::i18n::tr("Create shape from selection"), true, false).clicked() {
                    self.open_shape_form(None);
                }
                if icon_button(ui, Icon::Edit, crate::i18n::tr("Edit shape"), comp, false).clicked() {
                    self.open_shape_form(self.selected_comp);
                }
                if icon_button(ui, Icon::Duplicate, crate::i18n::tr("Copy shape"), comp, false).clicked() {
                    if let Some(i) = self.selected_comp {
                        self.copy_component(i);
                    }
                }
                if icon_button(ui, Icon::ReliefPicture, crate::i18n::tr("3D relief from picture"), true, false).clicked() {
                    self.dialog_relief_picture();
                }
                if icon_button(ui, Icon::ImportModel, crate::i18n::tr("Import 3D model"), true, false).clicked() {
                    self.dialog_import_model();
                }
                if icon_button(ui, Icon::ZeroPlane, crate::i18n::tr("Add Zero Plane"), true, false).clicked() {
                    self.add_zero_plane();
                }
                if icon_button(ui, Icon::Delete, crate::i18n::tr("Delete shape"), comp, false).clicked() {
                    self.delete_component();
                }
            });
            self.shape_tools(ui);
        }
        ui.add_space(theme::GAP_SECTION);
        self.transform_section(ui, some);
        ui.add_space(theme::GAP_SECTION);
        if self.section_open(ui, crate::i18n::tr("Edit Shapes")) {
            self.edit_rows(ui, some, many);
        }
        ui.add_space(theme::GAP_SECTION);
        if self.section_open(ui, crate::i18n::tr("Repeat")) {
            icon_row(ui, |ui| self.array_buttons(ui, some));
        }
        ui.add_space(8.0);
        ui.separator();
        self.component_list(ui);
    }

    /// Takes the chosen component away, the Delete key's job in the component list.
    pub fn delete_component(&mut self) {
        if let Some(i) = self.selected_comp.filter(|&i| i < self.doc.components.len()) {
            self.checkpoint();
            self.doc.components.remove(i);
            self.selected_comp = None;
            self.model_dirty = true;
            self.carve.sim = None;
        }
    }

    fn insert_paths_centred(&mut self, mut paths: Vec<geom::Path>, scale_to: Option<f64>) {
        let (w, h) = (self.doc.job.width, self.doc.job.height);
        let Some((lo, hi)) = geom::bbox(&paths) else { return };
        let middle = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
        let k = scale_to.map_or(1.0, |size| size / (hi[0] - lo[0]).max(hi[1] - lo[1]).max(crate::geom::SAME));
        for p in paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
            *p = [w / 2.0 + (p[0] - middle[0]) * k, h / 2.0 + (p[1] - middle[1]) * k];
        }
        self.checkpoint();
        let id = self.doc.add_vector(paths, Prim::Free);
        self.selected = vec![id];
        self.tool = Tool2::Select;
        self.view3d = false;
    }

    fn reload_clip_folder(&mut self) {
        // Folder 0 is the built-in set.
        let folder = self.clipart.folder.checked_sub(1).and_then(|i| self.clipart.folders.get(i)).cloned();
        if folder == self.clipart.loaded {
            return;
        }
        self.clipart.files.clear();
        self.clipart.models.clear();
        if let Some(dir) = &folder {
            if let Ok(entries) = std::fs::read_dir(dir) {
                let mut files: Vec<_> = entries
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case(crate::modeltools::CLIP3D_EXTENSION)))
                    .collect();
                files.sort();
                for f in files {
                    if let Some(c) =
                        crate::platform::read(&f).ok().and_then(|b| crate::modeltools::read_clip3d(&String::from_utf8_lossy(&b)).ok())
                    {
                        self.clipart.models.push((f.file_stem().unwrap_or_default().to_string_lossy().to_string(), c));
                    }
                }
            }
            if let Ok(entries) = std::fs::read_dir(dir) {
                let mut files: Vec<_> =
                    entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("dxf"))).collect();
                files.sort();
                for f in files {
                    let paths = crate::platform::read(&f).map(|b| geom::dxf_read(&String::from_utf8_lossy(&b))).unwrap_or_default();
                    if !paths.is_empty() {
                        self.clipart.files.push((f.file_stem().unwrap_or_default().to_string_lossy().to_string(), paths));
                    }
                }
            }
        }
        self.clipart.loaded = folder;
    }

    fn clip_tile(&mut self, ui: &mut Ui, name: &str, paths: &[geom::Path]) -> bool {
        let (rect, resp) = ui.allocate_exact_size(vec2(66.0, 66.0), Sense::click());
        let line = if resp.hovered() { theme::ACCENT } else { theme::LINE() };
        ui.painter().rect(rect, 5.0, theme::INPUT(), Stroke::new(1.0, line), StrokeKind::Inside);
        if let Some((lo, hi)) = geom::bbox(paths) {
            let k = 50.0 / ((hi[0] - lo[0]).max(hi[1] - lo[1]).max(crate::geom::SAME)) as f32;
            let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
            for p in paths {
                let mut pts: Vec<egui::Pos2> =
                    p.pts.iter().map(|q| rect.center() + vec2((q[0] - c[0]) as f32, -(q[1] - c[1]) as f32) * k).collect();
                if p.closed && !pts.is_empty() {
                    pts.push(pts[0]);
                }
                ui.painter().add(egui::Shape::line(pts, Stroke::new(1.2, theme::TEXT())));
            }
        }
        label_widget(&resp, name);
        resp.on_hover_text(name).clicked()
    }

    pub fn clipart_tab(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.clipart.tab, 0, crate::i18n::tr("Library Browser"));
            ui.selectable_value(&mut self.clipart.tab, 1, crate::i18n::tr("Local Files"));
        });
        ui.separator();
        if self.clipart.tab == 1 {
            self.local_files(ui);
            return;
        }
        ui.horizontal(|ui| {
            bold(ui, crate::i18n::tr("Library Folders"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let can_down = self.clipart.folder >= 1 && self.clipart.folder < self.clipart.folders.len();
                if icon_button(ui, Icon::Down, crate::i18n::tr("Move folder down"), can_down, false).clicked() {
                    self.clipart.folders.swap(self.clipart.folder - 1, self.clipart.folder);
                    self.clipart.folder += 1;
                    save_clip_folders(&self.clipart.folders);
                }
                let can_up = self.clipart.folder >= 2;
                if icon_button(ui, Icon::Up, crate::i18n::tr("Move folder up"), can_up, false).clicked() {
                    self.clipart.folders.swap(self.clipart.folder - 1, self.clipart.folder - 2);
                    self.clipart.folder -= 1;
                    save_clip_folders(&self.clipart.folders);
                }
            });
        });
        if ui.selectable_label(self.clipart.folder == 0, crate::i18n::tr("Sample Shapes")).clicked() {
            self.clipart.folder = 0;
        }
        let names: Vec<String> = self
            .clipart
            .folders
            .iter()
            .map(|p| p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().to_string()))
            .collect();
        for (i, n) in names.iter().enumerate() {
            if ui.selectable_label(self.clipart.folder == i + 1, n).clicked() {
                self.clipart.folder = i + 1;
            }
        }
        ui.add_space(theme::GAP_GROUP);
        ui.horizontal(|ui| {
            if ui.add_enabled(self.clipart.folder > 0, egui::Button::new(crate::i18n::tr("Remove Folder"))).clicked() {
                self.clipart.folders.remove(self.clipart.folder - 1);
                self.clipart.folder = 0;
                save_clip_folders(&self.clipart.folders);
            }
            if ui.button(crate::i18n::tr("Add Folder ...")).clicked() {
                if let Some(dir) = crate::platform::FileDialog::new().pick_folder() {
                    self.clipart.folders.push(dir);
                    self.clipart.folder = self.clipart.folders.len();
                    save_clip_folders(&self.clipart.folders);
                }
            }
        });
        ui.separator();
        self.reload_clip_folder();
        if self.clipart.folder == 0 {
            for row in CLIPART.chunks(3) {
                ui.horizontal(|ui| {
                    for name in row {
                        let shape = clipart_shape(name);
                        if self.clip_tile(ui, crate::i18n::tr(name), &shape) {
                            let size = self.doc.job.width.min(self.doc.job.height) * 0.3;
                            self.insert_paths_centred(shape, Some(size));
                        }
                    }
                });
            }
        } else if self.clipart.files.is_empty() && self.clipart.models.is_empty() {
            note(ui, crate::i18n::tr("No DXF or 3D clipart files in this folder."));
        } else {
            // 3D clipart first: each becomes a component in the middle of the job.
            let models = self.clipart.models.clone();
            for row in models.chunks(3) {
                ui.horizontal(|ui| {
                    for (name, cs) in row {
                        let outline: Vec<geom::Path> = cs.iter().flat_map(|c| c.paths.iter().cloned()).collect();
                        if self.clip_tile(ui, name, &outline) {
                            self.insert_3d_clipart(cs.clone());
                        }
                    }
                });
            }
            let files = self.clipart.files.clone();
            for row in files.chunks(3) {
                ui.horizontal(|ui| {
                    for (name, paths) in row {
                        if self.clip_tile(ui, name, paths) {
                            self.insert_paths_centred(paths.clone(), None);
                        }
                    }
                });
            }
        }
    }

    fn local_files(&mut self, ui: &mut Ui) {
        bold(ui, crate::i18n::tr("Files on this computer"));
        note(ui, crate::i18n::tr("Bring in a drawing from a DXF file. It lands in the middle of the job."));
        ui.add_space(theme::GAP_GROUP);
        if wide(ui, crate::i18n::tr("Import a File ..."), 130.0).clicked() {
            self.dialog_import();
        }
    }

    /// The sheets: which one shows, adding and removing them, and sending the chosen shapes to another.
    pub(crate) fn sheets_bar(&mut self, ui: &mut Ui) {
        let count = self.doc.sheet_count();
        let names: Vec<String> = (0..count).map(|i| self.doc.sheet_name(i)).collect();
        let name = |i: usize| names[i].clone();
        ui.horizontal(|ui| {
            bold(ui, crate::i18n::tr("Sheet"));
            let mut showing = self.doc.active_sheet as usize;
            egui::ComboBox::from_id_salt("sheet").selected_text(name(showing)).width(90.0).show_ui(ui, |ui| {
                for i in 0..count {
                    ui.selectable_value(&mut showing, i, name(i));
                }
            });
            if showing != self.doc.active_sheet as usize {
                self.show_sheet(showing);
            }
            if ui.small_button("+").on_hover_text(crate::i18n::tr("Add a sheet of the job's size")).clicked() {
                self.add_sheet();
            }
            if ui
                .add_enabled(count > 1, egui::Button::new("−").small())
                .on_hover_text(crate::i18n::tr("Delete this sheet with its shapes and toolpaths"))
                .clicked()
            {
                self.delete_sheet();
            }
        });
        if count > 1 {
            let wording = crate::i18n::tr(
                "Each sheet has its own material, origin, shapes and toolpaths. The others \
                show greyed beside it: click one to work on it.",
            );
            note(ui, wording);
        }
        if count > 1 && !self.selected.is_empty() {
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Move selection to"));
                let mut target = self.doc.active_sheet as usize;
                egui::ComboBox::from_id_salt("sheet-move").selected_text(name(target)).width(90.0).show_ui(ui, |ui| {
                    for i in 0..count {
                        ui.selectable_value(&mut target, i, name(i));
                    }
                });
                if target != self.doc.active_sheet as usize {
                    self.move_selected_to_sheet(target);
                }
            });
        }
        ui.separator();
    }

    /// The form of the Lines and Curve tools.
    pub fn line_form(&mut self, ui: &mut Ui, mut f: DrawForm) {
        let icon = if f.kind == DrawKind::Curve { Icon::Curve } else { Icon::Lines };
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
            crate::icons::paint(ui.painter(), r, icon, true);
            crate::ui::bold_sized(
                ui,
                if f.kind == DrawKind::Curve { crate::i18n::tr("Curve") } else { crate::i18n::tr("Lines") },
                15.0,
                theme::TEXT(),
            );
        });
        let last = f.points.last().copied();
        // A box being typed in when Enter comes: Enter then adds the point typed (the person: Enter
        // in a form must make what it says); the keyboard's own Enter, with no box, ends the line.
        let typing = ui.ctx().text_edit_focused();
        let mut add_typed = false;
        card(ui, |ui| {
            crate::ui::icon_caps(ui, Icon::Move, crate::i18n::tr("Next point"));
            let zero = self.doc.job.origin();
            let mut changed_abs = false;
            let mut changed_delta = false;
            let mut changed_polar = false;
            // Three ways to say where the next point goes, each with its picture.
            let pic = |ui: &mut Ui, pic: crate::ui::Pic, tip: &str| {
                let (r, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                crate::ui::draw_pic(ui.painter(), r, pic, theme::ACCENT);
                resp.on_hover_text(tip);
            };
            egui::Grid::new("next_point").num_columns(5).spacing([6.0, 4.0]).show(ui, |ui| {
                pic(ui, crate::ui::Pic::PointAt, crate::i18n::tr("At a place on the sheet"));
                ui.label("X");
                changed_abs |= number_from(ui, &mut f.next[0], zero[0], 54.0);
                ui.label("Y");
                changed_abs |= number_from(ui, &mut f.next[1], zero[1], 54.0);
                ui.end_row();
                pic(ui, crate::ui::Pic::PointPolar, crate::i18n::tr("In a direction, this far"));
                ui.label(crate::i18n::tr("Angle"));
                changed_polar |= number(ui, &mut f.step[0], 54.0);
                ui.label("L");
                changed_polar |= number(ui, &mut f.step[1], 54.0);
                ui.end_row();
                pic(ui, crate::ui::Pic::PointStep, crate::i18n::tr("So far across and up from the last point"));
                ui.label("dx");
                changed_delta |= number(ui, &mut f.delta[0], 54.0);
                ui.label("dy");
                changed_delta |= number(ui, &mut f.delta[1], 54.0);
                ui.end_row();
            });
            let from = last.unwrap_or([0.0, 0.0]);
            if changed_polar {
                let a = f.step[0].to_radians();
                f.delta = [f.step[1] * a.cos(), f.step[1] * a.sin()];
                changed_delta = true;
            }
            if changed_delta {
                f.next = [from[0] + f.delta[0], from[1] + f.delta[1]];
            }
            if changed_abs {
                f.delta = [f.next[0] - from[0], f.next[1] - from[1]];
            }
            // The angle and length follow the other boxes, but not when they were typed themselves:
            // an angle typed while the length is still 0 made no step, and its angle came back 0.
            if changed_abs || (changed_delta && !changed_polar) {
                f.step = [f.delta[1].atan2(f.delta[0]).to_degrees(), f.delta[0].hypot(f.delta[1])];
            }
            add_typed = typing && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.add_space(theme::GAP_GROUP);
            ui.horizontal(|ui| {
                if crate::ui::worded_button(ui, true, Icon::Lines, crate::i18n::tr("Add")).clicked() || add_typed {
                    f.points.push(f.next);
                }
                if ui.add_enabled(!f.points.is_empty(), egui::Button::new(crate::i18n::tr("Undo")).min_size(vec2(56.0, 20.0))).clicked() {
                    f.points.pop();
                }
                if ui.add_enabled(f.points.len() >= 2, egui::Button::new(crate::i18n::tr("Finish")).min_size(vec2(56.0, 20.0))).clicked() {
                    self.left = LeftForm::Draw(f.clone());
                    self.finish_line(false);
                    f.points.clear();
                }
            });
            ui.separator();
            crate::ui::icon_caps(ui, Icon::Select, crate::i18n::tr("Cursor Position"));
            if let Some(c) = self.view2d.cursor {
                let from = f.points.last().copied().unwrap_or([0.0, 0.0]);
                let (dx, dy) = (c[0] - from[0], c[1] - from[1]);
                let zero = self.doc.job.origin();
                ui.label(format!("X: {:.4}   Y: {:.4}", c[0] - zero[0], c[1] - zero[1]));
                ui.label(tf!("Angle: {:.2}   L: {:.4}", dy.atan2(dx).to_degrees(), dx.hypot(dy)));
                ui.label(format!("dx: {dx:.4}   dy: {dy:.4}"));
            } else {
                note(ui, crate::i18n::tr("Move over the sheet to see it here."));
            }
            ui.separator();
            let wording = crate::i18n::tr(
                "Click on the sheet to add points. Press the Space bar to finish this line \
                and start a new one. Right click to finish and leave. Click the first point to close the shape.",
            );
            crate::ui::explain(ui, crate::ui::Pic::Icon(icon), wording);
            let typing = if f.kind == DrawKind::Curve {
                crate::i18n::tr(
                    "With a point placed, type where the next one goes: the Up and Down arrows choose \
                    between a length, a length and an angle, and X and Y. Enter places it, Backspace takes the last \
                    one back. Burin's own extra.",
                )
            } else {
                crate::i18n::tr(
                    "With a point placed, type where the next one goes: the Up and Down arrows choose \
                    between a length, a length and an angle, and X and Y. Enter places it, Backspace takes the last \
                    one back. Hold the button down while placing a point and drag: the line bends there. Burin's own \
                    extra.",
                )
            };
            crate::ui::explain(ui, crate::ui::Pic::PointPolar, typing);
        });
        if matches!(self.left, LeftForm::Draw(_)) {
            self.left = LeftForm::Draw(f);
        }
        ui.horizontal(|ui| {
            ui.add_space((ui.available_width() - 80.0).max(0.0));
            if wide(ui, crate::i18n::tr("Close"), 74.0).clicked() {
                self.left = LeftForm::None;
            }
        });
    }

    fn apply_close(&mut self, ui: &mut Ui, apply: &str, enabled: bool) -> bool {
        // Enter applies.
        let mut pressed = enabled && self.enter_applies(ui);
        ui.horizontal(|ui| {
            pressed |= ui
                .add_enabled(
                    enabled,
                    egui::Button::new(RichText::new(apply).color(theme::ON_ACCENT).strong()).fill(theme::ACCENT).min_size(vec2(74.0, 22.0)),
                )
                .clicked();
            ui.add_space((ui.available_width() - 80.0).max(0.0));
            if wide(ui, crate::i18n::tr("Close"), 74.0).clicked() {
                self.left = LeftForm::None;
            }
        });
        pressed
    }

    pub fn xform_form(&mut self, ui: &mut Ui, mut f: XformForm) {
        let some = !self.selected.is_empty();
        let unit = self.doc.job.unit();
        let (icon, title) = xform_title(f.kind);
        let title = if f.zero_only { crate::i18n::tr("X/Y Zero") } else { title };
        // Burin's own head: the tool's icon, large, and its name.
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
            crate::icons::paint(ui.painter(), r, icon, true);
            crate::ui::bold_sized(ui, title, 15.0, theme::TEXT());
        });
        let mut apply_label = Some(crate::i18n::tr("Apply"));
        match f.kind {
            Xform::WaveTexture => self.xform_wave_texture(ui, &mut f, some, unit, &mut apply_label),
            // The machine's zero, on its own: what it is, where it is, and where to put it.
            Xform::Move if f.zero_only => self.xform_zero_only(ui, &mut f, unit, &mut apply_label),
            Xform::Move => self.xform_move(ui, &mut f, unit),
            Xform::Scale => self.xform_scale(ui, &mut f, unit),
            Xform::Rotate => self.xform_rotate(ui, &mut f),
            Xform::Mirror => self.xform_mirror(ui, &mut f, &mut apply_label),
            Xform::Align => self.xform_align(ui, &mut apply_label),
            Xform::Offset => xform_offset(ui, &mut f, unit),
            Xform::BlockCopy => self.xform_block_copy(ui, &mut f, unit, &mut apply_label),
            Xform::CircularCopy => self.xform_circular_copy(ui, &mut f, unit, &mut apply_label),
            Xform::CopyAlong => self.xform_copy_along(ui, &mut f, unit, &mut apply_label),
            Xform::Join => self.xform_join(ui, &mut f, unit, &mut apply_label),
            Xform::Fillet => self.xform_fillet(ui, &mut f, unit, &mut apply_label),
            Xform::Trim => self.xform_trim(ui, &mut f, &mut apply_label),
            Xform::Validate => self.xform_validate(ui, &mut apply_label),
            Xform::Dimension => self.xform_dimension(ui, &mut f, unit, &mut apply_label),
            Xform::Nest => self.xform_nest(ui, &mut f, unit, &mut apply_label),
            Xform::Bulk => {
                apply_label = None;
                self.bulk_form(ui, &mut f, unit);
            }
            Xform::Constraints => {
                apply_label = None;
                self.constraint_form(ui, &mut f);
            }
            Xform::Distort => self.xform_distort(ui, &mut f, &mut apply_label),
            Xform::TextOnCurve => self.xform_text_on_curve(ui, &mut f, unit, &mut apply_label),
        }
        if matches!(self.left, LeftForm::Xform(_)) {
            self.left = LeftForm::Xform(f.clone());
        }
        self.xform_footer(ui, &f, apply_label, some);
    }

    /// The machine's zero, on its own: what it is, where it is, and where to put it.
    fn xform_zero_only(&mut self, ui: &mut Ui, f: &mut XformForm, unit: &'static str, apply_label: &mut Option<&'static str>) {
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            let wording = crate::i18n::tr(
                "The X/Y zero is the point the machine takes as X0 Y0: every position in \
                the toolpaths' files is counted from it. Put it where you will set the machine's zero on the board: \
                a corner, the middle, or a point of the selected shapes.",
            );
            note(ui, wording);
            ui.horizontal(|ui| {
                crate::ui::icon_caps(ui, Icon::Select, crate::i18n::tr("Point of the selection"));
                ui.add_space(12.0);
                anchor_grid(ui, &mut f.anchor, crate::i18n::tr("Anchor"));
            });
        });
        self.zero_card(ui, f.anchor, unit);
        *apply_label = None;
    }

    /// The trim form: how to trim, and whether to join what is left.
    fn xform_trim(&mut self, ui: &mut Ui, f: &mut XformForm, apply_label: &mut Option<&'static str>) {
        use crate::ui::{explain, Pic};
        *apply_label = None;
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            let wording = crate::i18n::tr(
                "To trim overlapping vectors click on sections of vectors you want to \
                delete, or hold the button and sweep across them.",
            );
            explain(ui, Pic::Icon(Icon::Trim), wording);
            explain(
                ui,
                Pic::Icon(Icon::Delete),
                crate::i18n::tr("To delete closed non-overlapping vectors hold down the Shift key when clicking."),
            );
            ui.checkbox(&mut f.rejoin, crate::i18n::tr("Join what's left when closing"));
            if !self.doc.constraints.is_empty() {
                let wording = crate::i18n::tr(
                    "Rules stay on the edges they were on. A dimension on a shortened line \
                    takes its new length, and rules on a removed part are removed.",
                );
                note(ui, wording);
            }
        });
    }

    /// The foot of an Xform form: the Apply and Close buttons, or the Close button alone.
    fn xform_footer(&mut self, ui: &mut Ui, f: &XformForm, apply_label: Option<&'static str>, some: bool) {
        match apply_label {
            Some(label) => {
                let enabled = some || f.kind == Xform::WaveTexture;
                if self.busy_apply.is_some() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(crate::i18n::tr("Working it out..."));
                    });
                } else if self.apply_close(ui, label, enabled) {
                    if matches!(f.kind, Xform::Offset | Xform::WaveTexture) {
                        // Said first, then worked out two frames later, once the window shows it.
                        self.busy_apply = Some(2);
                        ui.ctx().request_repaint();
                    } else {
                        self.apply_xform();
                    }
                }
            }
            None => {
                ui.horizontal(|ui| {
                    ui.add_space((ui.available_width() - 80.0).max(0.0));
                    if wide(ui, crate::i18n::tr("Close"), 74.0).clicked() {
                        if f.kind == Xform::Trim && f.rejoin {
                            self.rejoin_all(f.distance.min(0.01));
                        }
                        self.left = LeftForm::None;
                        self.issues.clear();
                        self.bake_envelope();
                        self.rules.picks.clear();
                        self.rules.hover_elem = None;
                    }
                });
            }
        }
    }

    /// The settings of Xform::WaveTexture.
    fn xform_wave_texture(
        &mut self,
        ui: &mut Ui,
        f: &mut XformForm,
        some: bool,
        unit: &'static str,
        apply_label: &mut Option<&'static str>,
    ) {
        use crate::ui::icon_caps;
        *apply_label = Some(crate::i18n::tr("Create"));
        note(
            ui,
            if some {
                crate::i18n::tr("Fills the selected closed shapes. The lines show on the sheet as you change the settings.")
            } else {
                crate::i18n::tr(
                    "Fills the whole material (select closed shapes to fill only them). The lines show on \
                    the sheet as you change the settings.",
                )
            },
        );
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::Rotate, crate::i18n::tr("Angle"));
            ui.horizontal(|ui| {
                ui.add(egui::Slider::new(&mut f.angle, -90.0..=90.0).show_value(false));
                crate::ui::number(ui, &mut f.angle, 46.0);
                ui.label(crate::i18n::tr("degrees"));
            });
            f.angle = f.angle.clamp(-90.0, 90.0);
        });
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::Measure, crate::i18n::tr("Line spacing"));
            labelled(ui, crate::i18n::tr("Largest gap"), theme::LABEL_AUTO, &mut f.spacing, theme::FIELD_FORM, unit);
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Variation"));
                ui.add(egui::Slider::new(&mut f.wave_variation, 0.0..=0.9).show_value(false));
            });
        });
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::TpTexture, crate::i18n::tr("Waves"));
            labelled(ui, crate::i18n::tr("Amplitude"), theme::LABEL_AUTO, &mut f.wave_amplitude, theme::FIELD_FORM, unit);
            labelled(ui, crate::i18n::tr("Length"), theme::LABEL_AUTO, &mut f.wave_length, theme::FIELD_FORM, unit);
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Noise"));
                ui.add(egui::Slider::new(&mut f.wave_noise, 0.0..=1.0).show_value(false));
            });
        });
        card(ui, |ui| {
            ui.checkbox(&mut f.wave_layer, crate::i18n::tr("Put the lines on a layer"));
            ui.add_enabled_ui(f.wave_layer, |ui| {
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Name"));
                    ui.add(egui::TextEdit::singleline(&mut f.wave_layer_name).desired_width(120.0).hint_text(crate::i18n::tr("Texture")));
                });
            });
        });
        f.spacing = f.spacing.max(0.0);
        f.wave_length = f.wave_length.max(0.0);
    }

    /// The settings of Xform::Move.
    fn xform_move(&mut self, ui: &mut Ui, f: &mut XformForm, unit: &'static str) {
        use crate::ui::{explain, icon_caps, pictured_pills, Pic};
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.horizontal(|ui| {
                icon_caps(ui, Icon::Select, crate::i18n::tr("Held by"));
                ui.add_space(12.0);
                anchor_grid(ui, &mut f.anchor, crate::i18n::tr("Anchor"));
            });
            let before = f.absolute;
            if let Some(k) = pictured_pills(
                ui,
                &[(Some(Pic::MoveTo), crate::i18n::tr("To a place")), (Some(Pic::MoveBy), crate::i18n::tr("By a distance"))],
                if f.absolute { 0 } else { 1 },
            ) {
                f.absolute = k == 0;
            }
            if before != f.absolute {
                if f.absolute {
                    if let Some((lo, hi)) = self.selected_bbox() {
                        let at = crate::edit::anchor_point(lo, hi, f.anchor);
                        (f.dx, f.dy) = (at[0], at[1]);
                    }
                } else {
                    (f.dx, f.dy) = (0.0, 0.0);
                }
            }
            explain(
                ui,
                if f.absolute { Pic::MoveTo } else { Pic::MoveBy },
                if f.absolute {
                    crate::i18n::tr("The point it's held by goes to X, Y, counted from the job's zero.")
                } else {
                    crate::i18n::tr("Everything moves X across and Y up from where it is.")
                },
            );
            // An absolute position counts from the job's origin; a relative one is only a distance.
            let zero = if f.absolute { self.doc.job.origin() } else { [0.0, 0.0] };
            ui.horizontal(|ui| {
                labelled_from(ui, "X", theme::LABEL_AXIS, &mut f.dx, zero[0], theme::FIELD_FORM_WIDER, "");
                labelled_from(ui, "Y", theme::LABEL_AXIS, &mut f.dy, zero[1], theme::FIELD_FORM_WIDER, unit);
            });
        });
    }

    /// With turned shapes chosen: whether the form follows their own box, or the sheet.
    fn own_box_choice(&mut self, ui: &mut Ui, f: &mut XformForm) {
        use crate::ui::{icon_caps, worded_button};
        let Some(b) = self.box_turned() else { return };
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::Rotate, crate::i18n::tr("Turned shape"));
            let turn = crate::toolpath::trim((b.angle * 10.0).round() / 10.0);
            ui.checkbox(&mut f.own_box, tf!("Follow its turn ({turn}°)"));
            if worded_button(ui, true, Icon::Rect, crate::i18n::tr("Straighten its box"))
                .on_hover_text(crate::i18n::tr("The shape stays as it is; its handles are straight on the sheet again."))
                .clicked()
            {
                self.straighten_box();
            }
        });
    }

    /// The settings of Xform::Scale.
    fn xform_scale(&mut self, ui: &mut Ui, f: &mut XformForm, unit: &'static str) {
        use crate::ui::icon_caps;
        self.own_box_choice(ui, f);
        let size = self.box_for(f).map_or([0.0, 0.0], |b| [b.hi[0] - b.lo[0], b.hi[1] - b.lo[1]]);
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.horizontal(|ui| {
                icon_caps(ui, Icon::Select, crate::i18n::tr("Grows from"));
                ui.add_space(12.0);
                anchor_grid(ui, &mut f.anchor, crate::i18n::tr("Anchor"));
            });
            icon_caps(ui, Icon::Measure, crate::i18n::tr("Size"));
            let mut w = size[0] * f.sx / 100.0;
            ui.horizontal(|ui| {
                if labelled(ui, crate::i18n::tr("Width"), theme::LABEL_SIZE_FORM, &mut w, theme::FIELD_FORM_WIDE, unit) && size[0] > 0.0 {
                    f.sx = w / size[0] * 100.0;
                }
                labelled(ui, "", theme::LABEL_INDENT_2, &mut f.sx, theme::FIELD_PERCENT, "%");
            });
            if f.keep_ratio {
                f.sy = f.sx;
            }
            let mut h = size[1] * f.sy / 100.0;
            ui.horizontal(|ui| {
                if labelled(ui, crate::i18n::tr("Height"), theme::LABEL_SIZE_FORM, &mut h, theme::FIELD_FORM_WIDE, unit) && size[1] > 0.0 {
                    f.sy = h / size[1] * 100.0;
                    if f.keep_ratio {
                        f.sx = f.sy;
                    }
                }
                labelled(ui, "", theme::LABEL_INDENT_2, &mut f.sy, theme::FIELD_PERCENT, "%");
            });
            ui.checkbox(&mut f.keep_ratio, crate::i18n::tr("Keep the proportions"));
            ui.checkbox(&mut f.each, crate::i18n::tr("Each shape on its own"));
        });
    }

    /// The settings of Xform::Rotate.
    fn xform_rotate(&mut self, ui: &mut Ui, f: &mut XformForm) {
        use crate::ui::{icon_caps, pills};
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::Select, crate::i18n::tr("Turns around"));
            ui.horizontal(|ui| {
                let before = f.anchor;
                ui.vertical(|ui| anchor_grid(ui, &mut f.anchor, crate::i18n::tr("Pivot")));
                if f.anchor != before {
                    if let Some((lo, hi)) = self.moving_bbox() {
                        f.pivot = crate::edit::anchor_point(lo, hi, f.anchor);
                    }
                }
                ui.vertical(|ui| {
                    let zero = self.doc.job.origin();
                    labelled_from(ui, "X", theme::LABEL_AXIS, &mut f.pivot[0], zero[0], theme::FIELD_PIVOT, "");
                    labelled_from(ui, "Y", theme::LABEL_AXIS, &mut f.pivot[1], zero[1], theme::FIELD_PIVOT, "");
                });
            });
            icon_caps(ui, Icon::Rotate, crate::i18n::tr("By"));
            ui.horizontal(|ui| {
                crate::ui::number(ui, &mut f.angle, 56.0);
                ui.label("°");
                let quick = [-90.0, 90.0, 180.0];
                let at = quick.iter().position(|a| (f.angle - *a).abs() < crate::geom::SAME).unwrap_or(9);
                if let Some(k) = pills(ui, &["-90°", "90°", "180°"], at) {
                    f.angle = quick[k];
                }
            });
            ui.checkbox(&mut f.each, crate::i18n::tr("Each shape on its own, around the anchor"));
        });
    }

    /// The settings of Xform::Mirror.
    fn xform_mirror(&mut self, ui: &mut Ui, f: &mut XformForm, apply_label: &mut Option<&'static str>) {
        use crate::ui::{icon_caps, pic_button, Pic};
        *apply_label = None;
        let mut go: Option<(bool, Option<Edge>, bool)> = None;
        self.own_box_choice(ui, f);
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::Mirror, crate::i18n::tr("Flip in place"));
            ui.horizontal_wrapped(|ui| {
                if pic_button(ui, Pic::FlipLeftRight, crate::i18n::tr("Left to right")).clicked() {
                    go = Some((true, None, f.about_job));
                }
                if pic_button(ui, Pic::FlipTopBottom, crate::i18n::tr("Top to bottom")).clicked() {
                    go = Some((false, None, f.about_job));
                }
            });
            ui.checkbox(&mut f.about_job, crate::i18n::tr("Around the middle of the job"));
            icon_caps(ui, Icon::Mirror, crate::i18n::tr("Flip over an edge"));
            ui.horizontal_wrapped(|ui| {
                for (pic, name, h, edge) in [
                    (Pic::FlipEdgeLeft, crate::i18n::tr("Left"), true, Edge::Left),
                    (Pic::FlipEdgeRight, crate::i18n::tr("Right"), true, Edge::Right),
                    (Pic::FlipEdgeTop, crate::i18n::tr("Top"), false, Edge::Top),
                    (Pic::FlipEdgeBottom, crate::i18n::tr("Bottom"), false, Edge::Bottom),
                ] {
                    if pic_button(ui, pic, name).clicked() {
                        go = Some((h, Some(edge), false));
                    }
                }
            });
            ui.checkbox(&mut f.copy, crate::i18n::tr("Keep the original and flip a copy"));
        });
        if let Some((h, edge, job)) = go {
            match self.box_turned().filter(|_| f.own_box && !job) {
                Some(b) => self.mirror_in_box(b, h, edge, f.copy),
                None => self.mirror(h, edge, job, f.copy),
            }
        }
    }

    /// The settings of Xform::Align.
    fn xform_align(&mut self, ui: &mut Ui, apply_label: &mut Option<&'static str>) {
        use crate::ui::{icon_caps, pic_button, Pic};
        *apply_label = None;
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::JobSetup, crate::i18n::tr("On the board"));
            ui.horizontal_wrapped(|ui| {
                for (pic, label, x, y) in [
                    (Pic::AlignLeft, crate::i18n::tr("Left"), Some(-1), None),
                    (Pic::AlignCentreX, crate::i18n::tr("Center X"), Some(0), None),
                    (Pic::AlignRight, crate::i18n::tr("Right"), Some(1), None),
                    (Pic::AlignTop, crate::i18n::tr("Top"), None, Some(1)),
                    (Pic::AlignCentreY, crate::i18n::tr("Center Y"), None, Some(0)),
                    (Pic::AlignBottom, crate::i18n::tr("Bottom"), None, Some(-1)),
                    (Pic::AlignCentre, crate::i18n::tr("Center"), Some(0), Some(0)),
                ] {
                    if pic_button(ui, pic, label).clicked() {
                        self.align_selected(x, y);
                    }
                }
            });
        });
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::Select, crate::i18n::tr("On the last shape picked"));
            ui.horizontal_wrapped(|ui| {
                if pic_button(ui, Pic::AlignCentreX, "X").clicked() {
                    self.align_to_last_center(true, false);
                }
                if pic_button(ui, Pic::AlignCentre, crate::i18n::tr("Both")).clicked() {
                    self.align_to_last_center(true, true);
                }
                if pic_button(ui, Pic::AlignCentreY, "Y").clicked() {
                    self.align_to_last_center(false, true);
                }
            });
            for (label, inside) in [(crate::i18n::tr("Inside Edge"), true), (crate::i18n::tr("Outside Edge"), false)] {
                ui.label(RichText::new(label).size(12.0).color(theme::MUTED()));
                ui.horizontal_wrapped(|ui| {
                    for (pic, name, edge) in [
                        (Pic::AlignLeft, crate::i18n::tr("Left"), Edge::Left),
                        (Pic::AlignRight, crate::i18n::tr("Right"), Edge::Right),
                        (Pic::AlignTop, crate::i18n::tr("Top"), Edge::Top),
                        (Pic::AlignBottom, crate::i18n::tr("Bottom"), Edge::Bottom),
                    ] {
                        let response = pic_button(ui, pic, name);
                        label_widget(&response, &format!("{label} {name}"));
                        if response.clicked() {
                            self.align_to_last_edge(edge, inside);
                        }
                    }
                });
            }
        });
        card(ui, |ui| {
            icon_caps(ui, Icon::BlockCopy, crate::i18n::tr("Even gaps between them"));
            ui.horizontal_wrapped(|ui| {
                if pic_button(ui, Pic::SpaceAcross, crate::i18n::tr("Across")).clicked() {
                    self.space_selection(true);
                }
                if pic_button(ui, Pic::SpaceUpDown, crate::i18n::tr("Up and Down")).clicked() {
                    self.space_selection(false);
                }
            });
        });
    }

    /// The settings of Xform::BlockCopy.
    fn xform_block_copy(&mut self, ui: &mut Ui, f: &mut XformForm, unit: &'static str, apply_label: &mut Option<&'static str>) {
        use crate::ui::{icon_caps, pictured_pills, Pic};
        *apply_label = Some(crate::i18n::tr("Copy"));
        let size = self.selected_bbox().map_or([0.0, 0.0], |(lo, hi)| [hi[0] - lo[0], hi[1] - lo[1]]);
        copies_grid_preview(ui, f.rows.max(1), f.cols.max(1), f.shift);
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            note(ui, &tf!("Each one is {} × {} {unit}.", toolpath::trim(size[0]), toolpath::trim(size[1])));
            icon_caps(ui, Icon::BlockCopy, crate::i18n::tr("How many"));
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Rows (Y)"));
                count_box(ui, &mut f.rows, 44.0);
                ui.label(crate::i18n::tr("Columns"));
                count_box(ui, &mut f.cols, 44.0);
            });
            icon_caps(ui, Icon::Move, crate::i18n::tr("Which way"));
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Columns"));
                if let Some(k) = pictured_pills(
                    ui,
                    &[(None, crate::i18n::tr("To the right")), (None, crate::i18n::tr("To the left"))],
                    usize::from(f.copy_left),
                ) {
                    f.copy_left = k == 1;
                }
            });
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Rows"));
                if let Some(k) = pictured_pills(
                    ui,
                    &[(None, crate::i18n::tr("Upwards")), (None, crate::i18n::tr("Downwards"))],
                    usize::from(f.copy_down),
                ) {
                    f.copy_down = k == 1;
                }
            });
            icon_caps(ui, Icon::Measure, crate::i18n::tr("Spacing"));
            if let Some(k) = pictured_pills(
                ui,
                &[(Some(Pic::GridGap), crate::i18n::tr("Gap")), (Some(Pic::GridOffset), crate::i18n::tr("Offset"))],
                usize::from(f.use_offset),
            ) {
                f.use_offset = k == 1;
            }
            grid_spacing_fields(ui, f.use_offset, &mut f.dx, &mut f.dy, &mut f.shift, unit);
            ui.checkbox(&mut f.group, crate::i18n::tr("Group Copies"));
        });
    }

    /// The settings of Xform::CircularCopy.
    fn xform_circular_copy(&mut self, ui: &mut Ui, f: &mut XformForm, unit: &'static str, apply_label: &mut Option<&'static str>) {
        use crate::ui::{explain, icon_caps, pictured_pills, Pic};
        *apply_label = Some(crate::i18n::tr("Copy"));
        copies_round_preview(ui, f.count.max(1), f.rotate_copies);
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::CircularCopy, crate::i18n::tr("Round the point at"));
            ui.horizontal(|ui| {
                labelled(ui, "X", theme::LABEL_AXIS, &mut f.dx, theme::FIELD_FORM, "");
                labelled(ui, "Y", theme::LABEL_AXIS, &mut f.dy, theme::FIELD_FORM, unit);
            });
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Number of items"));
                count_box(ui, &mut f.count, 44.0);
            });
            ui.checkbox(&mut f.rotate_copies, crate::i18n::tr("Rotate Copies"));
            icon_caps(ui, Icon::Rotate, crate::i18n::tr("Angle"));
            let before = f.total_angle;
            if let Some(k) = pictured_pills(
                ui,
                &[(Some(Pic::TotalAngle), crate::i18n::tr("Total Angle")), (Some(Pic::StepAngle), crate::i18n::tr("Step Angle"))],
                if f.total_angle { 0 } else { 1 },
            ) {
                f.total_angle = k == 0;
            }
            if before != f.total_angle {
                let n = f.count.max(1) as f64;
                f.angle = if f.total_angle { f.angle * n } else { f.angle / n };
            }
            explain(
                ui,
                if f.total_angle { Pic::TotalAngle } else { Pic::StepAngle },
                if f.total_angle {
                    crate::i18n::tr("The copies share this angle between them.")
                } else {
                    crate::i18n::tr("Each copy turns this much from the one before.")
                },
            );
            ui.horizontal(|ui| {
                crate::ui::number(ui, &mut f.angle, 60.0);
                ui.label("°");
            });
            ui.checkbox(&mut f.group, crate::i18n::tr("Group Copies"));
        });
    }

    /// The settings of Xform::CopyAlong.
    fn xform_copy_along(&mut self, ui: &mut Ui, f: &mut XformForm, unit: &'static str, apply_label: &mut Option<&'static str>) {
        use crate::ui::{explain, icon_caps, pictured_pills, Pic};
        *apply_label = Some(crate::i18n::tr("Copy"));
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::CopyAlong, crate::i18n::tr("What goes along the line"));
            if let Some(k) = pictured_pills(
                ui,
                &[(Some(Pic::AlongObjects), crate::i18n::tr("The shape picked")), (Some(Pic::AlongCircles), crate::i18n::tr("Circles"))],
                usize::from(f.copy_circles),
            ) {
                f.copy_circles = k == 1;
            }
            if f.copy_circles {
                labelled(ui, crate::i18n::tr("Diameter"), theme::LABEL_AUTO, &mut f.size, theme::FIELD_FORM, unit);
            } else {
                explain(ui, Pic::AlongObjects, crate::i18n::tr("Select the object to copy, then one vector to copy it along."));
            }
            icon_caps(ui, Icon::Measure, crate::i18n::tr("How they're spaced"));
            if let Some(k) = pictured_pills(
                ui,
                &[(Some(Pic::ByDistance), crate::i18n::tr("A set distance apart")), (Some(Pic::ByCount), crate::i18n::tr("A set number"))],
                usize::from(f.by_number),
            ) {
                f.by_number = k == 1;
            }
            if f.by_number {
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Number of copies"));
                    count_box(ui, &mut f.count, 44.0);
                });
            } else {
                labelled(ui, crate::i18n::tr("Distance between copies"), theme::LABEL_AUTO, &mut f.distance, theme::FIELD_FORM, unit);
                ui.checkbox(&mut f.even, crate::i18n::tr("Force even spacing"));
            }
            ui.checkbox(&mut f.align, crate::i18n::tr("Turn them to follow the line"));
            ui.checkbox(&mut f.new_layer, crate::i18n::tr("Create copies on new layer"));
            ui.checkbox(&mut f.reverse, crate::i18n::tr("Start from the other end"));
        });
    }

    /// The settings of Xform::Join.
    fn xform_join(&mut self, ui: &mut Ui, f: &mut XformForm, unit: &'static str, apply_label: &mut Option<&'static str>) {
        use crate::ui::{explain, icon_caps, Pic};
        *apply_label = Some(crate::i18n::tr("Join"));
        let (before, after) = self.join_counts(f.distance);
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            explain(ui, Pic::JoinEnds, crate::i18n::tr("Ends closer than the gap below are joined into one line or a closed shape."));
            labelled(ui, crate::i18n::tr("Gap"), theme::LABEL_AUTO, &mut f.distance, theme::FIELD_FORM_WIDER, unit);
            icon_caps(ui, Icon::Select, crate::i18n::tr("Shapes"));
            egui::Grid::new("join_counts").num_columns(3).show(ui, |ui| {
                ui.label("");
                ui.label(RichText::new(crate::i18n::tr("now")).color(theme::MUTED()));
                ui.label(RichText::new(crate::i18n::tr("after")).color(theme::MUTED()));
                ui.end_row();
                ui.label(crate::i18n::tr("closed"));
                ui.label(before[0].to_string());
                ui.label(RichText::new(after[0].to_string()).strong());
                ui.end_row();
                ui.label(crate::i18n::tr("open"));
                ui.label(before[1].to_string());
                ui.label(RichText::new(after[1].to_string()).strong());
                ui.end_row();
            });
        });
    }

    /// The settings of Xform::Fillet.
    fn xform_fillet(&mut self, ui: &mut Ui, f: &mut XformForm, unit: &'static str, apply_label: &mut Option<&'static str>) {
        use crate::ui::{explain, pictured_pills, Pic};
        *apply_label = None;
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            let kinds = [FilletKind::Normal, FilletKind::DogBone, FilletKind::TBone, FilletKind::Loop];
            let pics = [Pic::FilletNormal, Pic::FilletDogBone, Pic::FilletTBone, Pic::FilletLoop];
            let at = kinds.iter().position(|k| *k == f.fillet).unwrap_or(0);
            if let Some(k) = pictured_pills(
                ui,
                &[
                    (Some(pics[0]), crate::i18n::tr("Rounded")),
                    (Some(pics[1]), crate::i18n::tr("Dog-bone")),
                    (Some(pics[2]), crate::i18n::tr("T-bone")),
                    (Some(pics[3]), crate::i18n::tr("Plasma / drag knife")),
                ],
                at,
            ) {
                f.fillet = kinds[k];
            }
            explain(
                ui,
                pics[at],
                match f.fillet {
                    FilletKind::Normal => crate::i18n::tr(
                        "Click on an angled corner to change it into a circular fillet. \
                    Undo removes a fillet.",
                    ),
                    FilletKind::DogBone => crate::i18n::tr("Clears inside corners so slotted pieces fit together."),
                    FilletKind::TBone => crate::i18n::tr(
                        "The same clearance, for when the slot is the same size as the \
                    tool. It goes along the side you click nearer to: click a little on one side of the corner or \
                    the other.",
                    ),
                    FilletKind::Loop => crate::i18n::tr(
                        "A loop outside the corner, for a plasma torch or a drag knife to \
                    turn without stopping.",
                    ),
                },
            );
            labelled(ui, crate::i18n::tr("Radius or tool"), theme::LABEL_AUTO, &mut f.distance, theme::FIELD_FORM, unit);
        });
    }

    /// The settings of Xform::Validate.
    fn xform_validate(&mut self, ui: &mut Ui, apply_label: &mut Option<&'static str>) {
        use crate::ui::{draw_pic, explain, Pic};
        *apply_label = None;
        let zero = self.issues.iter().filter(|i| i.kind == crate::edit::IssueKind::ZeroLength).count();
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            explain(
                ui,
                Pic::Icon(Icon::Validate),
                crate::i18n::tr("Looks for what would trouble a toolpath. With nothing selected, it looks at every visible shape."),
            );
            for (name, what, colour, kind, pic) in [
                (
                    crate::i18n::tr("Zero-length"),
                    crate::i18n::tr("a span with no length"),
                    theme::RAPID,
                    crate::edit::IssueKind::ZeroLength,
                    Pic::IssueZero,
                ),
                (
                    crate::i18n::tr("Overlaps"),
                    crate::i18n::tr("lines lying on each other"),
                    theme::WARNING,
                    crate::edit::IssueKind::Overlap,
                    Pic::IssueOverlap,
                ),
                (
                    crate::i18n::tr("Intersections"),
                    crate::i18n::tr("a shape crossing itself or another"),
                    theme::CUT,
                    crate::edit::IssueKind::Intersection,
                    Pic::IssueCross,
                ),
            ] {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
                    ui.painter().rect_filled(r, 6.0, theme::CARD());
                    draw_pic(ui.painter(), r.shrink(4.0), pic, colour);
                    let n = self.issues.iter().filter(|i| i.kind == kind).count();
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(RichText::new(format!("{name}: {n}")).strong());
                        ui.label(RichText::new(what).size(11.0).color(theme::MUTED()));
                    });
                });
            }
            if crate::ui::worded_button(ui, true, Icon::Validate, crate::i18n::tr("Look for problems")).clicked() {
                self.validate();
            }
            if crate::ui::worded_button(ui, zero > 0, Icon::Delete, crate::i18n::tr("Remove the spans with no length")).clicked() {
                self.fix_zero_length();
            }
        });
    }

    /// The settings of Xform::Dimension.
    fn xform_dimension(&mut self, ui: &mut Ui, f: &mut XformForm, unit: &'static str, apply_label: &mut Option<&'static str>) {
        use crate::ui::{explain, icon_caps, pictured_pills, Pic};
        *apply_label = None;
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            let kinds = [DimKind::Length, DimKind::Vertical, DimKind::Horizontal];
            let at = kinds.iter().position(|k| *k == f.dim).unwrap_or(0);
            if let Some(k) = pictured_pills(
                ui,
                &[
                    (Some(Pic::DimAlong), crate::i18n::tr("Along")),
                    (Some(Pic::DimVertical), crate::i18n::tr("Up")),
                    (Some(Pic::DimHorizontal), crate::i18n::tr("Across")),
                ],
                at,
            ) {
                f.dim = kinds[k];
            }
            explain(
                ui,
                [Pic::DimAlong, Pic::DimVertical, Pic::DimHorizontal][at],
                crate::i18n::tr("Drag on the sheet from the first point to the second."),
            );
            icon_caps(ui, Icon::Text, crate::i18n::tr("Text"));
            ui.horizontal(|ui| {
                labelled(ui, crate::i18n::tr("Height"), theme::LABEL_AUTO, &mut f.size, theme::FIELD_TOOLPATH, unit);
            });
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Decimal places"));
                count_box(ui, &mut f.decimals, 44.0);
            });
            labelled(ui, crate::i18n::tr("Away from the shape"), theme::LABEL_AUTO, &mut f.distance, theme::FIELD_TOOLPATH, unit);
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Own words"));
                ui.add(TextEdit::singleline(&mut f.text).desired_width(110.0).hint_text(crate::i18n::tr("the length")));
            });
            note(ui, crate::i18n::tr("Dimensions go on a layer named Dimensions."));
            note(ui, crate::i18n::tr("A dimension chosen on the sheet shows handles: drag its ends, its line or its text."));
        });
    }

    /// Which sheet nesting fills.
    fn nest_where(&mut self, ui: &mut Ui, f: &mut XformForm) {
        use crate::nesting::OnSheet;
        ui.horizontal(|ui| {
            ui.label(crate::i18n::tr("Nest on"));
            let before = f.nest.sheet;
            let says = |app: &App, s: OnSheet| match s {
                OnSheet::Number(k) if k < app.doc.sheet_count() && k != app.doc.active_sheet as usize => app.doc.sheet_name(k),
                OnSheet::New => crate::i18n::tr("A new sheet").to_string(),
                _ => crate::i18n::tr("This sheet").to_string(),
            };
            egui::ComboBox::from_id_salt("nest-sheet").selected_text(says(self, f.nest.sheet)).width(130.0).show_ui(ui, |ui| {
                ui.selectable_value(&mut f.nest.sheet, OnSheet::Shown, says(self, OnSheet::Shown));
                for k in (0..self.doc.sheet_count()).filter(|k| *k != self.doc.active_sheet as usize) {
                    ui.selectable_value(&mut f.nest.sheet, OnSheet::Number(k), says(self, OnSheet::Number(k)));
                }
                ui.selectable_value(&mut f.nest.sheet, OnSheet::New, says(self, OnSheet::New));
            });
            // Another sheet may well hold something.
            if f.nest.sheet != before && matches!(f.nest.sheet, OnSheet::Number(_)) {
                f.nest.around = true;
            }
        });
        ui.checkbox(&mut f.nest.around, crate::i18n::tr("Keep clear of what is on it already"));
    }

    /// The settings of Xform::Nest.
    fn xform_nest(&mut self, ui: &mut Ui, f: &mut XformForm, unit: &'static str, apply_label: &mut Option<&'static str>) {
        *apply_label = Some(crate::i18n::tr("Nest"));
        card(ui, |ui| {
            use crate::ui::{icon_caps, pictured_pills, Pic};
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::Tools, crate::i18n::tr("Gaps around the parts"));
            labelled(ui, crate::i18n::tr("Tool Dia. (D)"), theme::LABEL_NEST_ROWS, &mut f.tool_dia, theme::FIELD_FORM, unit);
            labelled(ui, crate::i18n::tr("Clearance"), theme::LABEL_NEST_ROWS, &mut f.clearance, theme::FIELD_FORM, unit);
            labelled(ui, crate::i18n::tr("Border Gap"), theme::LABEL_NEST_ROWS, &mut f.border, theme::FIELD_FORM, unit);
            icon_caps(ui, Icon::JobSetup, crate::i18n::tr("On the sheet"));
            ui.add_enabled_ui(!f.into_boundary, |ui| self.nest_where(ui, f));
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Nest from"));
                ui.add_space(14.0);
                anchor_grid_with(ui, &mut f.anchor, crate::i18n::tr("Nest from"), false);
                if f.anchor == Datum::Centre {
                    f.anchor = Datum::BottomLeft;
                }
            });
            if let Some(k) = pictured_pills(
                ui,
                &[(Some(Pic::NestAlongX), crate::i18n::tr("Along X")), (Some(Pic::NestAlongY), crate::i18n::tr("Along Y"))],
                if f.along_x { 0 } else { 1 },
            ) {
                f.along_x = k == 0;
            }
            ui.checkbox(&mut f.nest_turn, crate::i18n::tr("Allow rotation"));
            ui.add_enabled_ui(f.nest_turn, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(20.0);
                    ui.label(crate::i18n::tr("Angle step"));
                    crate::ui::number(ui, &mut f.nest_step, 44.0);
                    ui.label("°");
                });
            });
            icon_caps(ui, Icon::Nest, crate::i18n::tr("Packing"));
            // Copies of the chosen parts, kept with each shape.
            // The box shows each chosen shape's count, 1 when it
            // has none; the box shows it when they all agree and stays empty when they don't.
            let first = self.selected.first().copied();
            let counts: Vec<u16> = self.selected.iter().map(|id| self.doc.nest_copies.get(id).copied().unwrap_or(1)).collect();
            let agreed = counts.windows(2).all(|w| w[0] == w[1]);
            let shown = counts.first().copied().unwrap_or(1);
            let mut text = if agreed { shown.to_string() } else { String::new() };
            let before = text.clone();
            ui.add_enabled_ui(first.is_some(), |ui| {
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Copies of the selected parts"));
                    ui.add(egui::TextEdit::singleline(&mut text).desired_width(44.0).hint_text(if agreed { "" } else { "–" }));
                });
            });
            let wanted = if text != before { crate::ui::typed_value(&text).map(|v| v.round().clamp(1.0, 999.0) as u16) } else { None };
            if let (Some(copies), Some(_)) = (wanted, first) {
                for id in self.selected.clone() {
                    if copies > 1 {
                        self.doc.nest_copies.insert(id, copies);
                    } else {
                        self.doc.nest_copies.remove(&id);
                    }
                }
                self.dirty = true;
            }
            // Ticked when every chosen shape fills the room left.
            let mut fills = first.is_some() && self.selected.iter().all(|id| self.doc.nest_fill.contains(id));
            let tick = ui
                .add_enabled(
                    first.is_some(),
                    egui::Checkbox::new(&mut fills, crate::i18n::tr("Fill the room left with the selected parts")),
                )
                .on_hover_text(crate::i18n::tr(
                    "Choose the parts to copy and tick this, then choose them all and nest: the others are laid out first. Asked for once.",
                ));
            if tick.changed() {
                for id in &self.selected {
                    if fills {
                        self.doc.nest_fill.insert(*id);
                    } else {
                        self.doc.nest_fill.remove(id);
                    }
                }
                self.dirty = true;
            }
            if self.doc.job.two_sided || !self.doc.components.is_empty() {
                ui.checkbox(&mut f.nest.along, crate::i18n::tr("3D shapes and the other face go along"))
                    .on_hover_text(crate::i18n::tr("The 3D shapes over a part, and what is drawn on its other face, move with it."));
            }
            ui.checkbox(&mut f.part_in_part, crate::i18n::tr("Part in part"))
                .on_hover_text(crate::i18n::tr("Small parts go in the holes of bigger ones."));
            ui.checkbox(&mut f.by_shape, crate::i18n::tr("Nest by true shape"))
                .on_hover_text(crate::i18n::tr("Parts fit together by their real outline, not their box. Slower."));
            ui.add_enabled_ui(f.by_shape, |ui| {
                ui.checkbox(&mut f.nest_mirror, crate::i18n::tr("Mirror parts to find best fit"));
            });
            ui.checkbox(&mut f.into_boundary, crate::i18n::tr("Last vector is nest boundary"))
                .on_hover_text(crate::i18n::tr("Select the parts, then the closed outline to nest them in, last."));
            note(ui, crate::i18n::tr("Parts are packed in rows by their outer box. Those that don't fit go on new sheets."));
            let found = self.nest_parts();
            ui.horizontal_wrapped(|ui| {
                let dot = |ui: &mut Ui, colour: egui::Color32| {
                    let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                    ui.painter().circle_stroke(r.center(), 4.0, egui::Stroke::new(2.0, colour));
                };
                dot(ui, theme::ACCENT);
                ui.label(tf!("Parts: {}", found.parts));
                dot(ui, theme::NEST_HOLE);
                ui.label(tf!("Holes: {}", found.holes.len()));
            });
            if found.left_out > 0 {
                note(ui, &tf!("Left where they are, having no closed outline: {}", found.left_out));
            }
            // None of these goes below 0.
            for v in [&mut f.tool_dia, &mut f.clearance, &mut f.border, &mut f.nest_step] {
                *v = crate::nesting::nest_value(*v);
            }
        });
    }

    /// The settings of Xform::Distort.
    fn xform_distort(&mut self, ui: &mut Ui, f: &mut XformForm, apply_label: &mut Option<&'static str>) {
        *apply_label = None;
        use crate::distort::EnvelopeKind;
        if f.envelope_kind == EnvelopeKind::BoundingBox && self.envelope.is_none() {
            self.own_box_choice(ui, f);
        }
        card(ui, |ui| {
            crate::ui::icon_caps(ui, Icon::Distort, crate::i18n::tr("Create Envelope"));
            let wording = crate::i18n::tr(
                "Select the object to distort and (optionally) one or two open vectors to \
                define the bottom and top of the initial distortion envelope.",
            );
            ui.label(wording);
            ui.add_space(theme::GAP_GROUP);
            let kinds = [EnvelopeKind::BoundingBox, EnvelopeKind::OneCurve, EnvelopeKind::TwoCurves];
            let at = kinds.iter().position(|k| *k == f.envelope_kind).unwrap_or(0);
            if let Some(k) = crate::ui::pictured_pills(
                ui,
                &[
                    (Some(crate::ui::Pic::EnvelopeBox), crate::i18n::tr("Bounding Box")),
                    (Some(crate::ui::Pic::EnvelopeOneCurve), crate::i18n::tr("Above a Single Curve")),
                    (Some(crate::ui::Pic::EnvelopeTwoCurves), crate::i18n::tr("Between Two Curves")),
                ],
                at,
            ) {
                f.envelope_kind = kinds[k];
            }
            ui.add_space(theme::GAP_GROUP);
            let check = self.envelope_check(f.envelope_kind);
            match &check {
                Ok(()) => {
                    ui.colored_label(egui::Color32::from_rgb(120, 214, 140), crate::i18n::tr("Selected vectors are valid."));
                }
                Err(why) => {
                    ui.colored_label(theme::ERROR, why);
                }
            }
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let active = self.envelope.is_some();
                    if ui
                        .add_enabled(check.is_ok() && !active, egui::Button::new(crate::i18n::tr("Apply")).min_size(vec2(74.0, 20.0)))
                        .clicked()
                    {
                        self.apply_envelope(f.envelope_kind);
                    }
                });
            });
        });
        card(ui, |ui| {
            crate::ui::icon_caps(ui, Icon::Edit, crate::i18n::tr("Edit Envelope"));
            let active = self.envelope.is_some();
            let handles = self.envelope.as_ref().is_some_and(|e| e.has_handles());
            ui.label(if handles {
                crate::i18n::tr("Drag the four corners on the sheet to reshape the object.")
            } else if active {
                crate::i18n::tr("The object follows the curves you chose.")
            } else {
                crate::i18n::tr("Apply an envelope to edit it here.")
            });
            if ui
                .add_enabled(active, egui::Button::new(crate::i18n::tr("Bake Distortion")).min_size(vec2(ui.available_width() - 2.0, 20.0)))
                .clicked()
            {
                self.bake_envelope();
            }
        });
    }

    /// Lists the alike shapes on the sheet, and changes the selected ones together.
    fn bulk_form(&mut self, ui: &mut Ui, f: &mut XformForm, unit: &str) {
        use crate::bulk::{classify, Class};
        card(ui, |ui| {
            crate::ui::icon_caps(ui, Icon::Similar, crate::i18n::tr("Shapes on the sheet"));
            note(ui, crate::i18n::tr("Click a line to select all the shapes in it."));
            let groups = self.similar_groups(f.tolerance, f.layer_only);
            if groups.is_empty() {
                note(ui, crate::i18n::tr("Nothing drawn yet."));
            }
            egui::ScrollArea::vertical().max_height(190.0).id_salt("similar_groups").show(ui, |ui| {
                for g in &groups {
                    let chosen = g.ids.iter().all(|id| self.selected.contains(id)) && g.ids.len() == self.selected.len();
                    let text = format!("{} x  {}", g.ids.len(), g.class.describe(unit));
                    // Each line with a picture of its kind of shape.
                    let icon = match g.class {
                        Class::Circle { .. } => Icon::Circle,
                        Class::Rectangle { .. } => Icon::Rect,
                        Class::Other { .. } => Icon::Curve,
                    };
                    let picked = ui
                        .horizontal_wrapped(|ui| {
                            let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                            crate::icons::paint(ui.painter(), r, icon, true);
                            ui.selectable_label(chosen, text).clicked()
                        })
                        .inner;
                    if picked {
                        self.selected = g.ids.clone();
                        f.bulk_d = 0.0;
                        f.bulk_w = 0.0;
                        f.bulk_h = 0.0;
                        self.prefill_bulk(f);
                        self.tool = Tool2::Select;
                    }
                }
            });
            ui.separator();
            labelled(ui, crate::i18n::tr("Alike within"), theme::LABEL_TOOL_ROWS, &mut f.tolerance, theme::FIELD_FORM, unit);
            f.tolerance = f.tolerance.max(0.0);
            ui.checkbox(&mut f.layer_only, crate::i18n::tr("Only the active layer"));
        });
        let selected: Vec<Class> = self.chosen_vectors().filter_map(classify).collect();
        let circles = selected.iter().filter(|c| matches!(c, Class::Circle { .. })).count();
        let others = selected.len() - circles;
        card(ui, |ui| {
            crate::ui::icon_caps(ui, Icon::Scale, &tf!("Change the {} selected", selected.len()));
            if selected.is_empty() {
                note(ui, crate::i18n::tr("Select shapes on the sheet, or pick a line above."));
                return;
            }
            if circles > 0 {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut f.set_d, "");
                    let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                    crate::ui::draw_pic(ui.painter(), r, crate::ui::Pic::Diameter, theme::ACCENT);
                    labelled(ui, crate::i18n::tr("Diameter"), theme::LABEL_BULK_FORM, &mut f.bulk_d, theme::FIELD_FORM_WIDER, unit);
                });
            }
            if others > 0 {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut f.set_w, "");
                    labelled(ui, crate::i18n::tr("Width"), theme::LABEL_BULK_FORM, &mut f.bulk_w, theme::FIELD_FORM_WIDER, unit);
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut f.set_h, "");
                    labelled(ui, crate::i18n::tr("Height"), theme::LABEL_BULK_FORM, &mut f.bulk_h, theme::FIELD_FORM_WIDER, unit);
                });
            }
            if others > 0 && f.set_w != f.set_h {
                ui.checkbox(&mut f.bulk_ratio, crate::i18n::tr("Keep the proportions"))
                    .on_hover_text(crate::i18n::tr("The other size of each shape follows, so none is stretched."));
            }
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Keep in place"));
                ui.add_space(8.0);
                anchor_grid(ui, &mut f.anchor, crate::i18n::tr("Keep in place"));
            });
            note(ui, crate::i18n::tr("Each shape changes around its own point, so holes stay where they are."));
            ui.add_space(theme::GAP_GROUP);
            if crate::ui::worded_button(ui, true, Icon::Scale, crate::i18n::tr("Apply to All Selected")).clicked() {
                let d = (circles > 0 && f.set_d).then_some(f.bulk_d);
                let w = (others > 0 && f.set_w).then_some(f.bulk_w);
                let h = (others > 0 && f.set_h).then_some(f.bulk_h);
                self.resize_each(d, w, h, f.anchor, f.bulk_ratio);
            }
        });
    }

    /// After trimming, connects the pieces of each shape that still touch.
    pub fn rejoin_all(&mut self, tolerance: f64) {
        self.keep_rules(|a| a.rejoin_inner(tolerance));
    }

    fn rejoin_inner(&mut self, tolerance: f64) {
        for v in &mut self.doc.vectors {
            if v.paths.iter().any(|p| !p.closed) && v.paths.len() > 1 {
                v.paths = crate::geom::join_paths(std::mem::take(&mut v.paths), tolerance);
            }
        }
    }

    // ----- Right panel -----

    /// The panel's material summary and toolpath tools.
    pub fn toolpath_ops(&mut self, ui: &mut Ui) {
        let width = ui.available_width();
        egui::Frame::new().inner_margin(egui::Margin { left: 14, right: 8, top: 10, bottom: 8 }).show(ui, |ui| {
            ui.set_width(width - 22.0);
            ui.spacing_mut().item_spacing.y = 4.0;
            // One card for the material: the slab with its zero, then its size and the zero's place.
            egui::Frame::new()
                .fill(theme::CARD())
                .stroke(egui::Stroke::new(1.0, theme::LINE()))
                .corner_radius(8.0)
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    ui.set_width(width - 40.0);
                    ui.horizontal(|ui| {
                        let (r, resp) = ui.allocate_exact_size(vec2(72.0, 50.0), Sense::click());
                        wood_block(ui.painter(), r);
                        let (job, zero) = (&self.doc.job, self.doc.job.origin());
                        let (u, v) = (((zero[0] / job.width) as f32).clamp(0.0, 1.0), ((zero[1] / job.height) as f32).clamp(0.0, 1.0));
                        crate::ui::zero_marker(ui.painter(), crate::ui::wood_top_point(r, u, v));
                        label_widget(&resp, crate::i18n::tr("X/Y zero"));
                        if resp.on_hover_text(crate::i18n::tr("Where the machine's X0 Y0 is. Click to change it.")).clicked() {
                            self.right = RightMode::Material(Box::new(self.doc.clone()));
                        }
                        ui.add_space(theme::GAP_SECTION);
                        ui.vertical(|ui| {
                            bold(ui, crate::i18n::tr("Material"));
                            let size = format!(
                                "{} \u{d7} {} \u{d7} {} {}",
                                toolpath::trim(job.width),
                                toolpath::trim(job.height),
                                toolpath::trim(job.thickness),
                                job.unit()
                            );
                            ui.label(RichText::new(size).size(12.0).color(theme::TEXT()));
                            let text = format!("X0 Y0: {}, {}", toolpath::trim(zero[0]), toolpath::trim(zero[1]));
                            ui.label(RichText::new(text).size(11.0).color(theme::MUTED()));
                            if wide(ui, crate::i18n::tr("Set ..."), 60.0).clicked() {
                                self.right = RightMode::Material(Box::new(self.doc.clone()));
                            }
                        });
                    });
                });
            ui.add_space(2.0);
            let (safe, home) = (self.doc.machine.safe_z, self.doc.machine.home);
            note(
                ui,
                &tf!(
                    "Safe Z: {}   Home: X{} Y{} Z{}",
                    toolpath::trim(safe),
                    toolpath::trim(home[0]),
                    toolpath::trim(home[1]),
                    toolpath::trim(home[2])
                ),
            );
            ui.add_space(theme::GAP_SECTION);
            if self.section_open(ui, crate::i18n::tr("New Toolpath")) {
                icon_row(ui, |ui| {
                    for (icon, tip, kind) in [
                        (Icon::TpProfile, crate::i18n::tr("Profile toolpath"), OpKind::Profile),
                        (Icon::TpPocket, crate::i18n::tr("Pocket toolpath"), OpKind::Pocket),
                        (Icon::TpDrill, crate::i18n::tr("Drill toolpath"), OpKind::Drill),
                        (Icon::TpEngrave, crate::i18n::tr("Quick engrave toolpath"), OpKind::Engrave),
                        (Icon::TpVCarve, crate::i18n::tr("V-Carve toolpath"), OpKind::VCarve),
                    ] {
                        if icon_button(ui, icon, tip, true, false).clicked() {
                            self.start_op(kind);
                        }
                    }
                });
                // The 3D and textured cuts in amber, the edge cuts in violet: a colour per family.
                crate::icons::set_tint(Some(theme::HUE_AMBER()));
                icon_row(ui, |ui| {
                    for (icon, tip, kind) in [
                        (Icon::TpPrism, crate::i18n::tr("Prism carve toolpath"), OpKind::Prism),
                        (Icon::TpTexture, crate::i18n::tr("Texture toolpath"), OpKind::Texture),
                        (Icon::TpMoulding, crate::i18n::tr("Moulding toolpath"), OpKind::Moulding),
                        (Icon::TpRough, crate::i18n::tr("3D roughing toolpath"), OpKind::Rough3D),
                        (Icon::TpFinish, crate::i18n::tr("3D finishing toolpath"), OpKind::Finish3D),
                    ] {
                        if icon_button(ui, icon, tip, true, false).clicked() {
                            self.start_op(kind);
                        }
                    }
                });
                crate::icons::set_tint(Some(theme::HUE_VIOLET()));
                icon_row(ui, |ui| {
                    for (icon, tip, kind) in [
                        (Icon::TpFlute, crate::i18n::tr("Fluting toolpath"), OpKind::Flute),
                        (Icon::TpChamfer, crate::i18n::tr("Chamfer toolpath"), OpKind::Chamfer),
                        (Icon::TpThread, crate::i18n::tr("Thread milling toolpath"), OpKind::Thread),
                        (Icon::TpPhoto, crate::i18n::tr("Photo V-carve toolpath"), OpKind::Photo),
                    ] {
                        if icon_button(ui, icon, tip, true, false).clicked() {
                            self.start_op(kind);
                        }
                    }
                });
            }
            // The tools for toolpaths already made, in blue.
            crate::icons::set_tint(Some(theme::HUE_BLUE()));
            let some = self.selected_tp.is_some();
            let any = !self.doc.toolpaths.is_empty();
            icon_row(ui, |ui| {
                if icon_button(ui, Icon::Tools, crate::i18n::tr("Tool list"), true, false).clicked() {
                    self.open_tool_list(None);
                }
                if icon_button(ui, Icon::Edit, crate::i18n::tr("Edit toolpath"), some, false).clicked() {
                    self.edit_toolpath();
                }
                if icon_button(ui, Icon::Duplicate, crate::i18n::tr("Copy toolpath"), some, false).clicked() {
                    self.duplicate_toolpath();
                }
                if icon_button(ui, Icon::BlockCopy, crate::i18n::tr("Copy Toolpaths in a Grid"), any, self.tp_tools.array.is_some())
                    .clicked()
                {
                    self.open_array_form();
                }
                if icon_button(ui, Icon::Trash, crate::i18n::tr("Delete toolpath"), some, false).clicked() {
                    self.delete_toolpath();
                }
                if icon_button(ui, Icon::Clock, crate::i18n::tr("Machining time"), any, false).clicked() {
                    self.time_open = true;
                }
            });
            icon_row(ui, |ui| {
                if icon_button(ui, Icon::Preview, crate::i18n::tr("Preview toolpaths"), true, false).clicked() {
                    self.right = RightMode::Preview;
                    self.view3d = true;
                }
                if icon_button(ui, Icon::Recalc, crate::i18n::tr("Recalculate all toolpaths"), any, false).clicked() {
                    self.recalculate_all();
                }
                if icon_button(ui, Icon::SaveTp, crate::i18n::tr("Save toolpaths"), true, false).clicked() {
                    self.right = RightMode::Save;
                }
            });
        });
    }

    pub fn material_form(&mut self, ui: &mut Ui, backup: Box<Doc>) {
        let width = ui.available_width();
        let unit = self.doc.job.unit();
        let mut close: Option<bool> = None;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(14, 8)).show(ui, |ui| {
                ui.set_width(width - 30.0);
                ui.spacing_mut().item_spacing.y = 6.0;
                // Burin's own layout: the board seen from the side with every height drawn on it,
                // then the settings under icon headings.
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
                    crate::icons::paint(ui.painter(), r, Icon::JobSetup, true);
                    crate::ui::bold_sized(ui, crate::i18n::tr("Board and heights"), 15.0, theme::TEXT());
                });
                if self.doc.sheet_count() > 1 {
                    let says = tf!(
                        "Sheet {} of {}: its material and origin are its own.",
                        self.doc.active_sheet as usize + 1,
                        self.doc.sheet_count()
                    );
                    ui.label(egui::RichText::new(says).color(theme::ACCENT));
                }
                self.heights_picture(ui);
                card(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    crate::ui::icon_caps(ui, Icon::Measure, crate::i18n::tr("Board"));
                    labelled(
                        ui,
                        crate::i18n::tr("Thickness"),
                        theme::LABEL_AUTO,
                        &mut self.doc.job.thickness,
                        theme::FIELD_FORM_WIDER,
                        unit,
                    );
                    if labelled(
                        ui,
                        crate::i18n::tr("Sacrificial board"),
                        theme::LABEL_AUTO,
                        &mut self.doc.job.spoil_board,
                        theme::FIELD_FORM_WIDER,
                        unit,
                    ) {
                        self.doc.job.spoil_board = self.doc.job.spoil_board.max(0.0);
                    }
                    note(ui, crate::i18n::tr("Cutting into it brings no warning; going past it does."));
                });
                card(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    crate::ui::icon_caps(ui, Icon::Move, crate::i18n::tr("Zero"));
                    ui.horizontal(|ui| {
                        datum_grid(ui, &mut self.doc.job.datum, crate::i18n::tr("XY datum"));
                        ui.vertical(|ui| {
                            ui.checkbox(&mut self.doc.job.use_offset, crate::i18n::tr("Move the origin by"));
                            ui.add_enabled_ui(self.doc.job.use_offset, |ui| {
                                labelled(ui, "X", theme::LABEL_AXIS, &mut self.doc.job.offset[0], theme::FIELD_FORM, "");
                                labelled(ui, "Y", theme::LABEL_AXIS, &mut self.doc.job.offset[1], theme::FIELD_FORM, "");
                            });
                        });
                    });
                    if let Some(k) = crate::ui::pictured_pills(
                        ui,
                        &[
                            (Some(crate::ui::Pic::ZOnTop), crate::i18n::tr("Z on top")),
                            (Some(crate::ui::Pic::ZOnBed), crate::i18n::tr("Z on the bed")),
                        ],
                        usize::from(self.doc.job.z_on_bed),
                    ) {
                        self.doc.job.z_on_bed = k == 1;
                    }
                });
                card(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    crate::ui::icon_caps(ui, Icon::Dome, crate::i18n::tr("The 3D model in the board"));
                    let mut changed = false;
                    let above = self.doc.machine.gap_below.is_none();
                    if let Some(k) = crate::ui::pictured_pills(
                        ui,
                        &[
                            (Some(crate::ui::Pic::ModelGapAbove), crate::i18n::tr("Gap above")),
                            (Some(crate::ui::Pic::ModelGapBelow), crate::i18n::tr("Gap below")),
                        ],
                        if above { 0 } else { 1 },
                    ) {
                        if (k == 0) != above {
                            self.doc.machine.gap_below = if k == 0 { None } else { Some(0.0) };
                            changed = true;
                        }
                    }
                    match &mut self.doc.machine.gap_below {
                        None => {
                            changed |= labelled(
                                ui,
                                crate::i18n::tr("Gap"),
                                theme::LABEL_AUTO,
                                &mut self.doc.machine.gap_above,
                                theme::FIELD_FORM,
                                unit,
                            )
                        }
                        Some(g) => changed |= labelled(ui, crate::i18n::tr("Gap"), theme::LABEL_AUTO, g, theme::FIELD_FORM, unit),
                    }
                    let high = self.model.as_ref().map_or(0.0, |m| m.max() as f64);
                    note(ui, &tf!("Model Thickness  {high:.3} {unit}"));
                    if changed {
                        self.bump_surface();
                    }
                });
                card(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    crate::ui::icon_caps(ui, Icon::Clock, crate::i18n::tr("Fast moves"));
                    labelled(
                        ui,
                        crate::i18n::tr("Travel at"),
                        theme::LABEL_MACHINE_ROWS,
                        &mut self.doc.machine.safe_z,
                        theme::FIELD_FORM,
                        unit,
                    );
                    labelled(
                        ui,
                        crate::i18n::tr("Slow from"),
                        theme::LABEL_MACHINE_ROWS,
                        &mut self.doc.machine.plunge_gap,
                        theme::FIELD_FORM,
                        unit,
                    );
                    note(ui, crate::i18n::tr("Heights above the board, drawn as dashed lines above."));
                    crate::ui::icon_caps(ui, Icon::Pin, crate::i18n::tr("Start and end at"));
                    ui.horizontal(|ui| {
                        labelled(ui, "X", theme::LABEL_AXIS, &mut self.doc.machine.home[0], theme::FIELD_FORM, "");
                        labelled(ui, "Y", theme::LABEL_AXIS, &mut self.doc.machine.home[1], theme::FIELD_FORM, "");
                    });
                    labelled(
                        ui,
                        crate::i18n::tr("Height"),
                        theme::LABEL_MACHINE_ROWS,
                        &mut self.doc.machine.home[2],
                        theme::FIELD_FORM,
                        unit,
                    );
                });
                ui.horizontal(|ui| {
                    if primary(ui, "OK", 74.0).clicked() {
                        close = Some(true);
                    }
                    ui.add_space((ui.available_width() - 80.0).max(0.0));
                    if wide(ui, crate::i18n::tr("Cancel"), 74.0).clicked() {
                        close = Some(false);
                    }
                });
            });
        });
        match close {
            Some(true) => {
                self.doc.job.thickness = self.doc.job.thickness.max(0.001);
                self.right = RightMode::List;
                self.carve.sim = None;
                self.material_accepted(&backup);
                self.bump_surface();
            }
            Some(false) => {
                self.doc = *backup;
                self.right = RightMode::List;
                self.bump_surface();
            }
            None => {}
        }
    }

    /// The board from the side, in proportion: the sacrificial board under it, the model inside,
    /// the slow-down and travel heights above it as dashed lines, the start point and the zero.
    fn heights_picture(&self, ui: &mut Ui) {
        use egui::{pos2, Rect};
        let unit = self.doc.job.unit();
        let job = &self.doc.job;
        let m = &self.doc.machine;
        let w = ui.available_width();
        let (area, _) = ui.allocate_exact_size(vec2(w, 120.0), Sense::hover());
        let p = ui.painter_at(area);
        p.rect_filled(area, 8.0, theme::CARD());
        let t = job.thickness.max(crate::geom::NEAR);
        let board = job.spoil_board.max(0.0);
        let above = m.safe_z.max(m.plunge_gap).max(m.home[2]).max(0.0);
        let total = board + t + above;
        let room = Rect::from_min_max(area.min + vec2(40.0, 16.0), area.max - vec2(58.0, 12.0));
        // The spoil board keeps at least 16 px so it stays visible; the rest is in proportion.
        let band = if board > 0.0 { ((board * room.height() as f64 / total.max(crate::geom::NEAR)) as f32).max(16.0) } else { 0.0 };
        let k = (room.height() - band) as f64 / (t + above).max(crate::geom::NEAR);
        let y = |z: f64| {
            if z >= 0.0 || board <= 0.0 {
                room.bottom() - band - (z * k) as f32
            } else {
                room.bottom() - band * (1.0 + (z / board) as f32)
            }
        };
        let (l, r) = (room.left(), room.right());
        if board > 0.0 {
            // The spoil board: MDF brown with hatching, so it reads on both the dark and light grounds.
            let sb = egui::Rect::from_min_max(pos2(l, y(0.0)), pos2(r, y(-board)));
            let edge = egui::Color32::from_rgb(70, 42, 20);
            p.rect_filled(sb, 1.0, egui::Color32::from_rgb(168, 118, 72));
            let hatch = p.with_clip_rect(sb);
            let mut x = sb.left() - sb.height();
            while x < sb.right() {
                hatch.line_segment(
                    [pos2(x, sb.bottom()), pos2(x + sb.height(), sb.top())],
                    egui::Stroke::new(1.0, egui::Color32::from_rgb(120, 80, 45)),
                );
                x += 6.0;
            }
            p.rect_stroke(sb, 1.0, egui::Stroke::new(1.0, edge), egui::StrokeKind::Inside);
            p.text(
                pos2(r + 4.0, sb.center().y),
                egui::Align2::LEFT_CENTER,
                tf!("spoil {}", toolpath::trim(board)),
                egui::FontId::proportional(10.5),
                egui::Color32::from_rgb(190, 135, 85),
            );
        }
        p.rect(
            egui::Rect::from_min_max(pos2(l, y(t)), pos2(r, y(0.0))),
            1.0,
            egui::Color32::from_rgb(255, 180, 0),
            egui::Stroke::new(1.0, egui::Color32::from_rgb(90, 28, 0)),
            egui::StrokeKind::Inside,
        );
        if let Some(model) = &self.model {
            let high = (model.max() as f64).min(t);
            let base = match m.gap_below {
                Some(g) => g.min(t - high).max(0.0),
                None => (t - m.gap_above - high).max(0.0),
            };
            let pts =
                vec![pos2(l + 10.0, y(base)), pos2(l + 30.0, y(base + high)), pos2(r - 30.0, y(base + high)), pos2(r - 10.0, y(base))];
            p.add(egui::Shape::line(pts, egui::Stroke::new(1.6, egui::Color32::from_rgb(90, 28, 0))));
        }
        let dashed = |z: f64, text: String, colour: egui::Color32| {
            let yy = y(t + z);
            p.extend(egui::Shape::dashed_line(&[pos2(l, yy), pos2(r, yy)], egui::Stroke::new(1.0, colour), 4.0, 3.0));
            p.text(pos2(r + 4.0, yy), egui::Align2::LEFT_CENTER, text, egui::FontId::proportional(10.5), colour);
        };
        // The two lines' words keep apart when the heights are close.
        let close = ((m.safe_z - m.plunge_gap) * k).abs() < 12.0;
        dashed(m.safe_z, tf!("travel {}", toolpath::trim(m.safe_z)), theme::ACCENT);
        if close {
            let yy = y(t + m.plunge_gap);
            p.extend(egui::Shape::dashed_line(&[pos2(l, yy), pos2(r, yy)], egui::Stroke::new(1.0, theme::MUTED()), 4.0, 3.0));
            p.text(
                pos2(r + 4.0, yy + 11.0),
                egui::Align2::LEFT_CENTER,
                tf!("slow {}", toolpath::trim(m.plunge_gap)),
                egui::FontId::proportional(10.5),
                theme::MUTED(),
            );
        } else {
            dashed(m.plunge_gap, tf!("slow {}", toolpath::trim(m.plunge_gap)), theme::MUTED());
        }
        let home = pos2(l + 12.0, y(t + m.home[2]));
        p.circle_filled(home, 3.5, theme::ACCENT);
        p.text(
            home + vec2(7.0, 0.0),
            egui::Align2::LEFT_CENTER,
            crate::i18n::tr("start"),
            egui::FontId::proportional(10.5),
            theme::MUTED(),
        );
        let zero_y = if job.z_on_bed { y(0.0) } else { y(t) };
        p.text(pos2(l - 6.0, zero_y), egui::Align2::RIGHT_CENTER, "Z0", egui::FontId::proportional(11.0), theme::TEXT());
        p.text(
            pos2(r + 4.0, (y(t) + y(0.0)) / 2.0),
            egui::Align2::LEFT_CENTER,
            format!("{} {unit}", toolpath::trim(t)),
            egui::FontId::proportional(10.5),
            theme::TEXT(),
        );
    }

    pub fn save_form(&mut self, ui: &mut Ui) {
        // Burin's own layout: what goes in, for which machine, a few options, then one button.
        let width = ui.available_width();
        egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
            ui.set_width(width - 24.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            save_head(ui);
            let has_rows = self.save_inputs(ui);
            let by_machine = self.save_machine_pick(ui);
            self.save_format_notes(ui);
            self.save_post_files(ui, by_machine);
            self.save_options(ui);
            self.save_buttons(ui, has_rows);
        });
    }

    /// What goes in the file: the toolpaths chosen, the piece, and the list of what will be written. Says whether the list has anything.
    fn save_inputs(&mut self, ui: &mut Ui) -> bool {
        crate::ui::icon_caps(ui, Icon::TpProfile, crate::i18n::tr("What goes in"));
        if let Some(k) = crate::ui::pictured_pills(
            ui,
            &[
                (Some(crate::ui::Pic::Icon(Icon::TpProfile)), crate::i18n::tr("Selected toolpath")),
                (Some(crate::ui::Pic::Icon(Icon::Eye)), crate::i18n::tr("All visible")),
            ],
            usize::from(self.output.one_file),
        ) {
            self.output.one_file = k == 1;
        }
        self.piece_chooser(ui);
        let rows: Vec<(String, [u8; 3])> = self
            .doc
            .toolpaths
            .iter()
            .enumerate()
            .filter(|(i, t)| if self.output.one_file { t.visible } else { self.selected_tp == Some(*i) })
            .filter(|(_, t)| {
                self.save_piece.is_none_or(|piece| self.doc.vectors.iter().any(|v| v.piece == Some(piece) && t.op.source.contains(&v.id)))
            })
            .map(|(_, t)| (t.op.name.clone(), t.color))
            .collect();
        egui::Frame::new().fill(theme::INPUT()).corner_radius(6).inner_margin(egui::Margin::symmetric(8, 5)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 2.0;
            if rows.is_empty() {
                ui.label(RichText::new(crate::i18n::tr("Nothing to save yet")).color(theme::MUTED()));
            }
            for (name, c) in &rows {
                ui.horizontal(|ui| {
                    let (dot, _) = ui.allocate_exact_size(vec2(10.0, 14.0), egui::Sense::hover());
                    ui.painter().circle_filled(dot.center(), 4.0, egui::Color32::from_rgb(c[0], c[1], c[2]));
                    ui.label(name.as_str());
                });
            }
        });
        ui.add_space(2.0);
        !rows.is_empty()
    }

    /// Which machine the file is for: a post processor chosen straight away, or one of the CNC machines.
    /// Says whether a CNC machine is in use.
    fn save_machine_pick(&mut self, ui: &mut Ui) -> bool {
        crate::ui::icon_caps(ui, Icon::Doc, crate::i18n::tr("For which machine"));
        // Either a post processor chosen straight away, or one of the CNC machines, which
        // brings its own.
        let by_machine = self.machines.chosen.is_some() || self.machines.picking;
        if let Some(k) = crate::ui::pictured_pills(
            ui,
            &[
                (Some(crate::ui::Pic::Icon(Icon::SaveTp)), crate::i18n::tr("A post processor")),
                (Some(crate::ui::Pic::Icon(Icon::Machine)), crate::i18n::tr("A CNC machine")),
            ],
            usize::from(by_machine),
        ) {
            if k == 0 {
                self.machines.picking = false;
                if self.machines.chosen.take().is_some() {
                    self.remember_machines();
                }
            } else {
                self.machines.picking = true;
                if self.machines.chosen.is_none() && !self.machines.list.is_empty() {
                    self.use_machine(self.machines.edit.filter(|i| *i < self.machines.list.len()).unwrap_or(0));
                }
            }
        }
        let by_machine = self.machines.chosen.is_some() || self.machines.picking;
        self.posts.index = self.posts.index.min(self.post_count() - 1);
        if !by_machine {
            self.save_post_choice(ui);
        } else if self.machines.list.is_empty() {
            note(ui, crate::i18n::tr("No CNC machine yet: add yours in the CNC machines tab."));
            if crate::ui::worded_button(ui, true, Icon::Machine, crate::i18n::tr("Find my machine...")).clicked() {
                self.open_machine_setup();
            }
            if crate::ui::worded_button(ui, true, Icon::Machine, crate::i18n::tr("CNC machines...")).clicked() {
                self.right = RightMode::Machines;
            }
        } else {
            self.save_machine_choice(ui);
        }
        by_machine
    }

    /// The list of post processors, with the ones used lately first.
    fn save_post_choice(&mut self, ui: &mut Ui) {
        let before = self.posts.index;
        // Burin's own formats, those that come with it as files, then the person's files.
        let rows: Vec<(usize, String, bool)> =
            self.post_order().into_iter().map(|i| (i, self.post_name(i), self.is_loaded_post(i))).collect();
        let recent: Vec<(usize, String)> = self.recent_post_places().into_iter().map(|i| (i, self.post_name(i))).collect();
        // The very first time, none is shown chosen: a file for the wrong machine can harm it.
        let shown = if self.posts.never_chosen {
            RichText::new(crate::i18n::tr("Choose your machine's format")).color(theme::MUTED())
        } else {
            RichText::new(self.post_name(self.posts.index))
        };
        let mut picked = false;
        egui::ComboBox::from_id_salt("post").selected_text(shown).width(ui.available_width() - 8.0).truncate().show_ui(ui, |ui| {
            // The ones chosen last first, then the whole list.
            if !recent.is_empty() {
                ui.label(RichText::new(crate::i18n::tr("Used lately")).size(11.0).color(theme::MUTED()));
                for (i, name) in &recent {
                    picked |= ui.selectable_value(&mut self.posts.index, *i, name.as_str()).clicked();
                }
                ui.separator();
            }
            let mut group = 0;
            for (i, name, loaded) in &rows {
                let now = if *i < POSTS.len() {
                    0
                } else if *loaded {
                    2
                } else {
                    1
                };
                if now != group {
                    ui.separator();
                    group = now;
                }
                picked |= ui.selectable_value(&mut self.posts.index, *i, name.as_str()).clicked();
            }
        });
        if self.posts.never_chosen {
            let wording = crate::i18n::tr(
                "Pick the format your machine reads before the first file: Burin doesn't \
                choose one for you, and remembers yours for next time.",
            );
            crate::ui::explain(ui, crate::ui::Pic::Icon(Icon::SaveTp), wording);
            if crate::ui::worded_button(ui, true, Icon::Machine, crate::i18n::tr("Find my machine...")).clicked() {
                self.open_machine_setup();
            }
        }
        if picked || self.posts.index != before {
            self.posts.never_chosen = false;
            self.note_recent_post();
            self.remember_posts();
            // Files for this machine use arcs; it can still be turned off below.
            if self.is_planetcnc() {
                self.output.arcs = true;
            }
        }
    }

    /// The list of the CNC machines.
    fn save_machine_choice(&mut self, ui: &mut Ui) {
        let names: Vec<String> = self.machines.list.iter().map(|m| m.name.clone()).collect();
        let mut pick = self.machines.chosen;
        let shown = pick.and_then(|i| names.get(i).cloned()).unwrap_or_else(|| crate::i18n::tr("Choose a machine").to_string());
        egui::ComboBox::from_id_salt("save-machine").selected_text(shown).width(ui.available_width() - 8.0).truncate().show_ui(ui, |ui| {
            for (i, name) in names.iter().enumerate() {
                ui.selectable_value(&mut pick, Some(i), name.as_str());
            }
        });
        if let Some(i) = pick.filter(|i| Some(*i) != self.machines.chosen) {
            self.use_machine(i);
        }
    }

    /// What the chosen format writes, in a few lines.
    fn save_format_notes(&mut self, ui: &mut Ui) {
        if self.is_planetcnc() {
            note(ui, crate::i18n::tr("Laid out like your own PlanetCNC file, in millimetres."));
        }
        // The machine in use: the post processor it writes with and what it finds past it.
        if self.machine_in_use().is_some() {
            // What goes in this file: all visible, or the selected toolpath.
            let problems = self.machine_problems(if self.output.one_file { None } else { self.selected_tp }).len();
            let mut line = tf!("Written with {}.", self.post_name(self.posts.index));
            if problems > 0 {
                line = tf!("{} Past the machine: {} (see CNC machines).", line, problems);
            }
            note(ui, &line);
        }
        if let Some(def) = self.post_def(self.posts.index) {
            let unit = match def.metric {
                Some(true) => crate::i18n::tr("millimetres").to_string(),
                Some(false) => crate::i18n::tr("inches").to_string(),
                None => tf!("the job's unit ({})", self.doc.job.unit()),
            };
            let mut lines = vec![
                tf!("Writes .{} files in {unit}.", def.extension),
                if !self.output.arcs {
                    crate::i18n::tr("Arcs are written as short straight lines.")
                } else if def.can_write_arcs() {
                    crate::i18n::tr("Curves are written as arcs (G2 / G3).")
                } else {
                    crate::i18n::tr("This file doesn't say how to write arcs, so curves stay short straight lines.")
                }
                .to_string(),
            ];
            lines.extend(def.notes.iter().cloned());
            if !self.is_loaded_post(self.posts.index) {
                lines.push(
                    crate::i18n::tr(
                        "Comes with Burin, written from the controller's documentation: try the first file in the air above the material.",
                    )
                    .to_string(),
                );
            }
            for line in &lines {
                note(ui, line);
            }
        }
    }

    /// Loading post processor files belongs to choosing one; a machine brings its own.
    fn save_post_files(&mut self, ui: &mut Ui, by_machine: bool) {
        if !by_machine {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if crate::ui::worded_button(ui, true, Icon::Open, crate::i18n::tr("Add .pp files...")).clicked() {
                    if let Some(files) =
                        crate::platform::FileDialog::new().add_filter(crate::i18n::tr("Post processor"), &["pp", "PP"]).pick_files()
                    {
                        self.report_loaded_posts(files);
                    }
                }
                if crate::ui::worded_button(ui, true, Icon::Folder, crate::i18n::tr("Add a folder...")).clicked() {
                    if let Some(dir) = crate::platform::FileDialog::new().pick_folder() {
                        let files = App::post_files_in(&dir);
                        self.report_loaded_posts(files);
                    }
                }
                // One that comes with Burin can be saved as a file to adapt, which then joins the list.
                if self.post_def(self.posts.index).is_some()
                    && !self.is_loaded_post(self.posts.index)
                    && crate::ui::worded_button(ui, true, Icon::Save, crate::i18n::tr("Save a copy to adapt..."))
                        .on_hover_text(crate::i18n::tr("Writes this post processor as a .pp file you can edit, and adds it to the list."))
                        .clicked()
                {
                    self.save_post_copy();
                }
                if self.is_loaded_post(self.posts.index)
                    && crate::ui::worded_button(ui, true, Icon::Trash, crate::i18n::tr("Remove this post processor")).clicked()
                {
                    self.remove_selected_post();
                }
            });
        }
    }

    /// The options of the file: arcs, slowing in corners, corner tolerance.
    fn save_options(&mut self, ui: &mut Ui) {
        ui.add_space(2.0);
        crate::ui::icon_caps(ui, Icon::Edit, crate::i18n::tr("Options"));
        ui.checkbox(&mut self.output.arcs, crate::i18n::tr("Write curves as arcs (G2 / G3)"))
            .on_hover_text(crate::i18n::tr("Smaller files and smoother curves. Try it in the air on your machine first."));
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.output.corner_slow, crate::i18n::tr("Slow down in tight corners")).on_hover_text(crate::i18n::tr(
                "Near a sharp turn the cutter takes a wider bite; other CAM programs lower the rate there. Burin's own extra.",
            ));
            ui.add_enabled_ui(self.output.corner_slow, |ui| {
                let mut pct = self.output.corner_share * 100.0;
                crate::ui::number(ui, &mut pct, 40.0);
                self.output.corner_share = (pct / 100.0).clamp(0.05, 1.0);
                ui.label("%");
            });
        });
        if self.post_takes_blend() {
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.output.blend, crate::i18n::tr("Corner tolerance for LinuxCNC (G64 P)")).on_hover_text(
                    crate::i18n::tr("Without it, LinuxCNC may round corners as far as it likes to keep its speed. Burin's own extra."),
                );
            });
            ui.horizontal(|ui| {
                ui.add_space(24.0);
                ui.add_enabled_ui(self.output.blend, |ui| {
                    crate::ui::number(ui, &mut self.output.blend_mm, 50.0);
                    self.output.blend_mm = self.output.blend_mm.clamp(0.001, 1.0);
                    ui.label("mm");
                });
            });
        }
    }

    /// The buttons that write the files, and Close.
    fn save_buttons(&mut self, ui: &mut Ui, has_rows: bool) {
        ui.add_space(theme::GAP_SECTION);
        // Nothing is written for a machine nobody chose.
        let for_a_machine = self.machine_in_use().is_some() || !self.posts.never_chosen;
        let can = has_rows && for_a_machine;
        if ui
            .add_enabled(
                can,
                egui::Button::new(RichText::new(crate::i18n::tr("Save the file...")).color(theme::ON_ACCENT).strong())
                    .fill(theme::ACCENT)
                    .min_size(vec2(ui.available_width(), 30.0)),
            )
            .clicked()
        {
            self.save_gcode_dialog();
        }
        // Several tools: a file for each, so no file asks for a tool change.
        if self.tool_files().len() > 1 {
            let tooltip = crate::i18n::tr(
                "The visible toolpaths in their list order, a file for each run of them with the same tool: as few files \
                 as there are tool changes, none with a change in it.",
            );
            let label = crate::i18n::tr("One file for each tool...");
            if crate::ui::worded_button(ui, for_a_machine, Icon::Tools, label).on_hover_text(tooltip).clicked() {
                self.save_per_tool_dialog();
            }
        }
        // Several sheets: each one's file at once, with its own material and origin.
        if self.doc.sheet_count() > 1
            && crate::ui::worded_button(ui, for_a_machine, Icon::SaveTp, crate::i18n::tr("Save every sheet's file..."))
                .on_hover_text(crate::i18n::tr(
                    "One machine file for each sheet, from its visible toolpaths, each with its own material and origin.",
                ))
                .clicked()
        {
            self.save_all_sheets_dialog();
        }
        ui.horizontal(|ui| {
            ui.add_space((ui.available_width() - 80.0).max(0.0));
            if wide(ui, crate::i18n::tr("Close"), 74.0).clicked() {
                self.right = RightMode::List;
            }
        });
    }

    /// Loads post processor files and says plainly how it went.
    /// Writes the post processor that comes with Burin, chosen in the list, as a file of the
    /// person's own under another name, and loads it.
    pub(crate) fn save_post_copy(&mut self) {
        let name = self.post_name(self.posts.index);
        let Some(text) = crate::postlib::text_of(&name) else { return };
        let ext = self.post_extension(self.posts.index);
        let file_name = format!("{}.pp", name.split(" (").next().unwrap_or("post").replace([' ', '/'], "-"));
        let Some(path) =
            crate::platform::FileDialog::new().add_filter(crate::i18n::tr("Post processor"), &["pp"]).set_file_name(&file_name).save_file()
        else {
            return;
        };
        // Its own name, so the list tells it from the one it was copied from.
        let own = tf!("{} (copy)", name.replace(&format!(" (*.{ext})"), ""));
        let text = crate::postlib::renamed(text, &format!("{own} (*.{ext})"));
        if let Err(e) = crate::platform::write(&path, text) {
            self.message = Some(tf!("Could not write {}: {e}", path.display()));
            return;
        }
        self.report_loaded_posts(vec![path]);
    }

    pub(crate) fn report_loaded_posts(&mut self, files: Vec<std::path::PathBuf>) {
        if files.is_empty() {
            self.message = Some(crate::i18n::tr("That folder has no .pp files.").into());
            return;
        }
        let first_new = POSTS.len() + self.posts.loaded.len();
        let (added, failed) = self.load_posts(files);
        // Chosen at once, unless a CNC machine is in use: it keeps writing with its own.
        if added > 0 && self.machine_in_use().is_none() {
            self.posts.index = first_new;
            self.posts.never_chosen = false;
            self.remember_posts();
        }
        self.status = tf!("Loaded {added} post processor(s).");
        if !failed.is_empty() {
            self.message = Some(tf!("Loaded {added}. These couldn't be read:\n{}", failed.join("\n")));
        }
    }

    /// The visible toolpaths of the side shown, in list order, in runs that share a tool: each
    /// run's places in the list.
    pub(crate) fn tool_files(&self) -> Vec<Vec<usize>> {
        let mut runs: Vec<Vec<usize>> = Vec::new();
        for (i, t) in
            self.doc.toolpaths.iter().enumerate().filter(|(_, t)| t.visible && self.doc.toolpath_on_side(t) && !t.moves.is_empty())
        {
            match runs.last_mut() {
                // A run is made with its first toolpath in it.
                Some(run) if self.doc.toolpaths[*run.last().unwrap()].op.tool.same_cutter(&t.op.tool) => run.push(i),
                _ => runs.push(vec![i]),
            }
        }
        runs
    }

    /// The machine file of some toolpaths, as if only they were visible.
    pub(crate) fn gcode_text_of(&mut self, chosen: &[usize], file_name: &str) -> Option<String> {
        let shown: Vec<bool> = self.doc.toolpaths.iter().map(|t| t.visible).collect();
        for (i, t) in self.doc.toolpaths.iter_mut().enumerate() {
            t.visible = chosen.contains(&i);
        }
        let text = self.gcode_text_named(None, file_name);
        for (t, v) in self.doc.toolpaths.iter_mut().zip(shown) {
            t.visible = v;
        }
        text
    }

    /// A file for each run of visible toolpaths with the same tool, named after the file chosen,
    /// its number and the run's first toolpath.
    pub(crate) fn save_per_tool_dialog(&mut self) {
        if self.format_missing() {
            return;
        }
        self.output_choices().save();
        if let Some(problem) = self.output_problem(None) {
            self.message = Some(problem);
            return;
        }
        if !self.checks.accepted && crate::checks::check_all(self, None).iter().any(|f| f.level == crate::checks::Level::Danger) {
            let wording = crate::i18n::tr(
                "Check Before Cutting found something dangerous in these toolpaths: look at \
                it there (Toolpaths menu) before saving them.",
            );
            self.message = Some(wording.into());
            return;
        }
        let ext = self.post_extension(self.posts.index);
        let Some(path) = crate::platform::FileDialog::new()
            .add_filter(crate::i18n::tr("Machine file"), &[ext.as_str()])
            .set_file_name(format!("toolpaths.{ext}"))
            .save_file()
        else {
            return;
        };
        let path = crate::pieces::with_extension(path, &ext);
        let stem = path.file_stem().map_or_else(|| "toolpaths".to_string(), |s| s.to_string_lossy().to_string());
        let dir = path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        let (written, problems) = self.write_tool_files(&dir, &stem, &ext);
        self.status = tf!("{} machine files saved, one for each tool.", written);
        if !problems.is_empty() {
            self.message = Some(tf!("Some files weren't saved:\n\n{}", problems.join("\n")));
        }
    }

    /// Writes the files of `tool_files` into `dir`: how many, and what went wrong.
    pub(crate) fn write_tool_files(&mut self, dir: &std::path::Path, stem: &str, ext: &str) -> (usize, Vec<String>) {
        let (mut written, mut problems) = (0, Vec::new());
        for (k, run) in self.tool_files().iter().enumerate() {
            let first = self.doc.toolpaths[run[0]].op.name.clone();
            let safe: String = first.chars().map(|c| if c.is_alphanumeric() || " -_().".contains(c) { c } else { '_' }).collect();
            let file = dir.join(format!("{stem} - {} {safe}.{ext}", k + 1));
            let name = file.file_stem().map_or_else(|| stem.to_string(), |s| s.to_string_lossy().to_string());
            let Some(text) = self.gcode_text_of(run, &name) else { continue };
            let bytes = if self.is_planetcnc() { crate::planetcnc::file_bytes(&text) } else { text.into_bytes() };
            if crate::platform::write(&file, bytes).is_ok() {
                written += 1;
            } else {
                problems.push(tf!("{} couldn't be written.", file.display()));
            }
        }
        (written, problems)
    }

    /// No format chosen yet on this computer, and no machine that brings one: says so and opens
    /// the form where it is picked.
    pub(crate) fn format_missing(&mut self) -> bool {
        let missing = self.posts.never_chosen && self.machine_in_use().is_none();
        if missing {
            self.right = RightMode::Save;
            self.right_open = true;
            self.message = Some(crate::i18n::tr("Choose your machine's format first, in the Machine file panel.").into());
        }
        missing
    }

    pub fn save_gcode_dialog(&mut self) {
        // Never a file for a machine nobody chose: the form, where the format is picked, instead.
        if self.format_missing() {
            return;
        }
        // The choices are kept when a save is asked for, not as they're ticked.
        crate::pieces::save_one_file(self.output.one_file);
        self.output_choices().save();
        let only = if self.output.one_file { None } else { self.selected_tp };
        if let Some(piece) = self.save_piece {
            self.save_piece_dialog(piece, only);
            return;
        }
        if self.gcode_text(only).is_none() {
            self.message = Some(crate::i18n::tr("Tick at least one toolpath in the list to save it.").into());
            return;
        }
        if let Some(problem) = self.output_problem(only) {
            self.message = Some(problem);
            return;
        }
        if !self.checks.accepted && crate::checks::check_all(self, only).iter().any(|f| f.level == crate::checks::Level::Danger) {
            self.checks.for_save = Some(only);
            self.checks.open = true;
            return;
        }
        let ext = self.post_extension(self.posts.index);
        // Called after the first toolpath going in the file.
        let first = self
            .doc
            .toolpaths
            .iter()
            .enumerate()
            .find(|(i, t)| only.map_or(t.visible && self.doc.toolpath_on_side(t), |o| o == *i))
            .map_or("", |(_, t)| t.op.name.as_str());
        let name = format!("{}.{ext}", crate::pieces::file_stem_of(first));
        if let Some(path) =
            crate::platform::FileDialog::new().add_filter(crate::i18n::tr("Machine file"), &[ext.as_str()]).set_file_name(name).save_file()
        {
            let path = crate::pieces::with_extension(path, &ext);
            let stem = path.file_stem().map_or_else(|| "toolpaths".to_string(), |s| s.to_string_lossy().to_string());
            let Some(text) = self.gcode_text_named(only, &stem) else { return };
            let bytes = if self.is_planetcnc() { crate::planetcnc::file_bytes(&text) } else { text.into_bytes() };
            let written = crate::platform::write(&path, bytes);
            if written.is_ok() {
                self.note_recent_post();
            }
            crate::pieces::report_written(self, &path, written);
        }
    }

    /// The shapes the toolpath will cut, picked without leaving it: in the Machining workspace the
    /// drawing tab, with its "select similar" and "several shapes" tools, is out of sight. How
    /// many are picked; one button takes the look-alikes of those picked; and the groups of
    /// shapes alike on the sheet, each a line to pick (Shift or Ctrl adds or takes it away).
    fn op_shapes(&mut self, ui: &mut Ui, unit: &str) {
        use crate::bulk::Class;
        let open_id = egui::Id::unique("op_shape_groups_open");
        let mut open = ui.ctx().data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
        card(ui, |ui| {
            // One line: how many are picked, the look-alikes, and the groups of shapes alike.
            ui.horizontal(|ui| {
                crate::ui::icon_caps(ui, Icon::Select, crate::i18n::tr("Shapes to cut"));
                ui.label(RichText::new(tf!("{} shapes picked", self.selected.len())).color(theme::MUTED()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let some = !self.selected.is_empty();
                    if icon_button(ui, Icon::Bulk, crate::i18n::tr("Pick by groups of shapes alike"), true, open).clicked() {
                        open = !open;
                    }
                    if icon_button(ui, Icon::Similar, crate::i18n::tr("Select similar shapes"), some, false).clicked() {
                        let tol = self.default_similar_tolerance();
                        self.select_similar(tol);
                    }
                });
            });
            if !open {
                return;
            }
            note(ui, crate::i18n::tr("Click a line to pick its shapes; with Shift or Ctrl, to add or take them away."));
            let groups = self.similar_groups(self.default_similar_tolerance(), false);
            if groups.is_empty() {
                note(ui, crate::i18n::tr("Nothing drawn yet."));
            }
            let adding = ui.input(|i| i.modifiers.shift || i.modifiers.command);
            egui::ScrollArea::vertical().max_height(160.0).id_salt("op_shape_groups_list").show(ui, |ui| {
                for g in &groups {
                    let all = g.ids.iter().all(|id| self.selected.contains(id));
                    let text = format!("{} x  {}", g.ids.len(), g.class.describe(unit));
                    let icon = match g.class {
                        Class::Circle { .. } => Icon::Circle,
                        Class::Rectangle { .. } => Icon::Rect,
                        Class::Other { .. } => Icon::Curve,
                    };
                    let picked = ui
                        .horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                            crate::icons::paint(ui.painter(), r, icon, true);
                            ui.selectable_label(all, text).clicked()
                        })
                        .inner;
                    if picked {
                        if !adding {
                            self.selected = g.ids.clone();
                        } else if all {
                            self.selected.retain(|id| !g.ids.contains(id));
                        } else {
                            for id in &g.ids {
                                if !self.selected.contains(id) {
                                    self.selected.push(*id);
                                }
                            }
                        }
                    }
                }
            });
        });
        ui.ctx().data_mut(|d| d.insert_temp(open_id, open));
    }

    pub fn op_form(&mut self, ui: &mut Ui, mut op: Op, editing: Option<usize>, mut tab: usize, mut error: Option<String>) {
        let full = ui.available_rect_before_wrap();
        let unit = self.doc.job.unit();
        if let Some((target, mut tool)) = self.tool_list.picked.take() {
            // The tool's own rates for the material being cut, when it has some.
            if let Some(m) = self.doc.cut_material.as_deref().and_then(crate::rates::Material::from_key) {
                crate::rates::use_for(&mut tool, m, self.machine_in_use().map(|x| x.name.as_str()));
            }
            let tool = tool.in_units(self.doc.job.units == Units::Mm);
            if target == 0 {
                if op.stepover > 0.0 {
                    op.stepover = (tool.dia * tool.stepover).max(1e-4);
                }
                op.tool = tool;
            } else if target == 2 {
                // Another, smaller clearing tool: the list stays largest first.
                op.more_clearance.push(tool);
                op.more_clearance.sort_by(|a, b| b.dia.total_cmp(&a.dia));
            } else {
                op.clearance_tool = Some(tool);
            }
        }
        let mut action = 0;
        let bar_height = if error.is_some() { 76.0 } else { 44.0 };
        let (form, bar) = full.split_top_bottom_at_y(full.bottom() - bar_height);
        ui.scope_builder(egui::UiBuilder::new().max_rect(form), |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                egui::Frame::new().inner_margin(egui::Margin { left: 14, right: 14, top: 6, bottom: 6 }).show(ui, |ui| {
                    ui.set_width(full.width() - 30.0);
                    ui.spacing_mut().item_spacing.y = 6.0;
                    // Burin's own head: what kind of cut, small, then its name as the title.
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(34.0, 34.0), egui::Sense::hover());
                        crate::icons::paint(ui.painter(), r, op_icon(op.kind), true);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            crate::ui::small_caps(ui, op.kind.title());
                            ui.add(
                                TextEdit::singleline(&mut op.name)
                                    .font(egui::FontId::proportional(15.0))
                                    .desired_width(f32::INFINITY)
                                    .hint_text(crate::i18n::tr("Name")),
                            );
                        });
                    });
                    if !matches!(op.kind, OpKind::Rough3D | OpKind::Finish3D) {
                        self.op_shapes(ui, unit);
                    }
                    self.op_depths(ui, &mut op, unit);
                    self.op_tool(ui, &mut op, unit);
                    match op.kind {
                        OpKind::Profile => self.profile_cards(ui, &mut op, unit, &mut tab),
                        OpKind::Pocket => self.pocket_cards(ui, &mut op, unit),
                        OpKind::Drill => drill_cards(ui, &mut op, unit),
                        OpKind::Engrave => engrave_cards(ui, &mut op, unit),
                        OpKind::VCarve => self.vcarve_cards(ui, &mut op, unit),
                        OpKind::Prism => {
                            card(ui, |ui| {
                                ui.horizontal(|ui| {
                                    bold(ui, crate::i18n::tr("Cut"));
                                    ui.radio_value(&mut op.climb, true, crate::i18n::tr("Climb"));
                                    ui.radio_value(&mut op.climb, false, crate::i18n::tr("Conventional"));
                                });
                            });
                        }
                        OpKind::Texture => texture_cards(ui, &mut op, unit),
                        OpKind::Moulding => moulding_cards(ui, &mut op, unit),
                        OpKind::Flute => flute_cards(ui, &mut op),
                        OpKind::Thread => thread_cards(ui, &mut op, unit),
                        OpKind::Photo => self.photo_cards(ui, &mut op, unit),
                        OpKind::Chamfer => {
                            card(ui, |ui| {
                                crate::ui::icon_caps(ui, Icon::Rotate, crate::i18n::tr("Direction"));
                                if let Some(k) = crate::ui::pictured_pills(
                                    ui,
                                    &[
                                        (Some(crate::ui::Pic::Climb), crate::i18n::tr("Climb")),
                                        (Some(crate::ui::Pic::Conventional), crate::i18n::tr("Conventional")),
                                    ],
                                    if op.climb { 0 } else { 1 },
                                ) {
                                    op.climb = k == 0;
                                    op.chamfer_direction = true;
                                }
                                crate::ui::explain_direction(ui, op.climb);
                                if !op.chamfer_direction {
                                    ui.label(
                                        RichText::new(crate::i18n::tr(
                                            "For now it goes the way each line was drawn, as in the job file it came from.",
                                        ))
                                        .size(11.5)
                                        .color(theme::MUTED()),
                                    );
                                }
                            });
                        }
                        OpKind::Rough3D => {
                            // As in finishing: each only where the larger ones before it couldn't reach.
                            self.clearance_card(ui, &mut op, crate::i18n::tr("Larger tools rough first"), true);
                            model_cards(ui, &mut op, unit);
                        }
                        OpKind::Finish3D => {
                            // Larger tools first, the toolpath's own tool only where they couldn't reach.
                            self.clearance_card(ui, &mut op, crate::i18n::tr("Larger tools finish first"), true);
                            model_cards(ui, &mut op, unit);
                        }
                    }
                    if matches!(op.kind, OpKind::Pocket | OpKind::Drill | OpKind::VCarve | OpKind::Prism) {
                        card(ui, |ui| {
                            let mut by_selection = op.order == toolpath::Order::AsDrawn;
                            if ui.checkbox(&mut by_selection, crate::i18n::tr("Cut in the order the shapes were picked")).changed() {
                                op.order = if by_selection { toolpath::Order::AsDrawn } else { toolpath::Order::Nearest };
                            }
                        });
                    }
                    self.op_footer(ui, &mut op, unit);
                });
            });
        });
        // Always in view, however long the form above it.
        ui.scope_builder(egui::UiBuilder::new().max_rect(bar), |ui| {
            ui.painter().hline(bar.x_range(), bar.top(), egui::Stroke::new(1.0, theme::LINE()));
            egui::Frame::new().inner_margin(egui::Margin { left: 14, right: 14, top: 8, bottom: 8 }).show(ui, |ui| {
                ui.set_width(bar.width() - 30.0);
                if let Some(e) = &error {
                    ui.colored_label(theme::ERROR, e);
                }
                ui.horizontal(|ui| {
                    if primary(ui, crate::i18n::tr("Calculate"), 92.0).clicked() {
                        action = 1;
                    }
                    ui.add_space((ui.available_width() - 80.0).max(0.0));
                    if wide(ui, crate::i18n::tr("Close"), 74.0).clicked() {
                        action = 2;
                    }
                });
            });
        });
        if matches!(self.right, RightMode::Op { .. }) {
            error = if action == 0 { error } else { None };
            self.right = RightMode::Op { op: Box::new(op), editing, tab, error };
        }
        match action {
            1 => self.confirm_depth_then_calculate(),
            2 => self.right = RightMode::List,
            _ => {}
        }
    }

    fn op_depths(&mut self, ui: &mut Ui, op: &mut Op, unit: &str) {
        match op.kind {
            OpKind::Profile | OpKind::Pocket | OpKind::Drill | OpKind::Thread | OpKind::Photo => {
                // From where to where, on one line.
                card(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    crate::ui::icon_caps(ui, Icon::Measure, crate::i18n::tr("Depth"));
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.label(crate::i18n::tr("from"));
                        crate::ui::number_formula(ui, &mut op.start_depth, &mut op.formulas.start_depth, 46.0);
                        ui.label(crate::i18n::tr("down to"));
                        crate::ui::number_formula(ui, &mut op.cut_depth, &mut op.formulas.cut_depth, 46.0);
                        ui.label(unit);
                    });
                });
            }
            OpKind::VCarve => {
                card(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    crate::ui::icon_caps(ui, Icon::Measure, crate::i18n::tr("Depth"));
                    labelled_formula(
                        ui,
                        crate::i18n::tr("Start depth"),
                        theme::LABEL_DEPTH_ROWS,
                        &mut op.start_depth,
                        &mut op.formulas.start_depth,
                        theme::FIELD_TOOLPATH,
                        unit,
                    );
                    let mut flat = op.flat_depth > 0.0;
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut flat, crate::i18n::tr("Flat depth")).changed() {
                            op.flat_depth = if flat { self.doc.job.thickness * 0.2 } else { 0.0 };
                            op.formulas.flat_depth.clear();
                            if !flat {
                                op.clearance_tool = None;
                            }
                        }
                        ui.add_space(theme::GAP_GROUP);
                        ui.add_enabled_ui(flat, |ui| {
                            if flat {
                                crate::ui::number_formula(ui, &mut op.flat_depth, &mut op.formulas.flat_depth, 50.0);
                            } else {
                                ui.label(RichText::new(crate::i18n::tr("None")).color(theme::FAINT()));
                            }
                            ui.label(unit);
                        });
                    });
                });
            }
            OpKind::Prism => {
                card(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    crate::ui::icon_caps(ui, Icon::Measure, crate::i18n::tr("Depth"));
                    labelled_formula(
                        ui,
                        crate::i18n::tr("Start depth"),
                        theme::LABEL_DEPTH_ROWS,
                        &mut op.start_depth,
                        &mut op.formulas.start_depth,
                        theme::FIELD_TOOLPATH,
                        unit,
                    );
                    labelled_formula(
                        ui,
                        crate::i18n::tr("Prism Depth"),
                        theme::LABEL_DEPTH_ROWS,
                        &mut op.cut_depth,
                        &mut op.formulas.cut_depth,
                        theme::FIELD_TOOLPATH,
                        unit,
                    );
                    ui.vertical_centered(|ui| {
                        if wide(ui, crate::i18n::tr("Set Depth for Full Prism"), 170.0).clicked() {
                            let half = (op.tool.angle.to_radians() / 2.0).tan().max(1e-3);
                            let widest = toolpath::widest_inside(&self.selected_paths());
                            if widest > 0.0 {
                                op.cut_depth = widest / half;
                            } else {
                                self.status = crate::i18n::tr("Select the closed shapes first.").into();
                            }
                        }
                    });
                });
            }
            OpKind::Texture => {
                card(ui, |ui| {
                    labelled_formula(
                        ui,
                        crate::i18n::tr("Start Depth"),
                        theme::LABEL_TEXTURE_ROWS,
                        &mut op.start_depth,
                        &mut op.formulas.start_depth,
                        theme::FIELD_FORM_WIDE,
                        unit,
                    );
                });
            }
            OpKind::Flute => {
                card(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    crate::ui::icon_caps(ui, Icon::Measure, crate::i18n::tr("Depth"));
                    labelled_formula(
                        ui,
                        crate::i18n::tr("Start depth"),
                        theme::LABEL_DEPTH_ROWS,
                        &mut op.start_depth,
                        &mut op.formulas.start_depth,
                        theme::FIELD_TOOLPATH,
                        unit,
                    );
                    labelled_formula(
                        ui,
                        crate::i18n::tr("Flute depth"),
                        theme::LABEL_DEPTH_ROWS,
                        &mut op.cut_depth,
                        &mut op.formulas.cut_depth,
                        theme::FIELD_TOOLPATH,
                        unit,
                    );
                });
            }
            OpKind::Chamfer => {
                card(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    bold(ui, crate::i18n::tr("Chamfer"));
                    labelled_formula(
                        ui,
                        crate::i18n::tr("Start depth"),
                        theme::LABEL_DEPTH_ROWS,
                        &mut op.start_depth,
                        &mut op.formulas.start_depth,
                        theme::FIELD_TOOLPATH,
                        unit,
                    );
                    labelled(
                        ui,
                        crate::i18n::tr("Chamfer width"),
                        theme::LABEL_DEPTH_ROWS,
                        &mut op.chamfer_width,
                        theme::FIELD_TOOLPATH,
                        unit,
                    );
                    note(ui, &tf!("Cut depth: {} {unit}", toolpath::trim(toolpath::chamfer_depth(op))));
                    note(ui, crate::i18n::tr("The tip of the V-bit follows the line."));
                });
            }
            _ => {}
        }
    }

    fn op_tool(&mut self, ui: &mut Ui, op: &mut Op, unit: &str) {
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            let (select, edit) = tool_card(ui, &op.tool);
            // The machine in use says when this tool's rates are past it, as the checks will.
            if let Some(m) = self.machine_in_use() {
                for said in crate::machines::tool_fits(m, &op.tool) {
                    ui.label(RichText::new(said).size(11.5).color(theme::WARNING));
                }
            }
            if select {
                self.open_tool_list(Some(0));
            }
            if edit {
                self.tp_list.edit_passes = !self.tp_list.edit_passes;
            }
            if matches!(op.kind, OpKind::Profile | OpKind::Pocket | OpKind::Rough3D) {
                let passes = toolpath::pass_list(op).len();
                ui.horizontal_wrapped(|ui| {
                    let said = if op.kind == OpKind::Rough3D {
                        crate::i18n::tr("Passes chosen as it goes").to_string()
                    } else if passes == 1 {
                        crate::i18n::tr("In one pass").to_string()
                    } else {
                        tf!("In {passes} passes")
                    };
                    ui.label(RichText::new(said).color(theme::MUTED()));
                    if crate::ui::worded_button(ui, true, Icon::TpRough, crate::i18n::tr("Change passes...")).clicked() {
                        self.open_passes(op);
                    }
                });
            }
            if self.tp_list.edit_passes {
                ui.separator();
                labelled(ui, crate::i18n::tr("Pass depth"), theme::LABEL_TOOL_ROWS, &mut op.tool.pass_depth, theme::FIELD_TOOLPATH, unit);
                labelled(ui, crate::i18n::tr("Diameter"), theme::LABEL_TOOL_ROWS, &mut op.tool.dia, theme::FIELD_TOOLPATH, unit);
                if matches!(op.tool.kind, ToolKind::VBit | ToolKind::Engraving) {
                    labelled(
                        ui,
                        crate::i18n::tr("Angle"),
                        theme::LABEL_TOOL_ROWS,
                        &mut op.tool.angle,
                        theme::FIELD_TOOLPATH,
                        crate::i18n::tr("degrees"),
                    );
                }
                let mut percent = op.tool.stepover * 100.0;
                if labelled(ui, crate::i18n::tr("Stepover"), theme::LABEL_TOOL_ROWS, &mut percent, theme::FIELD_TOOLPATH, "%") {
                    op.tool.stepover = (percent / 100.0).clamp(0.01, 1.0);
                }
                rate_fields(ui, &mut op.tool, unit, theme::LABEL_TOOL_ROWS, theme::FIELD_TOOLPATH);
                labelled(
                    ui,
                    crate::i18n::tr("Spindle"),
                    theme::LABEL_TOOL_ROWS,
                    &mut op.tool.rpm,
                    theme::FIELD_TOOLPATH,
                    crate::i18n::tr("rpm"),
                );
            }
            if op.kind == OpKind::Engrave {
                ui.separator();
                labelled_formula(
                    ui,
                    crate::i18n::tr("Depth / Pressure"),
                    theme::LABEL_DEPTH_PRESSURE,
                    &mut op.cut_depth,
                    &mut op.formulas.cut_depth,
                    theme::FIELD_TOOLPATH,
                    unit,
                );
            }
        });
    }

    /// The larger tool used to clear a pocket or the flats of a V-carve.
    fn clearance_card(&mut self, ui: &mut Ui, op: &mut Op, title: &str, enabled: bool) {
        card(ui, |ui| {
            ui.add_enabled_ui(enabled, |ui| {
                let mut on = op.clearance_tool.is_some();
                if ui.checkbox(&mut on, title).changed() {
                    if on {
                        self.open_tool_list(Some(1));
                    } else {
                        op.clearance_tool = None;
                    }
                }
                let Some(first) = op.clearance_tool.clone() else { return };
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(first.label()).strong());
                    if ui.small_button(crate::i18n::tr("Change...")).clicked() {
                        self.open_tool_list(Some(1));
                    }
                });
                // Smaller ones after it, each only where the one before couldn't reach.
                let chain = op.clearing_chain();
                let mut gone = None;
                for (k, t) in op.more_clearance.iter().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(tf!("then {}", t.label())).strong());
                        if crate::ui::icon_button_saying(
                            ui,
                            Icon::Trash,
                            crate::i18n::tr("Take this tool out"),
                            crate::i18n::tr("Take this tool out"),
                            true,
                            false,
                        )
                        .clicked()
                        {
                            gone = Some(k);
                        }
                    });
                    if !chain.iter().any(|c| c.same_cutter(t)) {
                        let wording = crate::i18n::tr(
                            "Not used: it has to be smaller than the one before and bigger \
                            than the toolpath's own tool.",
                        );
                        ui.label(RichText::new(wording).size(11.5).color(theme::WARNING));
                    }
                }
                if let Some(k) = gone {
                    op.more_clearance.remove(k);
                }
                let tooltip = crate::i18n::tr(
                    "Each smaller tool clears only where the one before it couldn't reach: \
                    corners and narrow parts. The toolpath's own tool comes last.",
                );
                if crate::ui::worded_button(ui, true, Icon::Tools, crate::i18n::tr("Add a smaller one...")).on_hover_text(tooltip).clicked()
                {
                    self.open_tool_list(Some(2));
                }
            });
        });
    }

    fn pocket_cards(&mut self, ui: &mut Ui, op: &mut Op, unit: &str) {
        if self.show_advanced {
            self.clearance_card(ui, op, crate::i18n::tr("A bigger cutter clears first"), true);
        }
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            crate::ui::icon_caps(ui, Icon::TpPocket, crate::i18n::tr("Clearing"));
            let way = if op.adaptive {
                2
            } else if op.raster {
                1
            } else {
                0
            };
            if let Some(k) = crate::ui::pictured_pills(
                ui,
                &[
                    (Some(crate::ui::Pic::ClearOffset), crate::i18n::tr("Offset")),
                    (Some(crate::ui::Pic::ClearRaster), crate::i18n::tr("Raster")),
                    (Some(crate::ui::Pic::ClearAdaptive), crate::i18n::tr("Adaptive")),
                ],
                way,
            ) {
                op.raster = k == 1;
                op.adaptive = k == 2;
            }
            crate::ui::explain(
                ui,
                [crate::ui::Pic::ClearOffset, crate::ui::Pic::ClearRaster, crate::ui::Pic::ClearAdaptive][if op.adaptive {
                    2
                } else if op.raster {
                    1
                } else {
                    0
                }],
                if op.adaptive {
                    crate::i18n::tr(
                        "The cutter never bites more than its stepover: gentler on small cutters. Taken from other CAM programs.",
                    )
                } else if op.raster {
                    crate::i18n::tr("Back and forth in straight rows.")
                } else {
                    crate::i18n::tr("Rings that follow the shape, from the middle out.")
                },
            );
            crate::ui::icon_caps(ui, Icon::Rotate, crate::i18n::tr("Direction"));
            if let Some(k) = crate::ui::pictured_pills(
                ui,
                &[
                    (Some(crate::ui::Pic::Climb), crate::i18n::tr("Climb")),
                    (Some(crate::ui::Pic::Conventional), crate::i18n::tr("Conventional")),
                ],
                if op.climb { 0 } else { 1 },
            ) {
                op.climb = k == 0;
            }
            crate::ui::explain_direction(ui, op.climb);
            if op.raster {
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Rows at"));
                    crate::ui::number(ui, &mut op.raster_angle, 44.0);
                    ui.label("°");
                });
                ui.checkbox(&mut op.raster_second, crate::i18n::tr("Second raster at 90°"));
                ui.label(RichText::new(crate::i18n::tr("Round the wall")).size(12.0).color(theme::MUTED()));
                let pass = match op.profile_pass {
                    ProfilePass::First => 0,
                    ProfilePass::Last => 1,
                    ProfilePass::None => 2,
                };
                if let Some(k) = crate::ui::pictured_pills(
                    ui,
                    &[
                        (Some(crate::ui::Pic::WallFirst), crate::i18n::tr("before")),
                        (Some(crate::ui::Pic::WallLast), crate::i18n::tr("after")),
                        (Some(crate::ui::Pic::WallNever), crate::i18n::tr("never")),
                    ],
                    pass,
                ) {
                    op.profile_pass = [ProfilePass::First, ProfilePass::Last, ProfilePass::None][k];
                }
                if op.profile_pass != ProfilePass::None {
                    labelled(
                        ui,
                        crate::i18n::tr("Rows stop short by"),
                        theme::LABEL_AUTO,
                        &mut op.raster_allowance,
                        theme::FIELD_OPTION,
                        unit,
                    );
                }
            }
            crate::ui::allowance_box(ui, &mut op.allowance, &mut op.formulas.allowance, crate::ui::AllowanceOn::Pocket, unit);
            ui.checkbox(&mut op.ramp, crate::i18n::tr("Ramp down instead of plunging"));
            let tooltip = crate::i18n::tr(
                "When the way to the next depth's start runs through what was just cleared, \
                the tool goes across at that depth and down, instead of lifting: fewer lifts, a shorter time.",
            );
            ui.checkbox(&mut op.fewer_lifts, crate::i18n::tr("Stay down from one depth to the next")).on_hover_text(tooltip);
            if op.ramp {
                labelled(ui, crate::i18n::tr("over"), theme::LABEL_AUTO, &mut op.ramp_distance, theme::FIELD_OPTION, unit);
            }
        });
    }

    fn vcarve_cards(&mut self, ui: &mut Ui, op: &mut Op, unit: &str) {
        let flat = op.flat_depth > 0.0;
        self.clearance_card(ui, op, crate::i18n::tr("A flat cutter clears the flat bottoms"), flat);
        if flat && op.clearance_tool.is_some() {
            card(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                crate::ui::icon_caps(ui, Icon::TpVCarve, crate::i18n::tr("Clearing the flats"));
                if let Some(k) = crate::ui::pictured_pills(
                    ui,
                    &[
                        (Some(crate::ui::Pic::ClearOffset), crate::i18n::tr("Offset")),
                        (Some(crate::ui::Pic::ClearRaster), crate::i18n::tr("Raster")),
                    ],
                    usize::from(op.raster),
                ) {
                    op.raster = k == 1;
                }
                if op.raster {
                    ui.horizontal(|ui| {
                        ui.label(crate::i18n::tr("Rows at"));
                        crate::ui::number(ui, &mut op.raster_angle, 44.0);
                        ui.label("°");
                    });
                }
                // Every clearing tool, largest to smallest, comes down this way.
                ui.checkbox(&mut op.ramp, crate::i18n::tr("Ramp down instead of plunging"));
                if op.ramp {
                    labelled(ui, crate::i18n::tr("over"), theme::LABEL_AUTO, &mut op.ramp_distance, theme::FIELD_OPTION, unit);
                }
            });
        }
        if flat && op.clearance_tool.is_none() && op.tool.angle < toolpath::FLAT_TOOL_ANGLE {
            card(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                crate::ui::icon_caps(ui, Icon::TpVCarve, crate::i18n::tr("Clearing the flats"));
                let tooltip = crate::i18n::tr(
                    "Usually only one ring a radius inside is cut; F-Engrave clears the \
                    flat bottom too. Here a ring every stepover, until nothing is left. Burin's own extra.",
                );
                ui.checkbox(&mut op.clear_flat, crate::i18n::tr("Clear the whole flat with this end mill")).on_hover_text(tooltip);
            });
        }
    }

    fn op_footer(&mut self, ui: &mut Ui, op: &mut Op, unit: &str) {
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            if op.kind != OpKind::Moulding {
                ui.horizontal_wrapped(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), egui::Sense::hover());
                    crate::icons::paint(ui.painter(), r, Icon::Select, true);
                    ui.label(tf!("Shapes: {} selected", self.selected.len()));
                    if crate::ui::worded_button(ui, true, Icon::Similar, crate::i18n::tr("Pick by kind..."))
                        .on_hover_text(crate::i18n::tr("Selects shapes by kind, size and layer"))
                        .clicked()
                    {
                        self.open_selector(op);
                    }
                });
            } else {
                note(ui, &tf!("Selected vectors: {}", self.selected.len()));
            }
            let is_3d = op.kind.uses_model();
            if !is_3d && op.kind != OpKind::Moulding && op.kind != OpKind::Engrave {
                if self.doc.components.is_empty() {
                    ui.add_enabled(false, egui::Checkbox::new(&mut op.project, crate::i18n::tr("Follow the 3D model's surface")))
                        .on_disabled_hover_text(crate::i18n::tr("Create a 3D shape first"));
                } else {
                    ui.checkbox(&mut op.project, crate::i18n::tr("Follow the 3D model's surface"));
                }
            }
            egui::CollapsingHeader::new(crate::i18n::tr("Notes")).id_salt("toolpath-notes").default_open(!op.notes.is_empty()).show(
                ui,
                |ui| {
                    ui.add(TextEdit::multiline(&mut op.notes).desired_width(f32::INFINITY).desired_rows(2));
                },
            );
            if matches!(op.kind, OpKind::Profile | OpKind::Pocket) {
                ui.checkbox(&mut self.show_advanced, crate::i18n::tr("Show every option"));
            }
            let m = self.doc.machine;
            ui.add(
                egui::Label::new(
                    RichText::new(tf!(
                        "Lifts to {} {unit} between cuts; starts and ends at X{:.2} Y{:.2} Z{:.2}.",
                        toolpath::trim(m.safe_z),
                        m.home[0],
                        m.home[1],
                        m.home[2]
                    ))
                    .size(11.0)
                    .color(theme::MUTED()),
                )
                .wrap(),
            );
        });
    }

    // ----- Tool list -----

    pub fn open_tool_list(&mut self, target: Option<u8>) {
        self.tool_list.edit = Some(self.doc.tools.clone());
        self.tool_list.groups_edit = self.doc.tool_groups.clone();
        self.tool_list.group_picked = None;
        self.tool_list.target = target;
        self.tool_list.open = true;
    }

    pub fn tool_list(&mut self, ctx: &egui::Context) {
        let Some(mut tools) = self.tool_list.edit.clone() else { return };
        // The material being cut, the job's: chosen in the tool's form, kept with the job.
        let mut chosen = self
            .doc
            .cut_material
            .as_deref()
            .and_then(crate::rates::Material::from_key)
            .and_then(|m| crate::rates::MATERIALS.iter().position(|x| *x == m))
            .unwrap_or(0);
        let chosen_before = chosen;
        // The CNC machine in use, whose own rates a tool may keep.
        let machine: Option<String> = self.machine_in_use().map(|m| m.name.clone());
        // Only the tools set for the job's material, when asked.
        let keep_to: Option<String> = self.tool_list.for_material.then(|| crate::rates::MATERIALS[chosen].key().to_string());
        let mut close: Option<bool> = None;
        let mut open = true;
        self.tool_list.index = self.tool_list.index.min(tools.len().saturating_sub(1));
        egui::Window::new(crate::i18n::tr("Tool List"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.allocate_ui(vec2(600.0, 470.0), |ui| {
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| self.tool_tree_column(ui, &mut tools, chosen, keep_to.as_deref()));
                        ui.add_space(10.0);
                        ui.vertical(|ui| {
                            ui.set_width(350.0);
                            let Some(t) = tools.get_mut(self.tool_list.index) else { return };
                            tool_form(ui, t, &mut chosen, machine.as_deref());
                        });
                    })
                });
                ui.separator();
                close = self.tool_footer(ui, &tools);
            });
        if !open {
            close = Some(false);
        }
        if chosen != chosen_before {
            self.doc.cut_material = Some(crate::rates::MATERIALS[chosen].key().to_string());
            self.dirty = true;
        }
        self.tool_list_finish(tools, close);
    }

    /// The tree of the tools on the left, with its buttons.
    fn tool_tree_column(&mut self, ui: &mut Ui, tools: &mut Vec<Tool>, chosen: usize, keep_to: Option<&str>) {
        ui.set_width(226.0);
        let material_name = crate::rates::MATERIALS[chosen].name();
        ui.checkbox(&mut self.tool_list.for_material, tf!("Only those set for {}", material_name)).on_hover_text(crate::i18n::tr(
            "Lists only the tools with rates of their own for the material being cut (Keep for ... in a tool's form).",
        ));
        egui::Frame::new().fill(theme::INPUT()).corner_radius(5).inner_margin(6).show(ui, |ui| {
            ui.set_width(214.0);
            let mut dropped: Option<(usize, String)> = None;
            let mut moved: Option<(String, String)> = None;
            self.tool_tree(ui, tools, keep_to, &mut dropped, &mut moved);
            if let Some((i, group)) = dropped {
                // With Ctrl (Cmd on a Mac) held, a copy goes there and the tool stays.
                if ui.input(|inp| inp.modifiers.command) {
                    if let Some(mut copy) = tools.get(i).cloned() {
                        copy.group = group;
                        copy.name = tf!("{} (copy)", copy.name);
                        copy.number = tools.iter().map(|t| t.number).max().unwrap_or(0) + 1;
                        tools.push(copy);
                        self.tool_list.index = tools.len() - 1;
                        self.tool_list.group_picked = None;
                    }
                } else if let Some(t) = tools.get_mut(i) {
                    t.group = group;
                    self.tool_list.index = i;
                    self.tool_list.group_picked = None;
                }
            }
            if let Some((group, into)) = moved {
                if let Some(now) = move_group(&mut self.tool_list.groups_edit, tools, &group, &into) {
                    self.tool_list.group_picked = Some(now);
                }
            }
        });
        ui.label(
            RichText::new(crate::i18n::tr("Drag a tool onto a group to move it there; with Ctrl, a copy goes there."))
                .size(11.0)
                .color(theme::MUTED()),
        );
        ui.add_space(2.0);
        self.tool_buttons(ui, tools);
        self.tool_new_group(ui);
        self.tool_import_export(ui, tools);
    }

    /// The folders and tools, each tool a thing to drag; what is dropped on a folder is handed back.
    fn tool_tree(
        &mut self,
        ui: &mut Ui,
        tools: &[Tool],
        keep_to: Option<&str>,
        dropped: &mut Option<(usize, String)>,
        moved: &mut Option<(String, String)>,
    ) {
        egui::ScrollArea::vertical().max_height(380.0).id_salt("tools_tree").show(ui, |ui| {
            // The user's own groups first, each a folder tools and groups can be dragged onto,
            // with groups inside groups (types 11 and 12).
            let groups = group_paths(&self.tool_list.groups_edit, tools);
            let mut tree = GroupTree {
                tools,
                groups: &groups,
                index: &mut self.tool_list.index,
                picked: &mut self.tool_list.group_picked,
                dropped,
                moved,
                material: keep_to,
            };
            for top in groups.iter().filter(|g| !g.contains(GROUP_SEP)) {
                tree.show(ui, top);
            }
            for (metric, group) in [(false, crate::i18n::tr("Imperial Tools")), (true, crate::i18n::tr("Metric Tools"))] {
                let shown = egui::CollapsingHeader::new(group).default_open(true).show(ui, |ui| {
                    for (kind, name) in [
                        (ToolKind::EndMill, crate::i18n::tr("End Mills")),
                        (ToolKind::BallNose, crate::i18n::tr("Ball Nose")),
                        (ToolKind::VBit, crate::i18n::tr("V-Bits")),
                        (ToolKind::Engraving, crate::i18n::tr("Engraving")),
                        (ToolKind::Drill, crate::i18n::tr("Drills")),
                    ] {
                        let ids: Vec<usize> = (0..tools.len())
                            .filter(|i| {
                                tools[*i].metric == metric
                                    && tools[*i].kind == kind
                                    && tools[*i].group.is_empty()
                                    && listed(&tools[*i], keep_to)
                            })
                            .collect();
                        if ids.is_empty() {
                            continue;
                        }
                        egui::CollapsingHeader::new(name)
                            .id_salt((metric, name))
                            .default_open(kind == ToolKind::EndMill || kind == ToolKind::BallNose)
                            .show(ui, |ui| {
                                for i in ids {
                                    let r = ui
                                        .selectable_label(
                                            self.tool_list.index == i && self.tool_list.group_picked.is_none(),
                                            tools[i].name.as_str(),
                                        )
                                        .interact(egui::Sense::click_and_drag());
                                    r.dnd_set_drag_payload(i);
                                    if r.clicked() {
                                        self.tool_list.index = i;
                                        self.tool_list.group_picked = None;
                                    }
                                }
                            });
                    }
                });
                // Dropped back on the units' folder, a tool leaves its group, and a group goes to the top.
                if let Some(i) = shown.header_response.dnd_release_payload::<usize>() {
                    *dropped = Some((*i, String::new()));
                }
                if let Some(g) = shown.header_response.dnd_release_payload::<GroupDrag>() {
                    *moved = Some((g.0.clone(), String::new()));
                }
            }
        });
    }

    /// New, Copy and Delete.
    fn tool_buttons(&mut self, ui: &mut Ui, tools: &mut Vec<Tool>) {
        ui.horizontal(|ui| {
            if wide(ui, crate::i18n::tr("New ..."), 68.0).clicked() {
                let mut t = toolpath::default_tools().remove(1);
                t.name = crate::i18n::tr("New Tool").into();
                t.number = tools.iter().map(|t| t.number).max().unwrap_or(0) + 1;
                // With a group chosen, the new tool goes straight into it.
                t.group = self.tool_list.group_picked.clone().unwrap_or_default();
                tools.push(t);
                self.tool_list.index = tools.len() - 1;
            }
            if wide(ui, crate::i18n::tr("Copy ..."), 68.0).clicked() {
                if let Some(mut t) = tools.get(self.tool_list.index).cloned() {
                    t.name += crate::i18n::tr(" copy");
                    t.number = tools.iter().map(|t| t.number).max().unwrap_or(0) + 1;
                    tools.push(t);
                    self.tool_list.index = tools.len() - 1;
                }
            }
            if ui.add_enabled(tools.len() > 1, egui::Button::new(crate::i18n::tr("Delete")).min_size(vec2(68.0, 20.0))).clicked() {
                tools.remove(self.tool_list.index);
                self.tool_list.index = self.tool_list.index.min(tools.len() - 1);
            }
        });
    }

    /// New Group: a name, then Apply makes the group, which tools are dragged onto.
    fn tool_new_group(&mut self, ui: &mut Ui) {
        match self.tool_list.new_group.take() {
            None => {
                if wide(ui, crate::i18n::tr("New Group"), 216.0).clicked() {
                    self.tool_list.new_group = Some(crate::i18n::tr("New Group").into());
                }
            }
            Some(mut name) => {
                let mut keep = true;
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut name).desired_width(120.0));
                    if ui.add_enabled(!name.trim().is_empty(), egui::Button::new(crate::i18n::tr("Apply"))).clicked() {
                        // An empty group; tools are dragged onto it. With a group chosen, it goes inside that one.
                        let name = name.trim().replace(GROUP_SEP, "-");
                        let name = match &self.tool_list.group_picked {
                            Some(parent) => format!("{parent}{GROUP_SEP}{name}"),
                            None => name,
                        };
                        if !self.tool_list.groups_edit.contains(&name) {
                            self.tool_list.groups_edit.push(name);
                        }
                        keep = false;
                    }
                    if ui.button(crate::i18n::tr("Cancel")).clicked() {
                        keep = false;
                    }
                });
                if keep {
                    self.tool_list.new_group = Some(name);
                }
            }
        }
    }

    /// Tool lists read from a file and written to one.
    fn tool_import_export(&mut self, ui: &mut Ui, tools: &mut Vec<Tool>) {
        ui.horizontal(|ui| {
            if wide(ui, crate::i18n::tr("Import ..."), 106.0).clicked() {
                if let Some(path) = crate::platform::FileDialog::new().add_filter(crate::i18n::tr("Tool list"), &["json"]).pick_file() {
                    match crate::platform::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<Vec<Tool>>(&t).ok()) {
                        Some(more) => tools.extend(more),
                        None => self.message = Some(tf!("{} is not a tool list.", path.display())),
                    }
                }
            }
            if wide(ui, crate::i18n::tr("Export ..."), 106.0).clicked() {
                if let Some(path) = crate::platform::FileDialog::new()
                    .add_filter(crate::i18n::tr("Tool list"), &["json"])
                    .set_file_name("tools.json")
                    .save_file()
                {
                    if let Ok(text) = serde_json::to_string_pretty(&tools) {
                        if let Err(e) = crate::platform::write(&path, text) {
                            self.message = Some(tf!("Could not write {}: {e}", path.display()));
                        }
                    }
                }
            }
        });
    }
    /// The Cancel and OK buttons. Says how the window is to close, if it is.
    fn tool_footer(&mut self, ui: &mut Ui, tools: &[Tool]) -> Option<bool> {
        let mut close = None;
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if wide(ui, crate::i18n::tr("Cancel"), 74.0).clicked() {
                close = Some(false);
            }
            let label = if self.tool_list.target.is_some() { crate::i18n::tr("Use This Tool") } else { "OK" };
            // A V-Carve's carving tool can't be an end mill or a drill
            // (seen by the person). Its clearing tool can.
            let vcarve = matches!(&self.right, RightMode::Op { op, .. } if op.kind == OpKind::VCarve);
            let kind = tools.get(self.tool_list.index).map(|t| t.kind);
            let refused = match (vcarve, self.tool_list.target, kind) {
                (true, Some(0), Some(k)) => !vcarve_can_use(k),
                (true, Some(_), Some(k)) => !vcarve_clearing_can_use(k),
                _ => false,
            };
            let r = ui.add_enabled_ui(!refused, |ui| wide(ui, label, 92.0)).inner;
            if refused && self.tool_list.target == Some(0) {
                let tooltip = crate::i18n::tr(
                    "A V-Carve carves with a V-bit, a ball nose or an engraving tool: an end \
                mill or a drill can't be its carving tool.",
                );
                r.on_disabled_hover_text(tooltip);
            } else if refused {
                let tooltip = crate::i18n::tr(
                    "A V-Carve clears its flat areas with an end mill, a ball nose or an \
                engraving tool: a V-bit or a drill can't be its clearing tool.",
                );
                r.on_disabled_hover_text(tooltip);
            } else if r.clicked() {
                close = Some(true);
            }
        });
        close
    }
    /// Takes the edited list into the job, or drops it.
    fn tool_list_finish(&mut self, tools: Vec<Tool>, close: Option<bool>) {
        match close {
            Some(true) => {
                if let (Some(target), Some(t)) = (self.tool_list.target, tools.get(self.tool_list.index)) {
                    self.tool_list.picked = Some((target, t.clone()));
                }
                self.doc.tools = tools;
                self.doc.tool_groups = std::mem::take(&mut self.tool_list.groups_edit);
                // Kept for this computer too: new jobs start with this list.
                self.remember_tools();
                self.tool_list.edit = None;
                self.tool_list.open = false;
            }
            Some(false) => {
                self.tool_list.edit = None;
                self.tool_list.open = false;
            }
            None => self.tool_list.edit = Some(tools),
        }
    }
}

/// The form of the chosen tool, on the right.
fn tool_form(ui: &mut Ui, t: &mut Tool, chosen: &mut usize, machine: Option<&str>) {
    let unit = if t.metric { "mm" } else { crate::i18n::tr("inches") };
    tool_head(ui, t, unit);
    tool_kind_and_notes(ui, t);
    tool_size(ui, t);
    tool_cuts(ui, t, unit);
    tool_material(ui, t, chosen, machine);
    tool_number(ui, t);
}

/// The name of a tool, the bit drawn from the side, and the pattern its name can follow.
fn tool_head(ui: &mut Ui, t: &mut Tool, unit: &str) {
    // Burin's own layout: the bit drawn from the side with its sizes, its kind as
    // pictured choices, then plain headings with their icons.
    ui.horizontal(|ui| {
        bit_side_view(ui, t, unit);
        ui.vertical(|ui| {
            crate::ui::icon_caps(ui, Icon::Tools, crate::i18n::tr("The tool"));
            // Named from its pattern when it has one, kept up to date; else typed.
            if let Some(name) = t.name_from_pattern() {
                t.name = name;
            }
            let typed = t.name_format.trim().is_empty();
            ui.add_enabled(typed, TextEdit::singleline(&mut t.name).desired_width(f32::INFINITY).font(egui::FontId::proportional(14.0)));
        });
    });
    egui::CollapsingHeader::new(crate::i18n::tr("Name from a pattern"))
        .id_salt("tool-name-pattern")
        .default_open(!t.name_format.is_empty())
        .show(ui, |ui| {
            ui.add(TextEdit::singleline(&mut t.name_format).desired_width(theme::TOOL_TEXT_W).hint_text("{kind} {dia} {unit} {maker}"));
            ui.label(
                RichText::new(crate::i18n::tr("Fields: {kind} {dia} {unit} {angle} {number} {flute_length}, and the tool's own below."))
                    .size(11.0)
                    .color(theme::MUTED()),
            );
            ui.add(
                TextEdit::multiline(&mut t.name_values)
                    .desired_rows(2)
                    .desired_width(theme::TOOL_TEXT_W)
                    .hint_text(crate::i18n::tr("maker = ...\ncoating = ..."))
                    .font(egui::TextStyle::Monospace),
            );
        });
}

/// Its kind as pictured choices, its notes and the addresses in them.
fn tool_kind_and_notes(ui: &mut Ui, t: &mut Tool) {
    let kinds = [ToolKind::EndMill, ToolKind::BallNose, ToolKind::VBit, ToolKind::Engraving, ToolKind::Drill];
    let pics = [
        crate::ui::Pic::BitEndMill,
        crate::ui::Pic::BitBallNose,
        crate::ui::Pic::BitV,
        crate::ui::Pic::BitEngraving,
        crate::ui::Pic::BitDrill,
    ];
    let at = kinds.iter().position(|k| *k == t.kind).unwrap_or(0);
    let options: Vec<(Option<crate::ui::Pic>, &str)> = kinds.iter().zip(pics).map(|(k, p)| (Some(p), kind_name(*k))).collect();
    if let Some(k) = crate::ui::pictured_pills(ui, &options, at) {
        t.kind = kinds[k];
    }
    ui.add(TextEdit::multiline(&mut t.notes).desired_rows(2).desired_width(theme::TOOL_TEXT_W).hint_text(crate::i18n::tr("Notes")));
    // Web addresses in the notes (where the tool was bought, its data sheet) open in the browser.
    for link in web_links(&t.notes) {
        ui.hyperlink_to(RichText::new(&link).size(11.5), &link);
    }
}

/// Its diameter, unit and angle.
fn tool_size(ui: &mut Ui, t: &mut Tool) {
    ui.add_space(theme::GAP_GROUP);
    crate::ui::icon_caps(ui, Icon::Measure, crate::i18n::tr("Its size"));
    ui.horizontal(|ui| {
        labelled(ui, crate::i18n::tr("Diameter"), theme::LABEL_TOOL_FORM, &mut t.dia, theme::FIELD_TOOL_FORM, "");
        let before = t.metric;
        egui::ComboBox::from_id_salt("tool_unit")
            .selected_text(if t.metric { "mm" } else { crate::i18n::tr("inches") })
            .width(70.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut t.metric, false, crate::i18n::tr("inches"));
                ui.selectable_value(&mut t.metric, true, "mm");
            });
        if before != t.metric {
            let wanted = t.metric;
            t.metric = before;
            *t = t.in_units(wanted);
        }
    });
    if matches!(t.kind, ToolKind::VBit | ToolKind::Engraving) {
        labelled(
            ui,
            crate::i18n::tr("Included Angle"),
            theme::LABEL_TOOL_FORM,
            &mut t.angle,
            theme::FIELD_TOOL_FORM,
            crate::i18n::tr("degrees"),
        );
    }
}

/// How it cuts and how fast: depths, stepover, spindle speed and feed rates.
fn tool_cuts(ui: &mut Ui, t: &mut Tool, unit: &str) {
    ui.add_space(theme::GAP_GROUP);
    crate::ui::icon_caps(ui, Icon::TpProfile, crate::i18n::tr("How it cuts"));
    labelled(ui, crate::i18n::tr("Pass Depth"), theme::LABEL_TOOL_FORM, &mut t.pass_depth, theme::FIELD_TOOL_FORM, unit);
    labelled(ui, crate::i18n::tr("Flute Length"), theme::LABEL_TOOL_FORM, &mut t.flute_length, theme::FIELD_TOOL_FORM, unit);
    ui.label(egui::RichText::new(crate::i18n::tr("How deep it can cut. 0 if not known.")).size(11.5).color(crate::theme::MUTED()));
    ui.horizontal(|ui| {
        let mut across = t.dia * t.stepover;
        if labelled(ui, crate::i18n::tr("Stepover"), theme::LABEL_TOOL_FORM, &mut across, theme::FIELD_TOOL_FORM, unit) && t.dia > 0.0 {
            t.stepover = (across / t.dia).clamp(0.005, 1.0);
        }
        let mut percent = t.stepover * 100.0;
        if number(ui, &mut percent, 50.0) {
            t.stepover = (percent / 100.0).clamp(0.005, 1.0);
        }
        ui.label("%");
    });
    ui.add_space(theme::GAP_GROUP);
    crate::ui::icon_caps(ui, Icon::Clock, crate::i18n::tr("How fast"));
    labelled(ui, crate::i18n::tr("Spindle Speed"), theme::LABEL_TOOL_FORM, &mut t.rpm, theme::FIELD_TOOL_FORM, crate::i18n::tr("rpm"));
    rate_fields(ui, t, unit, theme::LABEL_TOOL_FORM, theme::FIELD_TOOL_FORM);
}

/// The material being cut: starting points, and the tool's own rates for it, kept and brought back.
fn tool_material(ui: &mut Ui, t: &mut Tool, chosen: &mut usize, machine: Option<&str>) {
    // The material being cut (the job's): starting points from it and the tool's
    // size, and the tool's own rates for it, kept and brought back.
    let memory = egui::Id::unique("rates-material");
    let before = *chosen;
    let mut flutes: u32 = ui.data(|d| d.get_temp(memory.with("flutes"))).unwrap_or(2);
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("rates-material").selected_text(crate::rates::MATERIALS[*chosen].name()).width(130.0).show_ui(
            ui,
            |ui| {
                for (i, m) in crate::rates::MATERIALS.iter().enumerate() {
                    let own = if t.for_materials.iter().any(|r| r.material == m.key()) {
                        format!("{} ✓", m.name())
                    } else {
                        m.name().to_string()
                    };
                    ui.selectable_value(chosen, i, own);
                }
            },
        );
        let mut many = flutes as usize;
        if crate::ui::count_box(ui, &mut many, 30.0) {
            flutes = many.clamp(1, 6) as u32;
        }
        ui.label(crate::i18n::tr(" flutes").trim());
        let tooltip = crate::i18n::tr(
            "Feed, plunge and pass depth from the usual chip load for this material and \
                size. Starting points: your tool maker's figures come first.",
        );
        if ui.button(crate::i18n::tr("Suggest")).on_hover_text(tooltip).clicked() {
            *t = crate::rates::suggest(t, crate::rates::MATERIALS[*chosen], flutes);
        }
    });
    let material = crate::rates::MATERIALS[*chosen];
    // Kept for the machine in use alone, when asked.
    let mut on_machine: bool = ui.data(|d| d.get_temp(memory.with("on-machine"))).unwrap_or(false);
    if *chosen != before {
        crate::rates::use_for(t, material, machine);
    }
    if let Some(name) = machine {
        ui.checkbox(&mut on_machine, tf!("Only on {}", name)).on_hover_text(crate::i18n::tr(
            "The rates kept are this machine's own: the other machines go on with those kept for any machine.",
        ));
    }
    let only_on = machine.filter(|_| on_machine);
    ui.horizontal_wrapped(|ui| {
        let tooltip = crate::i18n::tr(
            "These rates become this tool's own for this material: choosing the \
                material again, or this tool while cutting it, brings them back.",
        );
        if ui.button(tf!("Keep for {}", material.name())).on_hover_text(tooltip).clicked() {
            crate::rates::keep_for(t, material, only_on);
        }
        let kept: Vec<String> = t
            .for_materials
            .iter()
            .filter_map(|r| {
                let name = crate::rates::Material::from_key(&r.material)?.name();
                Some(if r.machine.is_empty() { name.to_string() } else { format!("{name} ({})", r.machine) })
            })
            .collect();
        if !kept.is_empty() {
            ui.label(RichText::new(tf!("Kept for: {}", kept.join(", "))).size(11.5).color(theme::MUTED()));
        }
    });
    ui.data_mut(|d| {
        d.insert_temp(memory.with("flutes"), flutes);
        d.insert_temp(memory.with("on-machine"), on_machine);
    });
}

/// The tool's number.
fn tool_number(ui: &mut Ui, t: &mut Tool) {
    ui.add_space(theme::GAP_GROUP);
    ui.horizontal(|ui| {
        bold(ui, crate::i18n::tr("Tool Number"));
        let mut n = t.number as usize;
        if count_box(ui, &mut n, 50.0) {
            t.number = n as u32;
        }
    });
}

/// The kinds of tool a V-Carve can carve with: not an end mill or a drill.
pub(crate) fn vcarve_can_use(kind: ToolKind) -> bool {
    !matches!(kind, ToolKind::EndMill | ToolKind::Drill)
}

/// The kinds of tool a V-Carve can clear its flat areas with: an end mill, a ball nose or an
/// engraving tool (not a V-bit, not a drill).
pub(crate) fn vcarve_clearing_can_use(kind: ToolKind) -> bool {
    matches!(kind, ToolKind::EndMill | ToolKind::BallNose | ToolKind::Engraving)
}

/// The bit seen from the side, as big as the room allows, with its diameter across the cutting
/// end and the angle of a V or engraving bit.
fn bit_side_view(ui: &mut Ui, t: &Tool, unit: &str) {
    let (area, _) = ui.allocate_exact_size(vec2(96.0, 96.0), Sense::hover());
    let p = ui.painter_at(area);
    p.rect_filled(area, 8.0, theme::CARD());
    let pic = match t.kind {
        ToolKind::EndMill => crate::ui::Pic::BitEndMill,
        ToolKind::BallNose => crate::ui::Pic::BitBallNose,
        ToolKind::VBit => crate::ui::Pic::BitV,
        ToolKind::Engraving => crate::ui::Pic::BitEngraving,
        ToolKind::Drill => crate::ui::Pic::BitDrill,
    };
    let square = egui::Rect::from_min_size(area.min + vec2(18.0, 6.0), vec2(60.0, 60.0));
    crate::ui::draw_pic(&p, square, pic, theme::ACCENT);
    p.text(
        area.center_bottom() - vec2(0.0, 18.0),
        egui::Align2::CENTER_CENTER,
        format!("Ø {} {unit}", toolpath::trim(t.dia)),
        egui::FontId::proportional(11.0),
        theme::TEXT(),
    );
    if matches!(t.kind, ToolKind::VBit | ToolKind::Engraving) {
        p.text(
            area.center_bottom() - vec2(0.0, 6.0),
            egui::Align2::CENTER_CENTER,
            format!("{}°", toolpath::trim(t.angle)),
            egui::FontId::proportional(11.0),
            theme::MUTED(),
        );
    }
}

fn kind_name(k: ToolKind) -> &'static str {
    match k {
        ToolKind::EndMill => crate::i18n::tr("End Mill"),
        ToolKind::BallNose => crate::i18n::tr("Ball Nose"),
        ToolKind::VBit => crate::i18n::tr("V-Bit"),
        ToolKind::Engraving => crate::i18n::tr("Engraving"),
        ToolKind::Drill => crate::i18n::tr("Drill"),
    }
}

fn profile_combo(ui: &mut Ui, value: &mut ProfilePass, salt: &str) {
    let name = |p: ProfilePass| match p {
        ProfilePass::Last => crate::i18n::tr("Last"),
        ProfilePass::First => crate::i18n::tr("First"),
        ProfilePass::None => crate::i18n::tr("No Profile Pass"),
    };
    egui::ComboBox::from_id_salt(salt).selected_text(name(*value)).width(120.0).show_ui(ui, |ui| {
        for p in [ProfilePass::Last, ProfilePass::First, ProfilePass::None] {
            ui.selectable_value(value, p, name(p));
        }
    });
}

fn drill_cards(ui: &mut Ui, op: &mut Op, unit: &str) {
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        crate::ui::icon_caps(ui, Icon::TpDrill, crate::i18n::tr("Drilling"));
        ui.checkbox(&mut op.peck, crate::i18n::tr("Peck: come up to clear the chips"));
        if op.peck {
            ui.label(RichText::new(crate::i18n::tr("Between pecks, back up to")).size(12.0).color(theme::MUTED()));
            if let Some(k) = crate::ui::pills(
                ui,
                &[crate::i18n::tr("the start"), crate::i18n::tr("the last peck")],
                if op.retract_to_start { 0 } else { 1 },
            ) {
                op.retract_to_start = k == 0;
            }
            labelled(ui, crate::i18n::tr("plus a gap of"), theme::LABEL_AUTO, &mut op.retract_gap, theme::FIELD_OPTION, unit);
            note(ui, &tf!("Each peck goes {} {unit} deeper: the tool's pass depth.", toolpath::trim(op.tool.pass_depth)));
        }
        let mut on = op.dwell > 0.0;
        if ui.checkbox(&mut on, crate::i18n::tr("Pause at the bottom of each hole")).changed() {
            op.dwell = if on { 0.5 } else { 0.0 };
        }
        if on {
            labelled(ui, crate::i18n::tr("for"), theme::LABEL_AUTO, &mut op.dwell, theme::FIELD_OPTION, crate::i18n::tr("seconds"));
        }
    });
}

fn engrave_cards(ui: &mut Ui, op: &mut Op, unit: &str) {
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        crate::ui::icon_caps(ui, Icon::TpEngrave, crate::i18n::tr("Engraving"));
        if let Some(k) = crate::ui::pictured_pills(
            ui,
            &[(Some(crate::ui::Pic::Outline), crate::i18n::tr("Outline")), (Some(crate::ui::Pic::Fill), crate::i18n::tr("Fill"))],
            usize::from(op.fill),
        ) {
            op.fill = k == 1;
        }
        if op.fill {
            labelled(ui, crate::i18n::tr("Stepover"), theme::LABEL_AUTO, &mut op.stepover, theme::FIELD_OPTION, unit);
            if let Some(k) = crate::ui::pictured_pills(
                ui,
                &[(Some(crate::ui::Pic::ClearOffset), crate::i18n::tr("Offset")), (Some(crate::ui::Pic::Hatch), crate::i18n::tr("Hatch"))],
                usize::from(op.hatch),
            ) {
                op.hatch = k == 1;
            }
            if op.hatch {
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Rows at"));
                    crate::ui::number(ui, &mut op.raster_angle, 44.0);
                    ui.label("°");
                });
                ui.checkbox(&mut op.cross_hatch, crate::i18n::tr("Cross Hatch"));
            }
        }
    });
}

fn flute_cards(ui: &mut Ui, op: &mut Op) {
    use crate::toolpath::FluteEnds;
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        crate::ui::icon_caps(ui, Icon::TpFlute, crate::i18n::tr("Ramps at"));
        let k = match op.flute_ends {
            FluteEnds::Both => 0,
            FluteEnds::Start => 1,
            FluteEnds::End => 2,
        };
        if let Some(k) = crate::ui::pictured_pills(
            ui,
            &[
                (Some(crate::ui::Pic::FluteBoth), crate::i18n::tr("both ends")),
                (Some(crate::ui::Pic::FluteStart), crate::i18n::tr("the start")),
                (Some(crate::ui::Pic::FluteEnd), crate::i18n::tr("the end")),
            ],
            k,
        ) {
            op.flute_ends = [FluteEnds::Both, FluteEnds::Start, FluteEnds::End][k];
        }
        let mut share = op.flute_ramp as f32;
        ui.label(crate::i18n::tr("Ramp length"));
        ui.spacing_mut().slider_width = 120.0;
        if ui.add(egui::Slider::new(&mut share, 1.0..=100.0).step_by(1.0).custom_formatter(|v, _| format!("{v:.0}%"))).changed() {
            op.flute_ramp = share as f64;
        }
    });
}

/// The web addresses in a text: words starting with http:// or https://, without the punctuation
/// that ends a sentence.
pub(crate) fn web_links(text: &str) -> Vec<String> {
    text.split_whitespace()
        .filter(|w| w.starts_with("http://") || w.starts_with("https://"))
        .map(|w| w.trim_end_matches(['.', ',', ';', ':', ')', '!', '?']).to_string())
        .filter(|w| w.len() > 10)
        .collect()
}

/// The spacing of copies in a grid, the same in Copies in a grid and Copy with variables: the space
/// (or the step) between copies across and up, then, apart, the optional stagger, each row moved
/// across and each column moved up, each field saying what it does.
pub(crate) fn grid_spacing_fields(ui: &mut Ui, use_offset: bool, dx: &mut f64, dy: &mut f64, shift: &mut [f64; 2], unit: &str) {
    ui.label(
        RichText::new(if use_offset { crate::i18n::tr("From one copy to the next") } else { crate::i18n::tr("Space between two copies") })
            .size(12.0)
            .color(theme::MUTED()),
    );
    labelled(ui, crate::i18n::tr("Across (X)"), theme::LABEL_COPY_SHIFT, dx, theme::FIELD_FORM, unit);
    labelled(ui, crate::i18n::tr("Up (Y)"), theme::LABEL_COPY_SHIFT, dy, theme::FIELD_FORM, unit);
    ui.label(RichText::new(crate::i18n::tr("Staggered, if wanted")).size(12.0).color(theme::MUTED()));
    labelled(ui, crate::i18n::tr("Each row, across (X)"), theme::LABEL_COPY_SHIFT, &mut shift[0], theme::FIELD_FORM, unit);
    labelled(ui, crate::i18n::tr("Each column, up (Y)"), theme::LABEL_COPY_SHIFT, &mut shift[1], theme::FIELD_FORM, unit);
}

impl App {
    /// Photo V-carve: placing a picture on the job, and choosing which of those placed is carved.
    fn photo_picture(&mut self, ui: &mut Ui, op: &mut Op) {
        // A picture to carve, placed on the job like one to trace.
        let place = crate::ui::worded_button(
            ui,
            true,
            Icon::ReliefPicture,
            if self.doc.bitmaps.is_empty() { crate::i18n::tr("Place a picture...") } else { crate::i18n::tr("Place another picture...") },
        );
        if place.clicked() {
            if let Some(path) =
                crate::platform::FileDialog::new().add_filter(crate::i18n::tr("Picture"), &crate::importing::PICTURES).pick_file()
            {
                match self.import_bitmap(&path) {
                    Ok(()) => {
                        let kept = op.photo.clone();
                        op.photo = self.photo_source(self.doc.bitmaps.len() - 1).map(|mut p| {
                            if let Some(k) = kept {
                                p.keep_look_of(&k);
                            }
                            p
                        });
                    }
                    Err(e) => self.message = Some(e),
                }
            }
        }
        if self.doc.bitmaps.is_empty() {
            return;
        }
        let chosen = op.photo.as_ref().and_then(|p| self.doc.bitmaps.iter().position(|b| b.file == p.file));
        let shown = chosen.map_or_else(|| crate::i18n::tr("Choose...").to_string(), |i| self.doc.bitmaps[i].name.clone());
        let mut pick = None;
        egui::ComboBox::from_id_salt("photo-picture").selected_text(shown).width(ui.available_width() - 8.0).show_ui(ui, |ui| {
            for (i, b) in self.doc.bitmaps.iter().enumerate() {
                if ui.selectable_label(chosen == Some(i), &b.name).clicked() {
                    pick = Some(i);
                }
            }
        });
        if let Some(i) = pick {
            let kept = op.photo.clone();
            op.photo = self.photo_source(i).map(|mut p| {
                if let Some(k) = kept {
                    p.keep_look_of(&k);
                }
                p
            });
        }
    }

    /// Photo V-carve: which picture, which parts go deep, the lines' direction and spacing.
    fn photo_cards(&mut self, ui: &mut Ui, op: &mut Op, unit: &str) {
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            crate::ui::icon_caps(ui, Icon::TpPhoto, crate::i18n::tr("Picture"));
            let from_model = op.photo.as_ref().is_some_and(|p| p.from_model);
            if from_model || !self.doc.components.is_empty() {
                if let Some(k) = crate::ui::pictured_pills(
                    ui,
                    &[
                        (Some(crate::ui::Pic::SourcePicture), crate::i18n::tr("A picture")),
                        (Some(crate::ui::Pic::SourceModel), crate::i18n::tr("The 3D model")),
                    ],
                    usize::from(from_model),
                ) {
                    let kept = op.photo.take().unwrap_or_default();
                    let mut source = if k == 1 { Some(self.photo_of_model()) } else { self.photo_source(self.pictures.active) };
                    if let Some(p) = &mut source {
                        p.keep_look_of(&kept);
                    }
                    op.photo = source;
                }
            }
            if !op.photo.as_ref().is_some_and(|p| p.from_model) {
                self.photo_picture(ui, op);
            }
            let Some(src) = op.photo.as_mut() else { return };
            let sits = if src.from_model {
                crate::i18n::tr("The whole model seen from above, lit from the top left. Chosen shapes keep the carving inside them.")
                    .to_string()
            } else {
                tf!(
                    "{} × {} {unit}, where the picture sits on the job. Chosen shapes keep the carving inside them.",
                    toolpath::trim((src.size[0] * 10.0).round() / 10.0),
                    toolpath::trim((src.size[1] * 10.0).round() / 10.0)
                )
            };
            ui.label(RichText::new(sits).size(11.5).color(theme::MUTED()));
            if let Some(k) = crate::ui::pictured_pills(
                ui,
                &[
                    (Some(crate::ui::Pic::PhotoLines), crate::i18n::tr("Lines")),
                    (Some(crate::ui::Pic::PhotoSketch), crate::i18n::tr("Pencil drawing")),
                ],
                usize::from(src.sketch),
            ) {
                src.sketch = k == 1;
            }
            if src.sketch {
                crate::ui::explain(
                    ui,
                    crate::ui::Pic::PhotoSketch,
                    crate::i18n::tr(
                        "Like a pencil drawing: the outlines as strokes that start and end fine, and the \
                        shadows hatched. Burin's own extra.",
                    ),
                );
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Fineness of the outlines"));
                    ui.add(egui::Slider::new(&mut src.detail, 0.0..=1.0).fixed_decimals(2));
                });
                ui.checkbox(&mut src.hatching, crate::i18n::tr("Hatch the shadows"));
            }
            if let Some(k) = crate::ui::pictured_pills(
                ui,
                &[
                    (Some(crate::ui::Pic::PhotoDarkDeep), crate::i18n::tr("Dark is deep")),
                    (Some(crate::ui::Pic::PhotoLightDeep), crate::i18n::tr("Light is deep")),
                ],
                usize::from(src.light_deep),
            ) {
                src.light_deep = k == 1;
            }
            crate::ui::explain(
                ui,
                if src.light_deep { crate::ui::Pic::PhotoLightDeep } else { crate::ui::Pic::PhotoDarkDeep },
                if src.light_deep {
                    crate::i18n::tr("The light parts are carved deepest: for a carving filled with light paint, or on dark wood.")
                } else {
                    crate::i18n::tr(
                        "The dark parts are carved deepest, so their grooves are widest: the picture shows in the shadows of the grooves.",
                    )
                },
            );
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Contrast"));
                ui.add(egui::Slider::new(&mut src.contrast, 0.3..=3.0).logarithmic(true).fixed_decimals(2));
            });
        });
        if op.photo.as_ref().is_some_and(|p| p.sketch && !p.hatching) {
            return;
        }
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            crate::ui::icon_caps(ui, Icon::Grid, crate::i18n::tr("Lines"));
            let angles = [0.0, 45.0, 90.0];
            let at = angles.iter().position(|a| (op.raster_angle - a).abs() < crate::geom::NEAR).unwrap_or(3);
            if let Some(k) = crate::ui::pictured_pills(
                ui,
                &[
                    (Some(crate::ui::Pic::LinesAcross), crate::i18n::tr("Level")),
                    (Some(crate::ui::Pic::LinesSlanted), crate::i18n::tr("Slanted")),
                    (Some(crate::ui::Pic::LinesUp), crate::i18n::tr("Upright")),
                ],
                at,
            ) {
                op.raster_angle = angles[k];
            }
            labelled(
                ui,
                crate::i18n::tr("Angle"),
                theme::LABEL_ANGLE_ROWS,
                &mut op.raster_angle,
                theme::FIELD_FORM_WIDER,
                crate::i18n::tr("degrees"),
            );
            let sketch = op.photo.as_ref().is_some_and(|p| p.sketch);
            let spacing = if sketch { crate::sketch::spacing_for } else { crate::photo::spacing_for };
            let auto = spacing(op.cut_depth - op.start_depth, op.tool.angle);
            let mut own = op.stepover > 0.0;
            if ui.checkbox(&mut own, crate::i18n::tr("Choose the spacing")).changed() {
                op.stepover = if own { auto } else { 0.0 };
            }
            if own {
                labelled(ui, crate::i18n::tr("Spacing"), theme::LABEL_ANGLE_ROWS, &mut op.stepover, theme::FIELD_FORM_WIDER, unit);
            } else if sketch {
                ui.label(RichText::new(tf!("A hatching line every {} {unit}.", toolpath::trim(auto))).size(11.5).color(theme::MUTED()));
            } else {
                ui.label(
                    RichText::new(tf!("A line every {} {unit}: the deepest grooves just meet.", toolpath::trim(auto)))
                        .size(11.5)
                        .color(theme::MUTED()),
                );
            }
        });
    }
}

fn thread_cards(ui: &mut Ui, op: &mut Op, unit: &str) {
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        crate::ui::icon_caps(ui, Icon::TpThread, crate::i18n::tr("Thread"));
        if let Some(k) = crate::ui::pictured_pills(
            ui,
            &[(None, crate::i18n::tr("In a hole (nut)")), (None, crate::i18n::tr("Round a post (bolt)"))],
            usize::from(!op.thread_inside),
        ) {
            op.thread_inside = k == 0;
        }
        labelled(ui, crate::i18n::tr("Pitch"), theme::LABEL_ANGLE_ROWS, &mut op.thread_pitch, theme::FIELD_FORM_WIDER, unit);
        let mut depth = crate::toolpath::thread_depth(op);
        if labelled(ui, crate::i18n::tr("Thread depth"), theme::LABEL_ANGLE_ROWS, &mut depth, theme::FIELD_FORM_WIDER, unit) {
            op.thread_depth = depth.max(0.0);
        }
        ui.horizontal(|ui| {
            ui.label(crate::i18n::tr("Passes"));
            count_box(ui, &mut op.thread_passes, 44.0);
        });
        op.thread_passes = op.thread_passes.max(1);
        ui.checkbox(&mut op.thread_left, crate::i18n::tr("Left-hand thread"));
        let wording = crate::i18n::tr(
            "Each circle is the thread's outside diameter. A hole must be drilled to the \
            inside diameter first. The depth above says how long the thread is. Use a thread mill whose pitch \
            matches.",
        );
        ui.label(RichText::new(wording).size(11.5).color(theme::MUTED()));
    });
}

fn texture_cards(ui: &mut Ui, op: &mut Op, unit: &str) {
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        bold(ui, crate::i18n::tr("Texture"));
        labelled_formula(
            ui,
            crate::i18n::tr("Max. Cut"),
            theme::LABEL_TEXTURE_ROWS,
            &mut op.tex_cut[1],
            &mut op.formulas.texture_depth,
            theme::FIELD_FORM_WIDE,
            unit,
        );
        labelled(ui, crate::i18n::tr("Min. Cut"), theme::LABEL_TEXTURE_ROWS, &mut op.tex_cut[0], theme::FIELD_FORM_WIDE, unit);
        labelled_formula(
            ui,
            crate::i18n::tr("Max. Length"),
            theme::LABEL_TEXTURE_ROWS,
            &mut op.tex_length[1],
            &mut op.formulas.texture_length,
            theme::FIELD_FORM_WIDE,
            unit,
        );
        labelled(ui, crate::i18n::tr("Min. Length"), theme::LABEL_TEXTURE_ROWS, &mut op.tex_length[0], theme::FIELD_FORM_WIDE, unit);
        ui.horizontal(|ui| {
            ui.label(crate::i18n::tr("Max Overlap"));
            ui.add(egui::Slider::new(&mut op.tex_variation, 0.0..=0.9).show_value(false));
            ui.label(format!("{:.0} %", op.tex_variation * 100.0));
        });
        labelled_formula(
            ui,
            crate::i18n::tr("Stepover"),
            theme::LABEL_TEXTURE_ROWS,
            &mut op.stepover,
            &mut op.formulas.stepover,
            theme::FIELD_FORM_WIDE,
            unit,
        );
        labelled(
            ui,
            crate::i18n::tr("Angle"),
            theme::LABEL_TEXTURE_ROWS,
            &mut op.raster_angle,
            theme::FIELD_FORM_WIDE,
            crate::i18n::tr("degrees"),
        );
    });
    card(ui, |ui| {
        bold(ui, crate::i18n::tr("Boundary Vector Offset"));
        labelled(ui, "", theme::LABEL_INDENT_4, &mut op.boundary_offset, theme::FIELD_FORM_WIDE, unit);
        note(ui, crate::i18n::tr("With no selection, the texture covers the whole job."));
    });
}

fn moulding_cards(ui: &mut Ui, op: &mut Op, unit: &str) {
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        crate::ui::icon_caps(ui, Icon::TpMoulding, crate::i18n::tr("Drive Rail"));
        ui.checkbox(&mut op.moulding_auto, crate::i18n::tr("Find the profile among the shapes"));
        if op.moulding_auto {
            let wording = crate::i18n::tr(
                "Select the rails and the profile in any order: the profile is the open \
                line, or the smallest shape. The strip each rail carves shows on the drawing. Burin's own extra.",
            );
            note(ui, wording);
        } else {
            let wording = crate::i18n::tr(
                "Select the drive rails for the toolpath followed by the profile you wish \
                to extrude. You may select multiple rails. The last selected vector is the profile.",
            );
            note(ui, wording);
        }
    });
    card(ui, |ui| {
        crate::ui::icon_caps(ui, Icon::Measure, crate::i18n::tr("Toolpath"));
        labelled(ui, crate::i18n::tr("Gap Above Toolpath"), theme::LABEL_GAP_ROWS, &mut op.gap, theme::FIELD_TOOLPATH, unit);
        labelled(ui, crate::i18n::tr("Stepover"), theme::LABEL_GAP_ROWS, &mut op.stepover, theme::FIELD_TOOLPATH, unit);
    });
}

fn model_cards(ui: &mut Ui, op: &mut Op, unit: &str) {
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        bold(ui, crate::i18n::tr("Machining Limit Boundary"));
        ui.radio_value(&mut op.boundary, Boundary::Model, crate::i18n::tr("Model Boundary"));
        ui.radio_value(&mut op.boundary, Boundary::Material, crate::i18n::tr("Material Boundary"));
        ui.radio_value(&mut op.boundary, Boundary::Selected, crate::i18n::tr("Selected Vector(s)"));
        labelled(ui, crate::i18n::tr("Boundary"), theme::LABEL_BOUNDARY, &mut op.boundary_offset, theme::FIELD_FORM_WIDE, unit);
    });
    if op.kind == OpKind::Rough3D {
        card(ui, |ui| {
            bold(ui, crate::i18n::tr("Machining Allowance"));
            crate::ui::allowance_box(ui, &mut op.allowance, &mut op.formulas.allowance, crate::ui::AllowanceOn::Model, unit);
        });
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            bold(ui, crate::i18n::tr("Roughing Strategy"));
            ui.horizontal(|ui| {
                ui.radio_value(&mut op.z_level, true, crate::i18n::tr("Z Level"));
                ui.radio_value(&mut op.z_level, false, crate::i18n::tr("3D Raster"));
            });
            if op.z_level {
                let tooltip = crate::i18n::tr(
                    "Each separate area is roughed down to the bottom before the next, \
                    rather than every area at one level before the next level: far fewer moves across the model when \
                    its areas are apart.",
                );
                ui.checkbox(&mut op.depth_first, crate::i18n::tr("Depth first")).on_hover_text(tooltip);
            }
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Raster"));
                ui.radio_value(&mut op.raster_along_x, true, crate::i18n::tr("Along X"));
                ui.radio_value(&mut op.raster_along_x, false, crate::i18n::tr("Along Y"));
            });
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Profile ..."));
                profile_combo(ui, &mut op.profile_pass, "rough_profile");
            });
        });
    } else {
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            bold(ui, crate::i18n::tr("Area Machine Strategy"));
            ui.horizontal(|ui| {
                ui.radio_value(&mut op.raster, false, crate::i18n::tr("Offset"));
                ui.radio_value(&mut op.raster, true, crate::i18n::tr("Raster"));
            });
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Cut Direction"));
                ui.radio_value(&mut op.climb, true, crate::i18n::tr("Climb"));
                ui.radio_value(&mut op.climb, false, crate::i18n::tr("Conventional"));
            });
            ui.add_enabled_ui(op.raster, |ui| {
                labelled(
                    ui,
                    crate::i18n::tr("Raster"),
                    theme::LABEL_RASTER_ROWS,
                    &mut op.raster_angle,
                    theme::FIELD_FORM_WIDE,
                    crate::i18n::tr("degrees"),
                );
            });
            labelled(ui, crate::i18n::tr("Stepover"), theme::LABEL_RASTER_ROWS, &mut op.stepover, theme::FIELD_FORM_WIDE, unit);
        });
    }
}

/// The picture of each kind of toolpath, in the forms and in the list.
pub(crate) fn op_icon(kind: OpKind) -> Icon {
    match kind {
        OpKind::Profile => Icon::TpProfile,
        OpKind::Pocket => Icon::TpPocket,
        OpKind::Drill => Icon::TpDrill,
        OpKind::Engrave => Icon::TpEngrave,
        OpKind::VCarve => Icon::TpVCarve,
        OpKind::Rough3D => Icon::TpRough,
        OpKind::Finish3D => Icon::TpFinish,
        OpKind::Prism => Icon::TpPrism,
        OpKind::Texture => Icon::TpTexture,
        OpKind::Moulding => Icon::TpMoulding,
        OpKind::Flute => Icon::TpFlute,
        OpKind::Chamfer => Icon::TpChamfer,
        OpKind::Thread => Icon::TpThread,
        OpKind::Photo => Icon::TpPhoto,
    }
}

/// The feed and plunge rates of a tool, per minute or per second as chosen.
pub(crate) fn rate_fields(ui: &mut Ui, tool: &mut crate::toolpath::Tool, unit: &str, label_width: f32, field_width: f32) {
    ui.horizontal(|ui| {
        ui.label(crate::i18n::tr("Rates in"));
        ui.radio_value(&mut tool.per_second, false, format!("{unit}/min"));
        ui.radio_value(&mut tool.per_second, true, format!("{unit}/s"));
    });
    let (k, shown_unit) = if tool.per_second { (60.0, format!("{unit}/s")) } else { (1.0, format!("{unit}/min")) };
    for (name, value) in [(crate::i18n::tr("Feed Rate"), &mut tool.feed), (crate::i18n::tr("Plunge Rate"), &mut tool.plunge)] {
        let mut shown = *value / k;
        if labelled(ui, name, label_width, &mut shown, field_width, &shown_unit) {
            *value = shown * k;
        }
    }
}

impl App {
    /// Where the machine's X0 Y0 is on the job, and the ways of moving it.
    fn zero_card(&mut self, ui: &mut Ui, anchor: Datum, unit: &str) {
        card(ui, |ui| {
            bold(ui, crate::i18n::tr("X/Y Zero"));
            ui.spacing_mut().item_spacing.y = 3.0;
            note(ui, crate::i18n::tr("The machine's X0 Y0, measured from the job's bottom left corner."));
            let mut at = self.doc.job.origin();
            let changed = labelled(ui, crate::i18n::tr("Zero X"), theme::LABEL_TOOL_ROWS, &mut at[0], theme::FIELD_FORM_WIDER, unit)
                | labelled(ui, crate::i18n::tr("Zero Y"), theme::LABEL_TOOL_ROWS, &mut at[1], theme::FIELD_FORM_WIDER, unit);
            if changed {
                self.checkpoint();
                self.doc.job.set_origin(at);
            }
            ui.horizontal(|ui| {
                let spot = self.selected_bbox().map(|(lo, hi)| crate::edit::anchor_point(lo, hi, anchor));
                if ui
                    .add_enabled(spot.is_some(), egui::Button::new(crate::i18n::tr("Zero to Anchor")))
                    .on_hover_text(crate::i18n::tr("Puts the zero on the selection's anchor point"))
                    .clicked()
                {
                    if let Some(spot) = spot {
                        self.checkpoint();
                        self.doc.job.set_origin(spot);
                        self.status = crate::i18n::tr("Moved the X/Y zero to the selection's anchor.").into();
                    }
                }
                if ui.button(crate::i18n::tr("Back to Corner")).clicked() {
                    self.checkpoint();
                    self.doc.job.datum = Datum::BottomLeft;
                    self.doc.job.use_offset = false;
                    self.doc.job.offset = [0.0, 0.0];
                }
            });
        });
    }
}

/// Between a group and the group it's in, in a tool's group: `Roughing/Big` is Big inside Roughing.
pub const GROUP_SEP: char = '/';

/// A group being dragged in the tool list.
#[derive(Clone)]
pub struct GroupDrag(pub String);

/// Every group, with the groups holding them, sorted so each comes before what's inside it.
pub fn group_paths(empty: &[String], tools: &[Tool]) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for g in empty.iter().chain(tools.iter().map(|t| &t.group)).filter(|g| !g.is_empty()) {
        let mut at = 0;
        while let Some(k) = g[at..].find(GROUP_SEP) {
            all.push(g[..at + k].to_string());
            at += k + 1;
        }
        all.push(g.clone());
    }
    all.sort();
    all.dedup();
    all
}

/// Puts `group`, with everything inside it, into `into` (the top when empty). Refused into itself
/// or into a group inside it. Gives the group's new name.
pub fn move_group(groups: &mut Vec<String>, tools: &mut [Tool], group: &str, into: &str) -> Option<String> {
    let inside = |g: &str, of: &str| g == of || g.strip_prefix(of).is_some_and(|rest| rest.starts_with(GROUP_SEP));
    if inside(into, group) {
        return None;
    }
    let leaf = group.rsplit(GROUP_SEP).next().unwrap_or(group);
    let now = if into.is_empty() { leaf.to_string() } else { format!("{into}{GROUP_SEP}{leaf}") };
    if now == group {
        return None;
    }
    let rename = |g: &mut String| {
        if inside(g, group) {
            *g = format!("{now}{}", &g[group.len()..]);
        }
    };
    // Groups that only held others keep existing through what's inside them; empty ones are listed.
    for g in groups.iter_mut() {
        rename(g);
    }
    if !groups.iter().any(|g| inside(g, &now)) {
        groups.push(now.clone());
    }
    for t in tools.iter_mut() {
        rename(&mut t.group);
    }
    groups.sort();
    groups.dedup();
    Some(now)
}

/// Draws the user's groups in the tool list, each holding its own groups and tools.
struct GroupTree<'a> {
    tools: &'a [Tool],
    groups: &'a [String],
    index: &'a mut usize,
    picked: &'a mut Option<String>,
    dropped: &'a mut Option<(usize, String)>,
    moved: &'a mut Option<(String, String)>,
    /// Only the tools with rates of their own for this material, when given.
    material: Option<&'a str>,
}

/// Whether a tool is listed: with a material to keep to, only one with its own rates for it.
fn listed(tool: &Tool, material: Option<&str>) -> bool {
    material.is_none_or(|m| tool.for_materials.iter().any(|r| r.material == m))
}

impl GroupTree<'_> {
    fn show(&mut self, ui: &mut Ui, group: &str) {
        let name = group.rsplit(GROUP_SEP).next().unwrap_or(group);
        let id = ui.make_persistent_id(("tool-group", group));
        let state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true);
        let (_, header, _) = state
            .show_header(ui, |ui| {
                let r = ui.selectable_label(self.picked.as_deref() == Some(group), name).interact(egui::Sense::click_and_drag());
                r.dnd_set_drag_payload(GroupDrag(group.to_string()));
                if r.clicked() {
                    *self.picked = Some(group.to_string());
                }
                if let Some(i) = r.dnd_release_payload::<usize>() {
                    *self.dropped = Some((*i, group.to_string()));
                }
                if let Some(g) = r.dnd_release_payload::<GroupDrag>() {
                    *self.moved = Some((g.0.clone(), group.to_string()));
                }
            })
            .body(|ui| {
                let prefix = format!("{group}{GROUP_SEP}");
                for inner in self.groups.iter().filter(|g| g.strip_prefix(&prefix).is_some_and(|rest| !rest.contains(GROUP_SEP))) {
                    self.show(ui, inner);
                }
                for i in (0..self.tools.len()).filter(|i| self.tools[*i].group == group && listed(&self.tools[*i], self.material)) {
                    let r = ui
                        .selectable_label(*self.index == i && self.picked.is_none(), self.tools[i].name.as_str())
                        .interact(egui::Sense::click_and_drag());
                    // Where the tool sits among the groups.
                    let r = r.on_hover_text(group.replace(GROUP_SEP, " > "));
                    r.dnd_set_drag_payload(i);
                    if r.clicked() {
                        *self.index = i;
                        *self.picked = None;
                    }
                }
            });
        let _ = header;
    }
}
