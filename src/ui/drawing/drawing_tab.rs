//! The left panel's drawing and modeling tabs: the sections of buttons that start shapes, edits, transforms and sketches.

use super::canvas::View2dState;
use super::constraints::{relation_icon, RulesState};
use crate::geom::BoolOp;
use crate::project::constraints::RELATIONS;
use crate::project::DrawKind;
use crate::ui::app::*;
use crate::ui::drawing::selection_edit::{combine, groups};
use crate::ui::drawing::{bulk, selection_edit};
use crate::ui::icons::Icon;
use crate::ui::keys::{Action, Keys};
use crate::ui::panels::note;
use crate::ui::{icon_button, icon_button_saying, icon_row, theme};
use egui::{RichText, Sense, Ui};

impl ToolInHand {
    fn transform_section(&mut self, work: &Work, layout: &mut WindowLayout, ui: &mut Ui, some: bool) {
        if layout.section_open(ui, crate::i18n::tr("Move and Size")) {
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
                        self.start_xform(work, layout, kind);
                    }
                }
            });
        }
    }
}

impl View2dState {
    /// The sheets: which one shows, adding and removing them, and sending the chosen shapes to another.
    pub(super) fn sheets_bar(&mut self, work: &mut Work, model3d: &mut Model3d, ui: &mut Ui) {
        let count = work.doc.sheets().count();
        let names: Vec<String> = (0..count).map(|i| work.doc.sheets().name(i)).collect();
        let name = |i: usize| names[i].clone();
        ui.horizontal(|ui| {
            crate::ui::small_caps(ui, crate::i18n::tr("Sheet"));
            let mut showing = work.doc.active_sheet as usize;
            egui::ComboBox::from_id_salt("sheet").selected_text(name(showing)).width(90.0).show_ui(ui, |ui| {
                for i in 0..count {
                    ui.selectable_value(&mut showing, i, name(i));
                }
            });
            if showing != work.doc.active_sheet as usize {
                self.show_sheet(work, model3d, showing);
            }
            if ui.small_button("+").on_hover_text(crate::i18n::tr("Add a sheet of the job's size")).clicked() {
                self.add_sheet(work, model3d);
            }
            if ui
                .add_enabled(count > 1, egui::Button::new("−").small())
                .on_hover_text(crate::i18n::tr("Delete this sheet with its shapes and toolpaths"))
                .clicked()
            {
                self.delete_sheet(work, model3d);
            }
        });
        if count > 1 {
            let wording = crate::i18n::tr(
                "Each sheet has its own material, origin, shapes and toolpaths. The others \
                show greyed beside it: click one to work on it.",
            );
            note(ui, wording);
        }
        if count > 1 && !work.selection.shapes.is_empty() {
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Move selection to"));
                let mut target = work.doc.active_sheet as usize;
                egui::ComboBox::from_id_salt("sheet-move").selected_text(name(target)).width(90.0).show_ui(ui, |ui| {
                    for i in 0..count {
                        ui.selectable_value(&mut target, i, name(i));
                    }
                });
                if target != work.doc.active_sheet as usize {
                    crate::ui::sheets_output::move_selected_to_sheet(work, target);
                }
            });
        }
        ui.separator();
    }
}

impl LeftForm {
    pub(in crate::ui) fn open_shape_form(&mut self, work: &Work, layout: &mut WindowLayout, editing: Option<usize>) {
        let form = match editing.and_then(|i| Some((work.doc.components.get(i)?, i))) {
            Some((c, i)) => ShapeForm::of(c, i),
            None => ShapeForm {
                profile: crate::model3d::relief::Profile::Round,
                height: work.doc.job.thickness() * 0.5,
                base: 0.0,
                combine: crate::model3d::relief::Combine::Add,
                shaping: Default::default(),
                editing: None,
            },
        };
        layout.left_tab = LeftTab::Modeling;
        *self = LeftForm::Shape(form);
    }
}

impl Model3d {
    /// Takes the chosen component away, the Delete key's job in the component list.
    pub(in crate::ui) fn delete_component(&mut self, work: &mut Work) {
        if let Some(i) = work.selection.component.filter(|&i| i < work.doc.components.len()) {
            work.checkpoint();
            work.doc.components.remove(i);
            work.selection.component = None;
            work.model_dirty = true;
            self.view.carve.sim = None;
        }
    }
}

