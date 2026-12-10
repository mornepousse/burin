//! The left panel's tabs and forms, and the right panel's toolpath forms and tool list: the small widgets they share, and the
//! re-exports of what moved to the files next to it.

use crate::app::*;
use crate::geom::{self, BoolOp};
use crate::icons::Icon;
use crate::keys::Action;
use crate::theme;
use crate::ui::{bold, icon_button, icon_button_saying, icon_row, label_widget, wide};
use egui::{vec2, Rect, RichText, Sense, Stroke, StrokeKind, Ui};

pub(crate) use crate::op_cards::op_icon;
#[cfg(test)]
pub(crate) use crate::op_cards::{vcarve_can_use, vcarve_clearing_can_use};
#[cfg(test)]
pub(crate) use crate::tool_list::{group_paths, move_group, web_links};
pub(crate) use crate::xform_copies::grid_spacing_fields;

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
pub(crate) fn copies_round_preview(ui: &mut Ui, count: usize, turned: bool) {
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

impl App {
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
}
