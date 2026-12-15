//! The windows a toolpath form opens: pass depths, choosing shapes by filter, and the
//! warning before a cut goes through the material.

use crate::cam::toolpath::{self};
use crate::ui::app::*;
use crate::ui::dialog::FitsTheScreen;
use crate::ui::toolpaths::recalc::WorkedOut;
use crate::ui::{dialog, primary, theme};
use egui::RichText;

mod passes_dialog;
mod selector;
#[cfg(test)]
mod tests;

pub(crate) use passes_dialog::PassesDialog;

/// How many too-deep toolpaths the warning names one by one, as a count; the rest are summed up as "and N more".
const TOO_DEEP_NAMED: usize = 12;

impl Machining {
    /// Asks before calculating a cut deeper than the material.
    pub(crate) fn confirm_depth_then_calculate(&mut self, work: &mut Work, model3d: &mut Model3d) -> WorkedOut {
        let RightMode::Op { op, .. } = &self.right else { return WorkedOut::Nothing };
        let deepest = toolpath::deepest_cut_in(op, work.doc.job.thickness());
        // With nothing to cut there is only the form's own message to give.
        let has_shapes = op.selector.is_some() || !work.selection.shapes.is_empty() || !op.paths.is_empty() || op.kind.uses_model();
        if has_shapes && deepest > work.doc.job.deepest_allowed() + crate::geom::SAME {
            self.tp_list.through_warning = Some(deepest);
            WorkedOut::Nothing
        } else {
            self.calculate_from_form(work, model3d)
        }
    }

    fn through_window(&mut self, work: &mut Work, model3d: &mut Model3d, ctx: &egui::Context) -> WorkedOut {
        let Some(deepest) = self.tp_list.through_warning else { return WorkedOut::Nothing };
        let (unit, thick, board, allowed) =
            (work.doc.job.unit(), work.doc.job.thickness(), work.doc.job.spoil_board(), work.doc.job.deepest_allowed());
        let mut answer = None;
        let title = if board > 0.0 {
            crate::i18n::tr("Tool will cut through the sacrificial board")
        } else {
            crate::i18n::tr("Tool will cut through the material")
        };
        dialog::modal(title).show_fitting(ctx, |ui| {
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
                return self.calculate_from_form(work, model3d);
            }
            Some(false) => self.tp_list.through_warning = None,
            None => {}
        }
        WorkedOut::Nothing
    }
}

impl App {
    pub(crate) fn op_windows(&mut self, ctx: &egui::Context) {
        let made = self.machining.through_window(&mut self.work, &mut self.model3d, ctx);
        self.show_worked_out(made);
        self.machining.passes_window(&self.work.doc, ctx);
        self.machining.selector_window(&mut self.work, ctx);
    }
}

/// Says so when any of these toolpaths goes through the material. Often that is wanted, to be
/// sure a part comes free, so it only warns: what is under the material has to be able to take it.
pub(crate) fn warn_if_too_deep(work: &mut Work, queue: &[usize]) {
    let deep = work.doc.toolpaths.too_deep(queue, &work.doc.job);
    if deep.is_empty() {
        return;
    }
    let (unit, thick, board, allowed) =
        (work.doc.job.unit(), work.doc.job.thickness(), work.doc.job.spoil_board(), work.doc.job.deepest_allowed());
    let past = if board > 0.0 { crate::i18n::tr("past the sacrificial board") } else { crate::i18n::tr("past the material") };
    let mut list: Vec<String> = deep
        .iter()
        .take(TOO_DEEP_NAMED)
        .map(|(name, d)| tf!("{name}: cuts to {} {unit}, {} {unit} {past}", toolpath::trim(*d), toolpath::trim(*d - allowed)))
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
    work.notices.message = Some(format!("{heading}\n\n{sizes}\n\n{}\n\n{advice}", list.join("\n")));
}