impl App {
    /// The tools, section by section. Their icons go on as many rows as the panel's width asks for:
    /// down to two columns of icons alone.
    pub(crate) fn drawing_tab(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = theme::GAP_TOOLS;
        let some = !self.work.selection.shapes.is_empty();
        let many = self.work.selection.shapes.len() >= 2;
        self.shapes_section(ui);
        self.drawing.in_hand.transform_section(&self.work, &mut self.layout, ui, some);
        self.edit_shapes_section(ui, some, many);
        self.offset_section(ui, some);
        self.sketch_section(ui, some);
    }

    fn shapes_section(&mut self, ui: &mut Ui) {
        if self.layout.section_open(ui, crate::i18n::tr("Shapes")) {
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
                if icon_button(ui, Icon::Pencil, crate::i18n::tr("Pencil: draw by hand"), true, self.drawing.in_hand.tool == Tool2::Pencil)
                    .clicked()
                {
                    self.drawing.in_hand.tool = Tool2::Pencil;
                    self.drawing.in_hand.form = LeftForm::None;
                    self.layout.show_drawing();
                }
                if icon_button(ui, Icon::Text, crate::i18n::tr("Draw text"), true, false).clicked() {
                    self.start_draw(DrawKind::Text);
                }
                if icon_button(ui, Icon::Code, crate::i18n::tr("Draw a QR code or a bar code"), true, false).clicked() {
                    self.start_draw(DrawKind::Code);
                }
                if icon_button(ui, Icon::TextCurve, crate::i18n::tr("Text on a curve"), true, false).clicked() {
                    self.drawing.in_hand.start_xform(&self.work, &mut self.layout, Xform::TextOnCurve);
                }
                if icon_button(ui, Icon::Measure, crate::i18n::tr("Measure distance"), true, self.drawing.in_hand.tool == Tool2::Measure)
                    .clicked()
                {
                    self.drawing.in_hand.tool = Tool2::Measure;
                    self.drawing.in_hand.form = LeftForm::None;
                    self.layout.show_drawing();
                }
                if icon_button(ui, Icon::Dimension, crate::i18n::tr("Dimensions"), true, false).clicked() {
                    self.drawing.in_hand.start_xform(&self.work, &mut self.layout, Xform::Dimension);
                }
            });
        }
    }

    fn edit_shapes_section(&mut self, ui: &mut Ui, some: bool, many: bool) {
        if self.layout.section_open(ui, crate::i18n::tr("Edit Shapes")) {
            icon_row(ui, |ui| {
                self.edit_buttons(ui, some, many);
                let weldable = combine::can_combine(&self.work, BoolOp::Weld);
                if icon_button(ui, Icon::Weld, crate::i18n::tr("Weld shapes"), weldable, false).clicked() {
                    combine::boolean_selected(&mut self.work, &mut self.drawing.rules, BoolOp::Weld);
                }
                if icon_button(ui, Icon::Subtract, crate::i18n::tr("Subtract shapes"), many, false).clicked() {
                    combine::boolean_selected(&mut self.work, &mut self.drawing.rules, BoolOp::Subtract);
                }
                if icon_button(ui, Icon::Intersect, crate::i18n::tr("Keep the overlap"), many, false).clicked() {
                    combine::boolean_selected(&mut self.work, &mut self.drawing.rules, BoolOp::Intersect);
                }
                if icon_button(ui, Icon::Trim, crate::i18n::tr("Trim lines"), true, false).clicked() {
                    self.drawing.in_hand.start_xform(&self.work, &mut self.layout, Xform::Trim);
                }
                if icon_button(ui, Icon::Join, crate::i18n::tr("Join vectors"), true, false).clicked() {
                    self.drawing.in_hand.start_xform(&self.work, &mut self.layout, Xform::Join);
                }
                if icon_button(ui, Icon::Fillet, crate::i18n::tr("Create fillets"), true, false).clicked() {
                    self.drawing.in_hand.start_xform(&self.work, &mut self.layout, Xform::Fillet);
                }
                if icon_button(ui, Icon::Close, crate::i18n::tr("Close open lines"), some, false).clicked() {
                    selection_edit::close_selected(&mut self.work);
                }
                let wording =
                    crate::i18n::tr("Smooth Shapes\nShort straight lines that stand for a curve become true arcs and curves again.");
                if icon_button_saying(ui, Icon::Smooth, crate::i18n::tr("Smooth Shapes"), wording, true, self.shape_windows.curve_fit.open)
                    .clicked()
                {
                    self.shape_windows.curve_fit.open = !self.shape_windows.curve_fit.open;
                }
                if icon_button(ui, Icon::Validate, crate::i18n::tr("Vector validator"), true, false).clicked() {
                    self.drawing.in_hand.start_xform(&self.work, &mut self.layout, Xform::Validate);
                }
                if icon_button(ui, Icon::Similar, crate::i18n::tr("Select similar shapes"), some, false).clicked() {
                    let tol = self.work.doc.job.similar_tolerance();
                    bulk::select_similar(&mut self.work, tol);
                }
                if icon_button(ui, Icon::Bulk, crate::i18n::tr("Modify several shapes"), true, false).clicked() {
                    self.drawing.in_hand.start_xform(&self.work, &mut self.layout, Xform::Bulk);
                }
                if icon_button(ui, Icon::Trace, crate::i18n::tr("Trace bitmap"), true, false).clicked() {
                    self.drawing.in_hand.start_trace(&mut self.layout);
                }
                if icon_button(ui, Icon::TpTexture, crate::i18n::tr("Create vector texture"), true, false).clicked() {
                    self.drawing.in_hand.start_xform(&self.work, &mut self.layout, Xform::WaveTexture);
                }
            });
        }
    }

    fn offset_section(&mut self, ui: &mut Ui, some: bool) {
        if self.layout.section_open(ui, crate::i18n::tr("Offset and Repeat")) {
            icon_row(ui, |ui| {
                if icon_button(ui, Icon::Offset, crate::i18n::tr("Offset"), some, false).clicked() {
                    self.drawing.in_hand.start_xform(&self.work, &mut self.layout, Xform::Offset);
                }
                self.array_buttons(ui, some);
                if icon_button(ui, Icon::Nest, crate::i18n::tr("Nest parts"), some, false).clicked() {
                    self.drawing.in_hand.start_xform(&self.work, &mut self.layout, Xform::Nest);
                }
                if icon_button(ui, Icon::BlockCopy, crate::i18n::tr("Plates from data"), some, false).clicked() {
                    self.shape_windows.open_plates(&mut self.work);
                }
                let box_open = self.shape_windows.box_maker.is_some();
                if icon_button(ui, Icon::BoxMaker, crate::i18n::tr("Box maker: panels jointed with fingers"), true, box_open).clicked() {
                    self.shape_windows.open_box_maker(&self.work.doc);
                }
                let keys_open = self.shape_windows.keys.is_some();
                let tip = crate::i18n::tr("Butterfly keys across the line where two boards meet");
                if icon_button(ui, Icon::ButterflyKey, tip, some, keys_open).clicked() {
                    self.shape_windows.open_keys(&mut self.work);
                }
            });
        }
    }

    fn sketch_section(&mut self, ui: &mut Ui, some: bool) {
        if self.layout.section_open(ui, crate::i18n::tr("Sketch")) {
            icon_row(ui, |ui| {
                if icon_button(ui, Icon::RDimension, crate::i18n::tr("Smart dimension"), true, false).clicked() {
                    self.drawing.start_sketch_tool(&self.work, &mut self.layout, None, true);
                }
                // Every rule in one menu, each with its picture and its name.
                let rules = icon_button(ui, Icon::RCoincident, crate::i18n::tr("Rules"), true, false);
                egui::Popup::menu(&rules).width(230.0).show(|ui| {
                    for kind in RELATIONS.into_iter().chain([crate::project::constraints::Kind::Angle]) {
                        if crate::ui::worded_button(ui, true, relation_icon(kind), kind.name()).clicked() {
                            self.drawing.start_sketch_tool(&self.work, &mut self.layout, Some(kind), false);
                            ui.close();
                        }
                    }
                });
                let all_guides = some && self.work.chosen_vectors().all(|v| v.construction);
                if icon_button(ui, Icon::RConstruction, crate::i18n::tr("Normal / construction"), some, all_guides).clicked() {
                    self.drawing.rules.set_construction(&mut self.work, !all_guides);
                }
                let on = matches!(&self.drawing.in_hand.form, LeftForm::Xform(f) if f.kind == Xform::Constraints);
                if icon_button(ui, Icon::Constraint, crate::i18n::tr("Drawing constraints"), true, on).clicked() {
                    self.drawing.start_constraint_form(&self.work, &mut self.layout);
                }
                let vars_open = self.shape_windows.variables_form.is_some();
                if icon_button(ui, Icon::Variables, crate::i18n::tr("Document Variables..."), true, vars_open).clicked() {
                    self.shape_windows.open_variables(&self.work.doc);
                }
                if !self.work.doc.constraints.is_empty() {
                    // The count opens the list of the rules.
                    if ui
                        .add(
                            egui::Label::new(
                                RichText::new(tn!(self.work.doc.constraints.len(), "{} rule", "{} rules", self.work.doc.constraints.len()))
                                    .color(theme::MUTED())
                                    .underline(),
                            )
                            .sense(Sense::click()),
                        )
                        .on_hover_text(crate::i18n::tr("The list of the rules made: what each ties, their values, and removing them."))
                        .clicked()
                    {
                        self.drawing.rules.open = !self.drawing.rules.open;
                    }
                }
            });
        }
    }

    fn edit_buttons(&mut self, ui: &mut Ui, some: bool, many: bool) {
        let apart = groups::can_ungroup(&self.work);
        let (can_make, in_piece) = (groups::can_make_piece(&self.work), groups::selection_in_piece(&self.work));
        self.select_and_group_buttons(ui, many, apart);
        piece_buttons(&mut self.work, &mut self.drawing.rules, &self.help.keys, ui, some, can_make, in_piece);
    }

    /// The buttons that select, edit points, group and ungroup.
    fn select_and_group_buttons(&mut self, ui: &mut Ui, many: bool, apart: bool) {
        if icon_button(ui, Icon::Select, crate::i18n::tr("Select"), true, self.drawing.in_hand.tool == Tool2::Select).clicked() {
            self.drawing.in_hand.tool = Tool2::Select;
            self.drawing.in_hand.form = LeftForm::None;
        }
        if icon_button(ui, Icon::Nodes, crate::i18n::tr("Edit points"), true, self.drawing.in_hand.tool == Tool2::Nodes).clicked() {
            self.drawing.in_hand.tool = Tool2::Nodes;
            self.drawing.in_hand.form = LeftForm::None;
            self.layout.show_drawing();
        }
        if icon_button_saying(
            ui,
            Icon::Group,
            crate::i18n::tr("Group"),
            &tf!("Group ({})\nHold the selected shapes together. Select two or more.", self.help.keys.text(Action::Group)),
            many,
            false,
        )
        .clicked()
        {
            groups::group_selected(&mut self.work, &mut self.drawing.rules);
        }
        let wording = tf!(
            "Ungroup ({})\nTake the selected groups apart by one level, each shape back on its own \
                layer.\n{}: they stay on the group's layer.",
            self.help.keys.text(Action::Ungroup),
            self.help.keys.text(Action::UngroupStay)
        );
        if icon_button_saying(ui, Icon::Ungroup, crate::i18n::tr("Ungroup"), &wording, apart, false).clicked() {
            groups::ungroup_selected(&mut self.work, &mut self.drawing.rules);
        }
        if icon_button_saying(
            ui,
            Icon::UngroupAll,
            crate::i18n::tr("Ungroup All"),
            &tf!("Ungroup All ({})\nTake the selected groups apart, and the groups inside them.", self.help.keys.text(Action::UngroupAll)),
            apart,
            false,
        )
        .clicked()
        {
            groups::ungroup_with(&mut self.work, &mut self.drawing.rules, true, true);
        }
    }

    fn array_buttons(&mut self, ui: &mut Ui, some: bool) {
        for (icon, tip, kind) in [
            (Icon::BlockCopy, crate::i18n::tr("Array copy"), Xform::BlockCopy),
            (Icon::CircularCopy, crate::i18n::tr("Circular copy"), Xform::CircularCopy),
            (Icon::CopyAlong, crate::i18n::tr("Copy along vectors"), Xform::CopyAlong),
        ] {
            if icon_button(ui, icon, tip, some, false).clicked() {
                self.drawing.in_hand.start_xform(&self.work, &mut self.layout, kind);
            }
        }
        // Copies each worked out with its own values: variables stepped, texts from data.
        if icon_button(ui, Icon::Variables, crate::i18n::tr("Copy with Variables"), some, self.shape_windows.var_copy.is_some()).clicked() {
            self.shape_windows.open_var_copy(&mut self.work);
        }
    }

    pub(crate) fn modeling_tab(&mut self, ui: &mut Ui) {
        let some = !self.work.selection.shapes.is_empty();
        let many = self.work.selection.shapes.len() >= 2;
        let comp = self.work.selection.component.is_some();
        if self.layout.section_open(ui, crate::i18n::tr("3D Shapes")) {
            icon_row(ui, |ui| {
                if icon_button(ui, Icon::Dome, crate::i18n::tr("Create shape from selection"), true, false).clicked() {
                    self.drawing.in_hand.form.open_shape_form(&self.work, &mut self.layout, None);
                }
                if icon_button(ui, Icon::Edit, crate::i18n::tr("Edit shape"), comp, false).clicked() {
                    self.drawing.in_hand.form.open_shape_form(&self.work, &mut self.layout, self.work.selection.component);
                }
                if icon_button(ui, Icon::Duplicate, crate::i18n::tr("Copy shape"), comp, false).clicked() {
                    if let Some(i) = self.work.selection.component {
                        self.model3d.copy_component(&mut self.work, i);
                    }
                }
                if icon_button(ui, Icon::ReliefPicture, crate::i18n::tr("3D relief from picture"), true, false).clicked() {
                    self.drawing.in_hand.form.dialog_relief_picture(&mut self.work, &mut self.layout);
                }
                if icon_button(ui, Icon::ImportModel, crate::i18n::tr("Import 3D model"), true, false).clicked() {
                    self.drawing.in_hand.form.dialog_import_model(&mut self.work, &mut self.layout);
                }
                if icon_button(ui, Icon::ZeroPlane, crate::i18n::tr("Add Zero Plane"), true, false).clicked() {
                    self.model3d.add_zero_plane(&mut self.work);
                }
                if icon_button(ui, Icon::Delete, crate::i18n::tr("Delete shape"), comp, false).clicked() {
                    self.model3d.delete_component(&mut self.work);
                }
            });
            self.shape_tools(ui);
        }
        ui.add_space(theme::GAP_SECTION);
        self.drawing.in_hand.transform_section(&self.work, &mut self.layout, ui, some);
        ui.add_space(theme::GAP_SECTION);
        if self.layout.section_open(ui, crate::i18n::tr("Edit Shapes")) {
            icon_row(ui, |ui| self.edit_buttons(ui, some, many));
        }
        ui.add_space(theme::GAP_SECTION);
        if self.layout.section_open(ui, crate::i18n::tr("Repeat")) {
            icon_row(ui, |ui| self.array_buttons(ui, some));
        }
        ui.add_space(8.0);
        ui.separator();
        self.component_list(ui);
    }
}

