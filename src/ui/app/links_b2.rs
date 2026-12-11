//! What the rest of the program still asks of `App` about the rules, pictures, guides, measuring and
//! the forms of the drawing, passed on to what does it.

use super::*;

impl App {
    pub(in crate::ui) fn add_constraint(&mut self, kind: crate::project::constraints::Kind, items: Vec<crate::project::Elem>) -> bool {
        self.drawing.rules.add_constraint(&mut self.work, kind, items)
    }

    pub(in crate::ui) fn remove_rule(&mut self, i: usize) {
        self.drawing.rules.remove_rule(&mut self.work, i)
    }

    pub(in crate::ui) fn make_dimension(&mut self, picks: &[crate::project::Elem], mode: crate::project::constraints::DimMode) -> bool {
        self.drawing.rules.make_dimension(&mut self.work, &mut self.drawing.dim, picks, mode)
    }

    #[cfg(test)]
    pub(in crate::ui) fn open_dimension(&mut self, i: usize) {
        self.drawing.dim.open_dimension(&self.work, i)
    }

    pub(in crate::ui) fn set_dimension(&mut self, i: usize, value: f64) -> bool {
        self.drawing.set_dimension(&mut self.work, i, value)
    }

    pub(in crate::ui) fn refresh_dimension_formulas(&mut self, context: &crate::formula::Context) -> Result<usize, String> {
        self.drawing.dim.refresh_dimension_formulas(&mut self.work, &self.drawing.view2d, context)
    }

    #[cfg(test)]
    pub(in crate::ui) fn dim_parts(
        &self,
        c: &crate::project::constraints::Constraint,
    ) -> Option<crate::ui::drawing::constraints::dim_parts::DimParts> {
        self.drawing.view2d.dim_parts(&self.work.doc, c)
    }

    pub(in crate::ui) fn dim_at(&self, at: egui::Pos2) -> Option<usize> {
        self.drawing.rules.dim_at(&self.work.doc, &self.drawing.view2d, at)
    }

    #[cfg(test)]
    pub(in crate::ui) fn set_construction(&mut self, on: bool) {
        self.drawing.rules.set_construction(&mut self.work, on)
    }

    pub(in crate::ui) fn maintain_constraints(&mut self) {
        self.drawing.maintain_constraints(&mut self.work)
    }

    #[cfg(test)]
    pub(in crate::ui) fn rule_chips(&self) -> Vec<(usize, egui::Rect)> {
        self.drawing.view2d.rule_chips(&self.work.doc)
    }

    #[cfg(test)]
    pub(in crate::ui) fn sketch_click(&mut self, f: &XformForm, at: crate::geom::P, reach: f64) {
        self.drawing.rules.sketch_click(&mut self.work, &mut self.drawing.dim, f, at, reach)
    }

    #[cfg(test)]
    pub(in crate::ui) fn pick_for_constraint(&mut self, kind: crate::project::constraints::Kind, at: crate::geom::P, reach: f64) {
        self.drawing.rules.pick_for_constraint(&mut self.work, &mut self.drawing.dim, kind, at, reach)
    }

    pub(in crate::ui) fn definition_text(&self) -> Option<(String, egui::Color32)> {
        self.drawing.rules.definition_text(&self.work.doc)
    }

    pub(in crate::ui) fn rules_window(&mut self, ctx: &egui::Context) {
        self.drawing.rules_window(&mut self.work, &self.layout, ctx)
    }

    pub(in crate::ui) fn import_bitmap(&mut self, file: &std::path::Path) -> Result<(), String> {
        self.drawing.pictures.import_bitmap(&mut self.work, &mut self.layout, file)
    }

    pub(in crate::ui) fn place_bitmap(&mut self, name: String, file: String, img: crate::project::pictures::Image) {
        self.drawing.pictures.place_bitmap(&mut self.work, &mut self.layout, name, file, img)
    }

    pub(in crate::ui) fn add_svg_pictures(&mut self, pictures: &[crate::import::svg::SvgPicture], svg: &std::path::Path) -> usize {
        self.drawing.pictures.add_svg_pictures(&mut self.work, pictures, svg)
    }

    pub(in crate::ui) fn hold_pictures(&self) {
        crate::ui::drawing::bitmap::hold_pictures(&self.work.doc)
    }

    pub(in crate::ui) fn photo_source(&mut self, index: usize) -> Option<crate::cam::photo::PhotoSource> {
        self.drawing.pictures.photo_source(&mut self.work, index)
    }

