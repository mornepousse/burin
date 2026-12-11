//! The windows a toolpath form opens: pass depths, choosing shapes by filter, and the
//! warning before a cut goes through the material.

use crate::cam::toolpath::{self};
use crate::project::Units;
use crate::ui::app::*;
use crate::ui::dialog;
use crate::ui::primary;
use crate::ui::theme;
use egui::RichText;

mod passes_dialog;
mod selector;
#[cfg(test)]
mod tests;

pub(crate) use passes_dialog::PassesDialog;

/// How many too-deep toolpaths the warning names one by one, as a count; the rest are summed up as "and N more".
const TOO_DEEP_NAMED: usize = 12;

impl App {
    pub(crate) fn op_windows(&mut self, ctx: &egui::Context) {
        self.through_window(ctx);
        self.passes_window(ctx);
        self.selector_window(ctx);
    }

    /// Asks before calculating a cut deeper than the material.
    pub(crate) fn confirm_depth_then_calculate(&mut self) {
        let RightMode::Op { op, .. } = &self.right else { return };
        let deepest = toolpath::deepest_cut_in(op, self.doc.job.thickness);
        // With nothing to cut there is only the form's own message to give.
        let has_shapes = op.selector.is_some() || !self.selected.is_empty() || !op.paths.is_empty() || op.kind.uses_model();
        if has_shapes && deepest > self.doc.job.deepest_allowed() + crate::geom::SAME {
            self.tp_list.through_warning = Some(deepest);
        } else {
            self.calculate_from_form();
        }
    }

    /// When a V-Carve with a flat depth and a clearing tool comes with a clearing toolpath that
    /// cuts nothing (the first of `made`), takes that toolpath out and says why:
    /// the depth the carving reached, below its start depth, is compared with the
    /// flat depth. Reached: the flats are all too narrow for the clearing tool. Not reached: the
    /// flat depth is never got to, with both depths, to 3 decimals in millimetres and 4 in inches.
    pub(super) fn empty_flat_clearing(
        &self,
        form: &toolpath::Op,
        made: &mut Vec<(toolpath::Op, std::sync::Arc<Vec<toolpath::Move>>)>,
    ) -> Option<String> {
        if form.kind != toolpath::OpKind::VCarve || form.clearance_tool.is_none() || form.flat_depth <= 0.0 || made.len() < 2 {
            return None;
        }
        let cuts = |moves: &[toolpath::Move]| moves.iter().any(|m| !m.rapid && m.p[2] < -1e-9);
        if cuts(&made[0].1) {
            return None;
        }
        made.remove(0);
        let reached = toolpath::deepest_move(&made[0].1) - form.start_depth;
        let unit = self.doc.job.unit();
        let places = if self.doc.job.units == Units::Mm { 3 } else { 4 };
        let show = |v: f64| format!("{v:.places$} {unit}");
        Some(if form.flat_depth <= reached + crate::geom::SAME {
            tf!("No flat area is wide enough for the clearing tool, so it has nothing to cut. The carving tool reaches the flat depth on its own ({}); try a smaller clearing tool.", show(form.flat_depth))
        } else {
            tf!("The carving never gets down to the flat depth ({}): it goes {} deep at most, so the clearing tool has nothing to cut. Try a smaller flat depth.", show(form.flat_depth), show(reached.max(0.0)))
        })
    }

    /// The toolpaths that would go through the material as it is now.
    fn too_deep_toolpaths(&self, queue: &[usize]) -> Vec<(String, f64)> {
        let (allowed, thickness) = (self.doc.job.deepest_allowed(), self.doc.job.thickness);
        queue
            .iter()
            .filter_map(|i| self.doc.toolpaths.get(*i))
            // What its settings say, or what its moves really do where the depth comes from the shape.
            .map(|t| (t.op.name.clone(), toolpath::deepest_cut_in(&t.op, thickness).max(toolpath::deepest_move(&t.moves))))
            .filter(|(_, d)| *d > allowed + crate::geom::SAME)
            .collect()
    }

