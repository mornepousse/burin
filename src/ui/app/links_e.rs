//! What the rest of the program still asks of `App` about changing shapes, passed on to what does it.

use super::*;
use crate::bezier::{Anchor, Joint};
use crate::codes::Code;
use crate::geom::{BoolOp, FilletKind, Path, P};
use crate::project::shapes::points::Stretch;
use crate::project::{DrawForm, Prim, TurnedBox};
use crate::ui::drawing::dimhandle::Grip;
use crate::ui::drawing::nodes::Become;
use crate::ui::drawing::types::{DimKind, Edge};
use egui::Ui;

impl App {
    pub(in crate::ui) fn select_similar(&mut self, tol: f64) {
        crate::ui::drawing::bulk::select_similar(&mut self.work, tol)
    }

    #[cfg(test)]
    pub(in crate::ui) fn resize_each(
        &mut self,
        d: Option<f64>,
        w: Option<f64>,
        h: Option<f64>,
        anchor: crate::project::Datum,
        in_proportion: bool,
    ) -> usize {
        crate::ui::drawing::bulk::resize_each(&mut self.work, d, w, h, anchor, in_proportion)
    }

    pub(in crate::ui) fn mirror(&mut self, horizontal: bool, edge: Option<Edge>, about_job: bool, copy: bool) {
        crate::ui::drawing::edit::arranging::mirror(&mut self.work, horizontal, edge, about_job, copy)
    }

    #[cfg(test)]
    pub(in crate::ui) fn mirror_in_box(&mut self, b: TurnedBox, horizontal: bool, edge: Option<Edge>, copy: bool) {
        crate::ui::drawing::edit::arranging::mirror_in_box(&mut self.work, b, horizontal, edge, copy)
    }

    pub(in crate::ui) fn turn_selected(&mut self, degrees: f64) {
        crate::ui::drawing::edit::arranging::turn_selected(&mut self.work, degrees)
    }

    #[cfg(test)]
    pub(in crate::ui) fn align_to_last_center(&mut self, x: bool, y: bool) {
        crate::ui::drawing::edit::arranging::align_to_last_center(&mut self.work, x, y)
    }

    pub(in crate::ui) fn align_to_last_center_as(&mut self, x: bool, y: bool, together: bool) {
        crate::ui::drawing::edit::arranging::align_to_last_center_as(&mut self.work, x, y, together)
    }

    #[cfg(test)]
    pub(in crate::ui) fn align_to_last_edge(&mut self, edge: Edge, inside: bool) {
        crate::ui::drawing::edit::arranging::align_to_last_edge(&mut self.work, edge, inside)
    }

    pub(in crate::ui) fn align_to_last_edge_as(&mut self, edge: Edge, inside: bool, together: bool) {
        crate::ui::drawing::edit::arranging::align_to_last_edge_as(&mut self.work, edge, inside, together)
    }

    #[cfg(test)]
    pub(in crate::ui) fn space_selection(&mut self, horizontal: bool) {
        crate::ui::drawing::edit::arranging::space_selection(&mut self.work, horizontal)
    }

    pub(in crate::ui) fn add_dimension(&mut self, a: P, b: P, kind: DimKind, f: &XformForm) {
        crate::ui::drawing::edit::dimensions::add_dimension(&mut self.work, a, b, kind, f)
    }

    pub(in crate::ui) fn fillet_at(&mut self, at: P, reach: f64, radius: f64, kind: FilletKind) -> bool {
        crate::ui::drawing::edit::fillets::fillet_at(&mut self.work, &mut self.drawing.rules, at, reach, radius, kind)
    }

    #[cfg(test)]
    pub(in crate::ui) fn join_counts(&self, tolerance: f64) -> ([usize; 2], [usize; 2]) {
        crate::ui::drawing::edit::joining::join_counts(&self.work, tolerance)
    }

    #[cfg(test)]
    pub(in crate::ui) fn join_with(&mut self, tolerance: f64) {
        crate::ui::drawing::edit::joining::join_with(&mut self.work, &mut self.drawing.rules, tolerance)
    }

    pub(in crate::ui) fn text_to_curves(&mut self) {
        crate::ui::drawing::edit::text_to_curves::text_to_curves(&mut self.work)
    }

    pub(in crate::ui) fn wave_preview_lines(&mut self) -> Vec<Path> {
        self.drawing.wave_preview_lines(&self.work)
    }

    pub(in crate::ui) fn trim_at(&mut self, at: P, reach: f64, delete_whole: bool) -> bool {
        crate::ui::drawing::edit::trimming::trim_at(&mut self.work, &mut self.drawing.rules, at, reach, delete_whole)
    }

