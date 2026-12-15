//! What tests of the drawing call.

use crate::cam::photo::PhotoSource;
use crate::fonts::TextGap;
use crate::geom::BoolOp;
use crate::geom::FilletKind;
use crate::geom::Piece;
use crate::geom::P;
use crate::project::constraints::Constraint;
use crate::project::constraints::DimMode;
use crate::project::constraints::Kind;
use crate::project::pictures::Image;
use crate::project::snap::SnapHit;
use crate::project::Datum;
use crate::project::Elem;
use crate::project::TurnedBox;
use crate::ui::app::*;
use crate::ui::drawing::bitmap::TraceForm;
use crate::ui::drawing::bulk;
use crate::ui::drawing::canvas::handles;
use crate::ui::drawing::constraints::dim_parts::DimParts;
use crate::ui::drawing::constraints::rule_chips;
use crate::ui::drawing::cornerhandle;
use crate::ui::drawing::dimhandle;
use crate::ui::drawing::dimhandle::Grip;
use crate::ui::drawing::distort;
use crate::ui::drawing::edit::arranging;
use crate::ui::drawing::edit::dimensions;
use crate::ui::drawing::edit::fillets;
use crate::ui::drawing::edit::joining;
use crate::ui::drawing::edit::text_to_curves;
use crate::ui::drawing::edit::trimming;
use crate::ui::drawing::filletmarks;
use crate::ui::drawing::missingfonts;
use crate::ui::drawing::nodes::picks;
use crate::ui::drawing::selection_edit;
use crate::ui::drawing::selection_edit::combine;
use crate::ui::drawing::selection_edit::groups;
use crate::ui::drawing::turnedbox;
use crate::ui::drawing::types::EnvelopeKind;
use crate::ui::drawing::types::{DimKind, Edge};
use crate::ui::drawing::xform_bulk;
use egui::Color32;
use egui::Pos2;
use egui::Rect;
use std::path::Path;

impl App {
    pub(in crate::ui) fn start_xform(&mut self, kind: Xform) {
        self.drawing.in_hand.start_xform(&self.work, &mut self.layout, kind);
    }

    pub(in crate::ui) fn start_constraint_form(&mut self) {
        self.drawing.start_constraint_form(&self.work, &mut self.layout);
    }

    pub(in crate::ui) fn open_dimension(&mut self, i: usize) {
        self.drawing.rules.dim.open_dimension(&self.work, i)
    }

    pub(in crate::ui) fn dim_parts(&self, c: &Constraint) -> Option<DimParts> {
        DimParts::of(&self.drawing.view2d.camera, &self.work.doc, c)
    }

    pub(in crate::ui) fn set_construction(&mut self, on: bool) {
        self.drawing.rules.set_construction(&mut self.work, on)
    }

    pub(in crate::ui) fn rule_chips(&self) -> Vec<(usize, Rect)> {
        rule_chips(&self.drawing.view2d.camera, &self.work.doc)
    }

    pub(in crate::ui) fn sketch_click(&mut self, f: &XformForm, at: P, reach: f64) {
        self.drawing.rules.sketch_click(&mut self.work, f, at, reach)
    }

    pub(in crate::ui) fn pick_for_constraint(&mut self, kind: Kind, at: P, reach: f64) {
        self.drawing.rules.pick_for_constraint(&mut self.work, kind, at, reach)
    }

    pub(in crate::ui) fn bitmap_image(&mut self, index: usize) -> Option<Image> {
        self.drawing.pictures.bitmap_image(&mut self.work, index)
    }

    pub(in crate::ui) fn refresh_sorting(&mut self, f: &mut TraceForm) {
        self.drawing.pictures.refresh_sorting(&mut self.work, f)
    }

    pub(in crate::ui) fn picture_tall(&self, i: usize) -> Option<f64> {
        self.drawing.pictures.picture_tall(&self.work.doc, i)
    }

    pub(in crate::ui) fn inspected_piece(&self) -> Option<Piece> {
        self.drawing.measure.inspected_piece(&self.work.doc)
    }