    /// Says so when any of these toolpaths goes through the material. Often that is wanted, to be
    /// sure a part comes free, so it only warns: what is under the material has to be able to take it.
    pub(crate) fn warn_if_too_deep(&mut self, queue: &[usize]) {
        let deep = self.too_deep_toolpaths(queue);
        if deep.is_empty() {
            return;
        }
        let (unit, thick, board, allowed) =
            (self.doc.job.unit(), self.doc.job.thickness, self.doc.job.spoil_board, self.doc.job.deepest_allowed());
        let what = if board > 0.0 { crate::i18n::tr("the sacrificial board") } else { crate::i18n::tr("the material") };
        let mut list: Vec<String> = deep
            .iter()
            .take(TOO_DEEP_NAMED)
            .map(|(name, d)| tf!("{name}: cuts to {} {unit}, {} {unit} past {what}", toolpath::trim(*d), toolpath::trim(*d - allowed)))
            .collect();
        if deep.len() > TOO_DEEP_NAMED {
            list.push(tf!("and {} more", deep.len() - TOO_DEEP_NAMED));
        }
        let (heading, sizes, advice) = if board > 0.0 {
            (
                crate::i18n::tr("Tool will cut through the sacrificial board"),
                tf!(
                    "Material: {} {unit} + board: {} {unit} = {} {unit}",
                    toolpath::trim(thick),
                    toolpath::trim(board),
                    toolpath::trim(allowed)
                ),
                crate::i18n::tr("Nothing is left under the tool here: it can damage the machine bed."),
            )
        } else {
            (
                crate::i18n::tr("Tool will cut through the material"),
                tf!("Material thickness: {} {unit}", toolpath::trim(thick)),
                crate::i18n::tr("Check that a sacrificial board is under the material and can take this depth. Without one, the tool can damage the machine bed. If there is one, enter its thickness in the job's settings."),
            )
        };
        self.message = Some(format!("{heading}\n\n{sizes}\n\n{}\n\n{advice}", list.join("\n")));
    }

    fn through_window(&mut self, ctx: &egui::Context) {
        let Some(deepest) = self.tp_list.through_warning else { return };
        let (unit, thick, board, allowed) =
            (self.doc.job.unit(), self.doc.job.thickness, self.doc.job.spoil_board, self.doc.job.deepest_allowed());
        let mut answer = None;
        let title = if board > 0.0 {
            crate::i18n::tr("Tool will cut through the sacrificial board")
        } else {
            crate::i18n::tr("Tool will cut through the material")
        };
        dialog::modal(title).show(ctx, |ui| {
            ui.set_width(330.0);
            let headline = if board > 0.0 { crate::i18n::tr("This toolpath goes deeper than the material and its board.") } else { crate::i18n::tr("This toolpath goes deeper than the material is thick.") };
            ui.label(RichText::new(headline).strong().color(theme::ERROR));
            ui.add_space(6.0);
            ui.label(tf!("Material thickness: {} {unit}", toolpath::trim(thick)));
            if board > 0.0 {
                ui.label(tf!("Sacrificial board: {} {unit}, {} {unit} in all", toolpath::trim(board), toolpath::trim(allowed)));
            }
            ui.label(tf!("Deepest cut: {} {unit}", toolpath::trim(deepest)));
            ui.add_space(6.0);
            ui.label(if board > 0.0 {
                crate::i18n::tr("Nothing is left under the tool here: it can damage the machine bed.")
            } else {
                crate::i18n::tr("Without a sacrificial layer under the material, the tool can damage the machine bed. If there is one, enter its thickness in the job's settings.")
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(crate::i18n::tr("Calculate Anyway")).clicked() {
                    answer = Some(true);
                }
                ui.add_space((ui.available_width() - 74.0).max(0.0));
                if primary(ui, crate::i18n::tr("Cancel"), 74.0).clicked() {
                    answer = Some(false);
                }
            });
        });
        match answer {
            Some(true) => {
                self.tp_list.through_warning = None;
                self.calculate_from_form();
            }
            Some(false) => self.tp_list.through_warning = None,
            None => {}
        }
    }
}