    pub(in crate::ui) fn validate(&mut self) {
        self.drawing.validate(&mut self.work)
    }

    #[cfg(test)]
    pub(in crate::ui) fn fix_zero_length(&mut self) {
        self.drawing.fix_zero_length(&mut self.work)
    }

    pub(in crate::ui) fn refillet_at(&mut self, at: P, reach: f64, radius: f64, kind: FilletKind) -> bool {
        crate::ui::drawing::filletmarks::refillet_at(&mut self.work, &mut self.drawing.rules, at, reach, radius, kind)
    }

    pub(in crate::ui) fn add_line_point(&mut self, at: P) {
        self.drawing.add_line_point(at)
    }

    pub(in crate::ui) fn bent_line(&self, points: &[P]) -> Option<Vec<Anchor>> {
        self.drawing.bent_line(points)
    }

    pub(in crate::ui) fn copy_selected(&mut self) {
        self.clipboard.copy_selected(&self.work)
    }

    pub(in crate::ui) fn paste_from(&mut self, text: Option<String>) {
        self.clipboard.paste_from(&mut self.work, &mut self.layout, text)
    }

    pub(in crate::ui) fn paste(&mut self) {
        self.clipboard.paste(&mut self.work)
    }

    pub(in crate::ui) fn boolean_selected(&mut self, op: BoolOp) {
        crate::ui::drawing::selection_edit::combine::boolean_selected(&mut self.work, &mut self.drawing.rules, op)
    }

    pub(in crate::ui) fn group_selected(&mut self) {
        crate::ui::drawing::selection_edit::groups::group_selected(&mut self.work, &mut self.drawing.rules)
    }

    pub(in crate::ui) fn make_piece(&mut self) {
        crate::ui::drawing::selection_edit::groups::make_piece(&mut self.work, &mut self.drawing.rules)
    }

    pub(in crate::ui) fn can_make_piece(&self) -> bool {
        crate::ui::drawing::selection_edit::groups::can_make_piece(&self.work)
    }

    pub(in crate::ui) fn selection_in_piece(&self) -> bool {
        crate::ui::drawing::selection_edit::groups::selection_in_piece(&self.work)
    }

    pub(in crate::ui) fn release_piece(&mut self) {
        crate::ui::drawing::selection_edit::groups::release_piece(&mut self.work)
    }

    pub(in crate::ui) fn select_piece(&mut self) {
        crate::ui::drawing::selection_edit::groups::select_piece(&mut self.work)
    }

    pub(in crate::ui) fn can_ungroup(&self) -> bool {
        crate::ui::drawing::selection_edit::groups::can_ungroup(&self.work)
    }

    pub(in crate::ui) fn ungroup_selected(&mut self) {
        crate::ui::drawing::selection_edit::groups::ungroup_selected(&mut self.work, &mut self.drawing.rules)
    }

    pub(in crate::ui) fn ungroup_with(&mut self, deep: bool, own_layers: bool) {
        crate::ui::drawing::selection_edit::groups::ungroup_with(&mut self.work, &mut self.drawing.rules, deep, own_layers)
    }

    pub(in crate::ui) fn finish_line(&mut self, close: bool) {
        self.drawing.finish_line(&mut self.work, close)
    }

    pub(in crate::ui) fn add_component(&mut self, form: ShapeForm) {
        self.model3d.add_component(&mut self.work, &mut self.layout, form)
    }

    pub(in crate::ui) fn align_selected(&mut self, ax: Option<i32>, ay: Option<i32>) {
        crate::ui::drawing::selection_edit::align_selected(&mut self.work, ax, ay)
    }

    #[cfg(test)]
    pub(in crate::ui) fn offset_selected(&mut self, distance: f64, outward: bool, sharp: bool) {
        crate::ui::drawing::selection_edit::offset_selected(&mut self.work, distance, outward, sharp)
    }

    pub(in crate::ui) fn close_selected(&mut self) {
        crate::ui::drawing::selection_edit::close_selected(&mut self.work)
    }

    pub(in crate::ui) fn turned_box(&self) -> Option<TurnedBox> {
        crate::ui::drawing::turnedbox::turned_box(&self.work)
    }

    #[cfg(test)]
    pub(in crate::ui) fn box_turned(&self) -> Option<TurnedBox> {
        crate::ui::drawing::turnedbox::box_turned(&self.work)
    }

    #[cfg(test)]
    pub(in crate::ui) fn straighten_box(&mut self) {
        crate::ui::drawing::turnedbox::straighten_box(&mut self.work)
    }

    pub(in crate::ui) fn can_combine(&self, op: BoolOp) -> bool {
        crate::ui::drawing::selection_edit::combine::can_combine(&self.work, op)
    }