/// The buttons that make, select, adjust and release a piece, and delete the selection.
fn piece_buttons(work: &mut Work, rules: &mut RulesState, keys: &Keys, ui: &mut Ui, some: bool, can_make: bool, in_piece: bool) {
    let wording = tf!(
        "Make Piece ({})\nEach shape can still be selected alone, for its toolpaths, but moving \
            one moves them all. A group in the selection comes apart. Select two or more shapes, or a group.",
        keys.text(Action::MakePiece)
    );
    if icon_button_saying(ui, Icon::MakePiece, crate::i18n::tr("Make Piece"), &wording, can_make, false).clicked() {
        crate::ui::drawing::selection_edit::groups::make_piece(work, rules);
    }
    if icon_button_saying(
        ui,
        Icon::SelectPiece,
        crate::i18n::tr("Select Piece"),
        &tf!("Select Piece ({})\nSelect all the shapes of this piece.", keys.text(Action::SelectPiece)),
        in_piece,
        false,
    )
    .clicked()
    {
        crate::ui::drawing::selection_edit::groups::select_piece(work);
    }
    let wording = tf!(
        "Adjust Alone ({})\nWhile this is on, moving or turning a shape of a piece leaves the \
            rest where it is, to adjust its place in the piece. Its size can always be changed alone.",
        keys.text(Action::AdjustPiece)
    );
    if icon_button_saying(
        ui,
        Icon::AdjustPiece,
        crate::i18n::tr("Adjust Alone"),
        &wording,
        in_piece || work.selection.adjust_piece,
        work.selection.adjust_piece,
    )
    .clicked()
    {
        work.selection.adjust_piece = !work.selection.adjust_piece;
    }
    if icon_button_saying(
        ui,
        Icon::ReleasePiece,
        crate::i18n::tr("Release Piece"),
        &tf!("Release Piece ({})\nThe shapes stay as they are, but no longer move together.", keys.text(Action::ReleasePiece)),
        in_piece,
        false,
    )
    .clicked()
    {
        crate::ui::drawing::selection_edit::groups::release_piece(work);
    }
    if icon_button(ui, Icon::Delete, crate::i18n::tr("Delete"), some, false).clicked() {
        work.delete_selected();
    }
}
