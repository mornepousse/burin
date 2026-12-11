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
    /// The first free name, stopping at 99.
    fn next_merged_name(&self) -> String {
        let named = |n: u32| tf!("Merged Toolpath {}", n);
        (1..100).map(named).find(|name| !self.doc.toolpaths.iter().any(|t| t.op.name == *name)).unwrap_or_else(|| named(99))
    }

    pub(crate) fn open_merge_form(&mut self) {
        self.tp_tools.merge = Some(MergeForm { name: self.next_merged_name(), problem: None });
    }

    /// The toolpaths that would be merged have different rates: only the first's are kept.
    fn merge_rates_differ(&self) -> Option<String> {
        let mut seen = self.doc.toolpaths.iter().filter(|t| t.visible && self.doc.toolpath_on_side(t)).map(|t| &t.op.tool);
        let first = seen.next()?;
        seen.any(|t| t.feed != first.feed || t.plunge != first.plunge || t.rpm != first.rpm).then(|| first.name.clone())
    }

    /// Makes the merged toolpath, or says why it can't.
    fn merge_visible(&mut self, name: &str) -> Result<(), String> {
        if self.doc.toolpaths.is_empty() {
            return Err(tr("No Toolpaths").into());
        }
        let chosen: Vec<usize> = (0..self.doc.toolpaths.len()).filter(|i| self.doc.toolpaths[*i].visible).collect();
        if chosen.len() < 2 {
            return Err(tr("Two visible toolpaths at least are needed to merge.").into());
        }
        if let Some(fault) = self.doc.machine.height_faults().first() {
            return Err(fault.text().into());
        }
        let first = self.doc.toolpaths[chosen[0]].clone();
        let tool = &first.op.tool;
        let same = |t: &toolpath::Tool| t.same_cutter(tool);
        if !chosen.iter().all(|i| same(&self.doc.toolpaths[*i].op.tool)) {
            return Err(tr("All the toolpaths to merge must use the same tool. The visible ones don't.").into());
        }
        let empty: Vec<&str> = chosen
            .iter()
            .map(|i| &self.doc.toolpaths[*i])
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
        let source = self.merged_sources(&chosen);
        let mut op = first.op;
        op.name = name.trim().to_string();
        if op.name.is_empty() {
            op.name = self.next_merged_name();
        }
        op.merged = true;
        op.selector = None;
        op.source = source;
        self.checkpoint();
        // They are left showing. Saving all that is visible would then cut everything twice.
        for i in &chosen {
            self.doc.toolpaths[*i].visible = false;
        }
        self.add_merged_toolpath(op, moves, chosen.len());
        Ok(())
    }

    /// The cuts of the chosen toolpaths joined in the order the form asks for.
    fn merged_moves_of(&self, chosen: &[usize], metric: bool) -> Arc<Vec<toolpath::Move>> {
        let c = self.tp_tools.merge_choices;
        let choices = OrderChoices {
            selection: false,
            left_to_right: c.left_to_right,
            bottom_to_top: c.bottom_to_top,
            grid: c.grid,
            shortest: c.shortest,
        };
        let lists: Vec<&[toolpath::Move]> = chosen.iter().map(|i| self.doc.toolpaths[*i].moves.as_slice()).collect();
        Arc::new(toolpath::merged_moves(&lists, choices, c.by_part, self.doc.machine_on_job(), metric))
    }

    /// The shapes the chosen toolpaths were made from, each once.
    fn merged_sources(&self, chosen: &[usize]) -> Vec<u64> {
        let mut source: Vec<u64> = Vec::new();
        for id in chosen.iter().flat_map(|i| self.doc.toolpaths[*i].op.source.iter().copied()) {
            if !source.contains(&id) {
                source.push(id);
            }
        }
        source
    }

    /// The merged toolpath joins the list, selected, and the status says how many went in.
    fn add_merged_toolpath(&mut self, op: toolpath::Op, moves: Arc<Vec<toolpath::Move>>, merged: usize) {
        let color = TOOLPATH_COLOURS[self.doc.toolpaths.len() % TOOLPATH_COLOURS.len()];
        self.status = tf!("{} toolpaths merged into {}. They are now hidden, so the file won't cut them twice.", merged, op.name);
        self.doc.toolpaths.push(Toolpath {
            group: None,
            op,
            visible: true,
            color,
            kept_moves: Some(moves.clone()),
            kept_steps: None,
            moves,
            face: self.doc.active_face,
            sheet: self.doc.active_sheet,
        });
        self.selected_tp = Some(self.doc.toolpaths.len() - 1);
        self.reset_preview();
    }

    pub(crate) fn merge_window(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.tp_tools.merge.take() else { return };
        let mut open = true;
        let mut merge = false;
        let rates = self.merge_rates_differ();
        dialog::tool_window(ctx, tr("Merge Visible Toolpaths"), "merge-toolpaths", &mut open).default_width(380.0).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(tr("Name"));
                ui.add(egui::TextEdit::singleline(&mut form.name).desired_width(280.0));
            });
            ui.add_space(6.0);
            ui.label(RichText::new(tr("Cutting order")).strong());
            let c = &mut self.tp_tools.merge_choices;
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
            self.tp_tools.merge = Some(form);
        }
    }
}
