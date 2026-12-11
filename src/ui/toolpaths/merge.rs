//! Merging the visible toolpaths into one.

use crate::cam::toolpath::{self, OrderChoices};
use crate::i18n::tr;
use crate::project::Toolpath;
use crate::ui::app::*;
use crate::ui::dialog;
use crate::ui::theme;
use egui::RichText;
use std::sync::Arc;

/// How the cuts are put in order. Kept from one merge to the next.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MergeChoices {
    pub left_to_right: bool,
    pub bottom_to_top: bool,
    pub grid: bool,
    pub shortest: bool,
    pub by_part: bool,
}

impl Default for MergeChoices {
    fn default() -> Self {
        MergeChoices { left_to_right: false, bottom_to_top: false, grid: false, shortest: false, by_part: true }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct MergeForm {
    pub name: String,
    pub problem: Option<String>,
}

impl App {
    pub(crate) fn open_merge_form(&mut self) {
        self.machining.tp_tools.merge = Some(MergeForm { name: self.work.doc.toolpaths.next_merged_name(), problem: None });
    }

    /// Makes the merged toolpath, or says why it can't.
    fn merge_visible(&mut self, name: &str) -> Result<(), String> {
        if self.work.doc.toolpaths.is_empty() {
            return Err(tr("No Toolpaths").into());
        }
        let chosen: Vec<usize> = (0..self.work.doc.toolpaths.len()).filter(|i| self.work.doc.toolpaths[*i].visible).collect();
        if chosen.len() < 2 {
            return Err(tr("Two visible toolpaths at least are needed to merge.").into());
        }
        if let Some(fault) = self.work.doc.machine.height_faults().first() {
            return Err(fault.text().into());
        }
        let first = self.work.doc.toolpaths[chosen[0]].clone();
        let tool = &first.op.tool;
        let same = |t: &toolpath::Tool| t.same_cutter(tool);
        if !chosen.iter().all(|i| same(&self.work.doc.toolpaths[*i].op.tool)) {
            return Err(tr("All the toolpaths to merge must use the same tool. The visible ones don't.").into());
        }
        let empty: Vec<&str> = chosen
            .iter()
            .map(|i| &self.work.doc.toolpaths[*i])
            .filter(|t| toolpath::cuts_of(&t.moves, 0).is_empty())
            .map(|t| t.op.name.as_str())
            .collect();
        if !empty.is_empty() {
            return Err(tf!(
                "These toolpaths have nothing to cut, so they can't be merged:\n\n{}\n\nRecalculate them and try again.",
                empty.join("\n")
            ));
        }
        let moves = self.merged_moves_of(&chosen, tool.metric);
        let source = self.work.doc.toolpaths.merged_sources(&chosen);
        let mut op = first.op;
        op.name = name.trim().to_string();
        if op.name.is_empty() {
            op.name = self.work.doc.toolpaths.next_merged_name();
        }
        op.merged = true;
        op.selector = None;
        op.source = source;
        self.work.checkpoint();
        // They are left showing. Saving all that is visible would then cut everything twice.
        for i in &chosen {
            self.work.doc.toolpaths[*i].visible = false;
        }
        self.add_merged_toolpath(op, moves, chosen.len());
        Ok(())
    }

    /// The cuts of the chosen toolpaths joined in the order the form asks for.
    fn merged_moves_of(&self, chosen: &[usize], metric: bool) -> Arc<Vec<toolpath::Move>> {
        let c = self.machining.tp_tools.merge_choices;
        let choices = OrderChoices {
            selection: false,
            left_to_right: c.left_to_right,
            bottom_to_top: c.bottom_to_top,
            grid: c.grid,
            shortest: c.shortest,
        };
        let lists: Vec<&[toolpath::Move]> = chosen.iter().map(|i| self.work.doc.toolpaths[*i].moves.as_slice()).collect();
        Arc::new(toolpath::merged_moves(&lists, choices, c.by_part, self.work.doc.machine_on_job(), metric))
    }

    /// The merged toolpath joins the list, selected, and the status says how many went in.
    fn add_merged_toolpath(&mut self, op: toolpath::Op, moves: Arc<Vec<toolpath::Move>>, merged: usize) {
        let color = self.work.doc.toolpaths.next_colour();
        self.work.notices.status =
            tf!("{} toolpaths merged into {}. They are now hidden, so the file won't cut them twice.", merged, op.name);
        self.work.doc.toolpaths.push(Toolpath {
            group: None,
            op,
            visible: true,
            color,
            kept_moves: Some(moves.clone()),
            kept_steps: None,
            moves,
            face: self.work.doc.active_face,
            sheet: self.work.doc.active_sheet,
        });
        self.work.selection.toolpath = Some(self.work.doc.toolpaths.len() - 1);
        self.model3d.reset_preview();
    }

    pub(crate) fn merge_window(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.machining.tp_tools.merge.take() else { return };
        let mut open = true;
        let mut merge = false;
        let rates = self.work.doc.toolpaths.merge_rates_differ(self.work.doc.side());
        dialog::tool_window(ctx, tr("Merge Visible Toolpaths"), "merge-toolpaths", &mut open).default_width(380.0).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(tr("Name"));
                ui.add(egui::TextEdit::singleline(&mut form.name).desired_width(280.0));
            });
            ui.add_space(6.0);
            ui.label(RichText::new(tr("Cutting order")).strong());
            let c = &mut self.machining.tp_tools.merge_choices;
            ui.checkbox(&mut c.left_to_right, tr("Left to Right"));
            ui.checkbox(&mut c.bottom_to_top, tr("Bottom to Top"));
            ui.checkbox(&mut c.grid, tr("Grid"));
            ui.checkbox(&mut c.shortest, tr("Shortest Path"));
            let none = !(c.left_to_right || c.bottom_to_top || c.grid || c.shortest);
            ui.add_space(6.0);
            ui.checkbox(&mut c.by_part, tr("Keep each part's cuts together"));
            if none {
                let says = if c.by_part {
                    "With no order ticked, parts follow the order of the toolpaths."
                } else {
                    "With no order ticked, the order with the least travel is used."
                };
                ui.label(RichText::new(tr(says)).color(theme::MUTED()));
            }
            if !c.by_part {
                ui.label(
                    RichText::new(tr("Warning: cuts can change order, within a toolpath and between toolpaths.")).color(theme::WARNING),
                );
            }
            if let Some(first) = &rates {
                ui.label(
                    RichText::new(tf!(
                        "These toolpaths have different feed rates or spindle speeds. The merged toolpath uses those of the first: {}",
                        first
                    ))
                    .color(theme::WARNING),
                );
            }
            if let Some(problem) = &form.problem {
                ui.label(RichText::new(problem).color(theme::ERROR));
            }
            ui.add_space(6.0);
            if ui.button(tr("Merge")).clicked() {
                merge = true;
            }
        });
        if merge {
            match self.merge_visible(&form.name.clone()) {
                Ok(()) => return,
                Err(why) => form.problem = Some(why),
            }
        }
        if open {
            self.machining.tp_tools.merge = Some(form);
        }
    }
}