    #[cfg(test)]
    pub(in crate::ui) fn envelope_check(&self, kind: crate::ui::drawing::types::EnvelopeKind) -> Result<(), String> {
        crate::ui::drawing::distort::envelope_check(&self.work, kind)
    }

    pub(in crate::ui) fn drop_stale_envelope(&mut self) {
        self.drawing.drop_stale_envelope()
    }

    #[cfg(test)]
    pub(in crate::ui) fn bake_envelope(&mut self) {
        self.drawing.bake_envelope()
    }

    pub(in crate::ui) fn paint_nest_parts(&self, painter: &egui::Painter) {
        self.drawing.paint_nest_parts(&self.work, painter)
    }

    pub(in crate::ui) fn ends_to_join(&self) -> Option<[(u64, usize); 2]> {
        self.drawing.ends_to_join(&self.work)
    }

    pub(in crate::ui) fn join_ends(&mut self, how: Joint) {
        self.drawing.join_ends(&mut self.work, how)
    }

    pub(in crate::ui) fn add_node_at(&mut self, at: crate::geom::P, reach: f64) -> bool {
        crate::ui::drawing::nodes::add_node_at(&mut self.work, at, reach)
    }

    pub(in crate::ui) fn delete_picked_nodes(&mut self) {
        crate::ui::drawing::nodes::delete_picked_nodes(&mut self.work)
    }

    pub(in crate::ui) fn pick_nodes_in(&mut self, r: egui::Rect, add: bool) {
        crate::ui::drawing::nodes::pick_nodes_in(&mut self.work, &self.drawing.view2d, r, add)
    }

    pub(in crate::ui) fn nudge_picked_nodes(&mut self, d: crate::geom::P) {
        crate::ui::drawing::nodes::nudge_picked_nodes(&mut self.work, d)
    }

    pub(in crate::ui) fn form_to_nodes(&mut self) -> bool {
        self.drawing.form_to_nodes(&mut self.work)
    }

    pub(in crate::ui) fn nodes_panel(&mut self, ui: &mut egui::Ui) {
        self.drawing.nodes_panel(&mut self.work, &self.shape_windows.curve_fit, ui)
    }

    pub(in crate::ui) fn can_change_part(&self) -> bool {
        self.drawing.can_change_part(&self.work)
    }

    pub(in crate::ui) fn picked_part_lines(&self) -> Vec<Vec<crate::geom::P>> {
        self.drawing.picked_part_lines(&self.work)
    }

    pub(in crate::ui) fn change_parts(&mut self, into: Become) {
        self.drawing.change_parts(&mut self.work, &self.shape_windows.curve_fit, into)
    }

    pub(in crate::ui) fn live_picked_nodes(&self) -> Vec<(u64, usize)> {
        crate::ui::drawing::nodes::picks::live_picked_nodes(&self.work)
    }

    pub(in crate::ui) fn all_pickable(&self) -> bool {
        crate::ui::drawing::nodes::picks::all_pickable(&self.work)
    }