    pub(in crate::ui) fn handle_rects(&self) -> Vec<(Pos2, P)> {
        self.drawing.view2d.camera.handle_rects(handles::handle_box(&self.work))
    }

    pub(in crate::ui) fn rotate_handles(&self) -> Vec<Pos2> {
        self.drawing.view2d.camera.rotate_handles(handles::handle_box(&self.work))
    }

    pub(in crate::ui) fn text_gap_under(&self, p: Pos2) -> Option<(u64, TextGap)> {
        self.drawing.view2d.camera.text_gap_under(&self.work, p)
    }

    pub(in crate::ui) fn fit_view(&mut self, rect: Rect) {
        self.drawing.view2d.camera.fit_view(&self.work.doc, rect);
    }

    pub(in crate::ui) fn zoom_about(&mut self, at: Pos2, factor: f32) {
        self.drawing.view2d.camera.zoom_about(&self.work.doc.job, at, factor);
    }

    pub(in crate::ui) fn guide_at(&self, p: Pos2) -> Option<usize> {
        self.drawing.view2d.guide_at(&self.work.doc, p)
    }

    pub(in crate::ui) fn drag_guide(&mut self, index: usize, p: Option<Pos2>, down: bool, view: Rect) {
        self.drawing.view2d.drag_guide(&mut self.work, index, p, down, view);
    }

    pub(in crate::ui) fn smart_snap(&self, w: P) -> Option<SnapHit> {
        self.drawing.view2d.smart_snap(&self.work, w)
    }

    pub(in crate::ui) fn snapped(&self, w: P) -> P {
        self.drawing.view2d.snapped(&self.work, w)
    }

    pub(in crate::ui) fn line_point(&self, w: P, last: Option<P>) -> (P, Option<f64>) {
        self.drawing.view2d.line_point(&self.work, w, last)
    }

    pub(in crate::ui) fn add_constraint(&mut self, kind: Kind, items: &[Elem]) -> bool {
        self.drawing.rules.add_constraint(&mut self.work, kind, items)
    }

    pub(in crate::ui) fn make_dimension(&mut self, picks: &[Elem], mode: DimMode) -> bool {
        self.drawing.rules.make_dimension(&mut self.work, picks, mode)
    }

    pub(in crate::ui) fn set_edge(&mut self, i: usize, at: usize, edge: crate::project::constraints::Edge) {
        self.drawing.rules.set_edge(&mut self.work, i, at, edge)
    }

    pub(in crate::ui) fn set_dimension(&mut self, i: usize, value: f64) -> bool {
        self.drawing.rules.set_dimension(&mut self.work, i, value)
    }

    pub(in crate::ui) fn maintain_constraints(&mut self) {
        self.drawing.rules.maintain_constraints(&mut self.work, &self.drawing.view2d)
    }

    pub(in crate::ui) fn definition_text(&self) -> Option<(String, Color32)> {
        self.drawing.rules.definition_text(&self.work.doc)
    }

    pub(in crate::ui) fn import_bitmap(&mut self, file: &Path) -> Result<(), String> {
        self.drawing.pictures.import_bitmap(&mut self.work, &mut self.layout, file)
    }

    pub(in crate::ui) fn place_bitmap(&mut self, name: String, file: String, img: Image) {
        self.drawing.pictures.place_bitmap(&mut self.work, &mut self.layout, name, file, img)
    }

    pub(in crate::ui) fn photo_source(&mut self, index: usize) -> Option<PhotoSource> {
        self.drawing.pictures.photo_source(&mut self.work, index)
    }

    pub(in crate::ui) fn apply_trace(&mut self, f: &TraceForm) -> usize {
        self.drawing.pictures.apply_trace(&mut self.work, f)
    }

    pub(in crate::ui) fn add_guide(&mut self) {
        self.drawing.guides.add(&mut self.work, &mut self.drawing.view2d)
    }

    pub(in crate::ui) fn apply_envelope(&mut self, kind: EnvelopeKind) -> bool {
        self.drawing.distort.apply_envelope(&mut self.work, &mut self.drawing.rules, kind, self.drawing.in_hand.form.wants_own_box())
    }