    pub(in crate::ui) fn photo_of_model(&self) -> crate::cam::photo::PhotoSource {
        crate::ui::drawing::bitmap::photo_of_model(&self.work.doc)
    }

    #[cfg(test)]
    pub(in crate::ui) fn bitmap_image(&mut self, index: usize) -> Option<crate::project::pictures::Image> {
        self.drawing.pictures.bitmap_image(&mut self.work, index)
    }

    pub(in crate::ui) fn start_trace(&mut self) {
        self.drawing.start_trace(&mut self.layout)
    }

    #[cfg(test)]
    pub(in crate::ui) fn refresh_sorting(&mut self, f: &mut crate::ui::drawing::bitmap::TraceForm) {
        self.drawing.pictures.refresh_sorting(&mut self.work, f)
    }

    pub(in crate::ui) fn apply_trace(&mut self, f: &crate::ui::drawing::bitmap::TraceForm) -> usize {
        self.drawing.pictures.apply_trace(&mut self.work, f)
    }

    #[cfg(test)]
    pub(in crate::ui) fn picture_tall(&self, i: usize) -> Option<f64> {
        self.drawing.pictures.picture_tall(&self.work.doc, i)
    }

    pub(in crate::ui) fn delete_picture(&mut self) -> bool {
        crate::ui::drawing::pictures::delete_picture(&mut self.drawing, &mut self.work, &self.layout.shown)
    }

    pub(in crate::ui) fn add_guide(&mut self) {
        crate::ui::drawing::guides::add_guide(&mut self.drawing, &mut self.work, &mut self.layout.shown)
    }

    pub(in crate::ui) fn guide_window(&mut self, ctx: &egui::Context) {
        crate::ui::drawing::guides::guide_window(&mut self.drawing, &mut self.work, &self.layout, ctx)
    }

    pub(in crate::ui) fn line_tool_keys(&mut self, ctx: &egui::Context) -> bool {
        crate::ui::drawing::linetool::line_tool_keys(&mut self.drawing, &mut self.work, &self.layout.shown, ctx)
    }

    #[cfg(test)]
    pub(in crate::ui) fn inspected_piece(&self) -> Option<crate::geom::Piece> {
        self.drawing.measure.inspected_piece(&self.work.doc)
    }

    pub(in crate::ui) fn measure_panel(&mut self, ui: &mut egui::Ui) {
        crate::ui::drawing::measure::panel::measure_panel(&mut self.drawing, &mut self.work, ui)
    }

    pub(in crate::ui) fn finish_pencil(&mut self, alt: bool) {
        self.drawing.finish_pencil(&mut self.work, &self.layout.shown, alt)
    }

    pub(in crate::ui) fn pencil_panel(&mut self, ui: &mut egui::Ui) {
        crate::ui::drawing::pencil::pencil_panel(&mut self.drawing, &mut self.work, ui)
    }

    pub(in crate::ui) fn note_changed_shapes(&mut self) {
        self.machining.note_changed_shapes(&mut self.work, &self.drawing)
    }

    pub(in crate::ui) fn apply_envelope(&mut self, kind: crate::ui::drawing::types::EnvelopeKind) -> bool {
        self.drawing.apply_envelope(&mut self.work, kind)
    }

    pub(in crate::ui) fn move_envelope_corner(&mut self, corner: usize, to: crate::geom::P) {
        self.drawing.move_envelope_corner(&mut self.work, corner, to)
    }

    pub(in crate::ui) fn selected_shape_tool(&self) -> Option<crate::project::DrawKind> {
        crate::ui::drawing::draw_forms::selected_shape_tool(&self.work)
    }

    pub(in crate::ui) fn form_buttons(&mut self, ui: &mut egui::Ui, apply: &str) -> bool {
        crate::ui::drawing::draw_forms::form_buttons(&mut self.drawing, ui, apply)
    }

    pub(in crate::ui) fn open_shape_form(&mut self, editing: Option<usize>) {
        self.drawing.open_shape_form(&self.work, &mut self.layout, editing)
    }

    pub(in crate::ui) fn delete_component(&mut self) {
        self.model3d.delete_component(&mut self.work)
    }

    pub(in crate::ui) fn apply_xform(&mut self) {
        self.drawing.apply_xform(&mut self.work, &mut self.model3d)
    }

    pub(in crate::ui) fn apply_draw(&mut self) {
        self.drawing.apply_draw(&mut self.work, &mut self.shape_windows.codes)
    }
}