    pub(in crate::ui) fn pickable_points(&self) -> impl Iterator<Item = (u64, usize, crate::geom::P)> + '_ {
        crate::ui::drawing::nodes::picks::pickable_points(&self.work)
    }

    pub(in crate::ui) fn move_picked_nodes(&mut self, d: crate::geom::P) {
        crate::ui::drawing::nodes::picks::move_picked_nodes(&mut self.work, d)
    }

    pub(in crate::ui) fn stretch_under(&self, p: egui::Pos2) -> Option<Stretch> {
        crate::ui::drawing::nodes::stretch::stretch_under(&self.work, &self.drawing.view2d, p)
    }

    pub(in crate::ui) fn drag_stretch(&mut self, s: Stretch, from: &(Prim, Vec<crate::geom::Path>), d: crate::geom::P, bend: bool) {
        s.drag(&mut self.work.doc.vectors, from, d, bend)
    }

    pub(in crate::ui) fn rejoin_all(&mut self, tolerance: f64) {
        crate::ui::drawing::xform_bulk::rejoin_all(&mut self.work, &mut self.drawing.rules, tolerance)
    }

    pub(in crate::ui) fn line_form(&mut self, ui: &mut egui::Ui, f: DrawForm) {
        self.drawing.line_form(&mut self.work, ui, f)
    }

    pub(in crate::ui) fn code_text_fields(&mut self, ui: &mut Ui, code: &mut Code) {
        self.shape_windows.codes.code_text_fields(ui, code)
    }

    pub(in crate::ui) fn code_size_fields(&mut self, ui: &mut Ui, f: &mut DrawForm, unit: &str) {
        crate::ui::drawing::codes::code_size_fields(&self.work, ui, f, unit)
    }

    pub(in crate::ui) fn code_preview(&mut self, ui: &mut Ui, code: &Code) {
        self.shape_windows.codes.code_preview(ui, code)
    }

    pub(in crate::ui) fn corner_handles(&self) -> Vec<egui::Pos2> {
        self.drawing.corner_handles(&self.work)
    }

    pub(in crate::ui) fn drag_corners(
        &mut self,
        response: &egui::Response,
        pointer: Option<egui::Pos2>,
        press: Option<egui::Pos2>,
    ) -> bool {
        self.drawing.drag_corners(&mut self.work, response, pointer, press)
    }

    pub(in crate::ui) fn paint_corner_handles(&self, painter: &egui::Painter) {
        self.drawing.paint_corner_handles(&self.work, painter)
    }

    pub(in crate::ui) fn open_curve_fit(&mut self) {
        self.shape_windows.curve_fit.open_curve_fit(&mut self.layout)
    }

    pub(in crate::ui) fn chosen_curve_text(&self) -> Option<u64> {
        crate::ui::drawing::curvetextform::chosen_curve_text(&self.work)
    }

    pub(in crate::ui) fn curve_text_handle(&self) -> Option<(u64, egui::Pos2)> {
        self.drawing.curve_text_handle(&self.work)
    }

    pub(in crate::ui) fn drag_curve_text(
        &mut self,
        response: &egui::Response,
        pointer: Option<egui::Pos2>,
        press: Option<egui::Pos2>,
    ) -> bool {
        self.drawing.drag_curve_text(&mut self.work, response, pointer, press)
    }

    pub(in crate::ui) fn paint_curve_text_handle(&self, painter: &egui::Painter) {
        self.drawing.paint_curve_text_handle(&self.work, painter)
    }

    pub(in crate::ui) fn follow_curves(&mut self) {
        self.drawing.follow_curves(&mut self.work)
    }

    pub(in crate::ui) fn dimension_handles(&self) -> Vec<(Grip, egui::Pos2)> {
        self.drawing.dimension_handles(&self.work)
    }

    pub(in crate::ui) fn paint_dimension_handles(&self, painter: &egui::Painter) {
        self.drawing.paint_dimension_handles(&self.work, painter)
    }

    pub(in crate::ui) fn import_font(&mut self, path: &std::path::Path) -> Result<(), String> {
        self.drawing.import_font(&mut self.work, path)
    }

    pub(in crate::ui) fn beside_card(&self, ctx: &egui::Context) -> egui::Pos2 {
        self.layout.beside_card(ctx)
    }

    pub(in crate::ui) fn inspector(&mut self, ctx: &egui::Context) {
        self.shape_forms.inspector(&mut self.work, &self.layout, ctx)
    }

    #[cfg(test)]
    pub(in crate::ui) fn move_layer(&mut self, from: usize, to: usize) {
        crate::ui::drawing::layerlist::move_layer(&mut self.work, from, to)
    }

    #[cfg(test)]
    pub(in crate::ui) fn remove_layer(&mut self, gone: usize) {
        crate::ui::drawing::layerlist::remove_layer(&mut self.work, gone)
    }

    #[cfg(test)]
    pub(in crate::ui) fn delete_layers(&mut self, which: &[usize]) {
        crate::ui::drawing::layerlist::delete_layers(&mut self.work, which)
    }

    #[cfg(test)]
    pub(in crate::ui) fn duplicate_layer(&mut self, i: usize) {
        crate::ui::drawing::layerlist::duplicate_layer(&mut self.work, i)
    }

    pub(in crate::ui) fn notice_missing_fonts(&mut self) {
        self.shape_windows.notice_missing_fonts(&self.work)
    }

    pub(in crate::ui) fn ask_for_its_font(&mut self, id: u64) -> bool {
        self.shape_windows.ask_for_its_font(&self.work, id)
    }

    pub(in crate::ui) fn missing_fonts_window(&mut self, ctx: &egui::Context) {
        self.shape_windows.missing_fonts_window(&mut self.work, ctx)
    }

    #[cfg(test)]
    pub(in crate::ui) fn replace_font(&mut self, from: &str, to: &str) {
        crate::ui::drawing::missingfonts::replace_font(&mut self.work, from, to)
    }

    pub(in crate::ui) fn open_plates(&mut self) {
        self.shape_windows.open_plates(&mut self.work)
    }

    pub(in crate::ui) fn check_spelling(&mut self, ui: &mut Ui, text: &mut String) {
        self.shape_windows.spelling.check_spelling(ui, text)
    }

    pub(in crate::ui) fn open_var_copy(&mut self) {
        self.shape_windows.open_var_copy(&mut self.work)
    }
}