    pub(in crate::ui) fn move_envelope_corner(&mut self, corner: usize, to: P) {
        self.drawing.distort.move_envelope_corner(&mut self.work, corner, to)
    }

    pub(in crate::ui) fn apply_xform(&mut self) {
        self.drawing.apply_xform(&mut self.work, &mut self.model3d)
    }

    pub(in crate::ui) fn apply_draw(&mut self) {
        self.drawing.apply_draw(&mut self.work, &mut self.shape_windows.codes)
    }

    pub(in crate::ui) fn select_similar(&mut self, tol: f64) {
        bulk::select_similar(&mut self.work, tol)
    }

    pub(in crate::ui) fn resize_each(
        &mut self,
        d: Option<f64>,
        w: Option<f64>,
        h: Option<f64>,
        anchor: Datum,
        in_proportion: bool,
    ) -> usize {
        bulk::resize_each(&mut self.work, d, w, h, anchor, in_proportion)
    }

    pub(in crate::ui) fn mirror(&mut self, horizontal: bool, edge: Option<Edge>, about_job: bool, copy: bool) {
        arranging::mirror(&mut self.work, horizontal, edge, about_job, copy)
    }

    pub(in crate::ui) fn mirror_in_box(&mut self, b: TurnedBox, horizontal: bool, edge: Option<Edge>, copy: bool) {
        arranging::mirror_in_box(&mut self.work, b, horizontal, edge, copy)
    }

    pub(in crate::ui) fn turn_selected(&mut self, degrees: f64) {
        arranging::turn_selected(&mut self.work, degrees)
    }

    pub(in crate::ui) fn align_to_last_center(&mut self, x: bool, y: bool) {
        arranging::align_to_last_center(&mut self.work, x, y)
    }

    pub(in crate::ui) fn align_to_last_edge(&mut self, edge: Edge, inside: bool) {
        arranging::align_to_last_edge(&mut self.work, edge, inside)
    }

    pub(in crate::ui) fn align_to_last_edge_as(&mut self, edge: Edge, inside: bool, together: bool) {
        arranging::align_to_last_edge_as(&mut self.work, edge, inside, together)
    }

    pub(in crate::ui) fn space_selection(&mut self, horizontal: bool) {
        arranging::space_selection(&mut self.work, horizontal)
    }

    pub(in crate::ui) fn add_dimension(&mut self, a: P, b: P, kind: DimKind, f: &XformForm) {
        dimensions::add_dimension(&mut self.work, a, b, kind, f)
    }

    pub(in crate::ui) fn fillet_at(&mut self, at: P, reach: f64, radius: f64, kind: FilletKind) -> bool {
        fillets::fillet_at(&mut self.work, &mut self.drawing.rules, at, reach, radius, kind)
    }

    pub(in crate::ui) fn join_counts(&self, tolerance: f64) -> ([usize; 2], [usize; 2]) {
        joining::join_counts(&self.work, tolerance)
    }

    pub(in crate::ui) fn join_with(&mut self, tolerance: f64) {
        joining::join_with(&mut self.work, &mut self.drawing.rules, tolerance)
    }

    pub(in crate::ui) fn text_to_curves(&mut self) {
        text_to_curves::text_to_curves(&mut self.work)
    }

    pub(in crate::ui) fn trim_at(&mut self, at: P, reach: f64, delete_whole: bool) -> bool {
        trimming::trim_at(&mut self.work, &mut self.drawing.rules, at, reach, delete_whole)
    }

    pub(in crate::ui) fn validate(&mut self) {
        self.drawing.check.validate(&mut self.work)
    }

    pub(in crate::ui) fn fix_zero_length(&mut self) {
        self.drawing.check.fix_zero_length(&mut self.work, &mut self.drawing.rules)
    }

    pub(in crate::ui) fn refillet_at(&mut self, at: P, reach: f64, radius: f64, kind: FilletKind) -> bool {
        filletmarks::refillet_at(&mut self.work, &mut self.drawing.rules, at, reach, radius, kind)
    }

    pub(in crate::ui) fn copy_selected(&mut self) {
        self.clipboard.copy_selected(&self.work)
    }

    pub(in crate::ui) fn paste(&mut self) {
        self.clipboard.paste(&mut self.work)
    }

    pub(in crate::ui) fn boolean_selected(&mut self, op: BoolOp) {
        combine::boolean_selected(&mut self.work, &mut self.drawing.rules, op)
    }

    pub(in crate::ui) fn group_selected(&mut self) {
        groups::group_selected(&mut self.work, &mut self.drawing.rules)
    }

    pub(in crate::ui) fn make_piece(&mut self) {
        groups::make_piece(&mut self.work, &mut self.drawing.rules)
    }

    pub(in crate::ui) fn release_piece(&mut self) {
        groups::release_piece(&mut self.work)
    }

    pub(in crate::ui) fn ungroup_selected(&mut self) {
        groups::ungroup_selected(&mut self.work, &mut self.drawing.rules)
    }

    pub(in crate::ui) fn ungroup_with(&mut self, deep: bool, own_layers: bool) {
        groups::ungroup_with(&mut self.work, &mut self.drawing.rules, deep, own_layers)
    }

    pub(in crate::ui) fn align_selected(&mut self, ax: Option<i32>, ay: Option<i32>) {
        selection_edit::align_selected(&mut self.work, ax, ay)
    }

    pub(in crate::ui) fn offset_selected(&mut self, distance: f64, outward: bool, sharp: bool) {
        selection_edit::offset_selected(
            &mut self.work,
            distance,
            if outward { selection_edit::OffsetSides::Outward } else { selection_edit::OffsetSides::Inward },
            sharp,
            false,
        )
    }

    pub(in crate::ui) fn close_selected(&mut self) {
        selection_edit::close_selected(&mut self.work)
    }

    pub(in crate::ui) fn turned_box(&self) -> Option<TurnedBox> {
        turnedbox::turned_box(&self.work)
    }

    pub(in crate::ui) fn box_turned(&self) -> Option<TurnedBox> {
        turnedbox::box_turned(&self.work)
    }

    pub(in crate::ui) fn straighten_box(&mut self) {
        turnedbox::straighten_box(&mut self.work)
    }

    pub(in crate::ui) fn envelope_check(&self, kind: EnvelopeKind) -> Result<(), String> {
        distort::envelope_check(&self.work, kind)
    }

    pub(in crate::ui) fn drop_stale_envelope(&mut self) {
        self.drawing.distort.drop_stale_envelope(&self.drawing.in_hand.form)
    }

    pub(in crate::ui) fn bake_envelope(&mut self) {
        self.drawing.distort.bake_envelope()
    }

    pub(in crate::ui) fn ends_to_join(&self) -> Option<[(u64, usize); 2]> {
        self.drawing.in_hand.tool.ends_to_join(&self.work)
    }

    pub(in crate::ui) fn live_picked_nodes(&self) -> Vec<(u64, usize)> {
        picks::live_picked_nodes(&self.work)
    }

    pub(in crate::ui) fn rejoin_all(&mut self, tolerance: f64) {
        xform_bulk::rejoin_all(&mut self.work, &mut self.drawing.rules, tolerance)
    }

    pub(in crate::ui) fn corner_handles(&self) -> Vec<Pos2> {
        cornerhandle::corner_handles(&self.drawing, &self.work)
    }

    pub(in crate::ui) fn open_curve_fit(&mut self) {
        self.shape_windows.curve_fit.open_curve_fit(&mut self.layout)
    }

    pub(in crate::ui) fn follow_curves(&mut self) {
        self.drawing.view2d.follow_curves(&mut self.work)
    }

    pub(in crate::ui) fn dimension_handles(&self) -> Vec<(Grip, Pos2)> {
        dimhandle::dimension_handles(&self.drawing, &self.work)
    }

    pub(in crate::ui) fn replace_font(&mut self, from: &str, to: &str) {
        missingfonts::replace_font(&mut self.work, from, to)
    }

    pub(in crate::ui) fn open_plates(&mut self) {
        self.shape_windows.open_plates(&mut self.work)
    }

    pub(in crate::ui) fn open_var_copy(&mut self) {
        self.shape_windows.open_var_copy(&mut self.work)
    }
}
