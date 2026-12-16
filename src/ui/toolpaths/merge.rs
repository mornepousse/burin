//! Merging the visible toolpaths into one.

use crate::cam::toolpath::{self, OrderChoices};
use crate::i18n::tr;
use crate::project::{Doc, Toolpath};
use crate::ui::app::*;
use crate::ui::dialog::FitsTheScreen;
use crate::ui::toolpaths::templates::ToolpathToolsState;
use crate::ui::{dialog, theme};
use egui::{RichText, Ui};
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

impl MergeChoices {
    /// Makes the merged toolpath, or says why it can't.
    fn merge_visible(&self, work: &mut Work, model3d: &mut Model3d, name: &str) -> Result<(), String> {
        if work.doc.toolpaths.is_empty() {
            return Err(tr("No Toolpaths").into());
        }
        let chosen: Vec<usize> = (0..work.doc.toolpaths.len()).filter(|i| work.doc.toolpaths[*i].visible).collect();
        if chosen.len() < 2 {
            return Err(tr("Two visible toolpaths at least are needed to merge.").into());
        }
        if let Some(fault) = work.doc.machine.height_faults().first() {
            return Err(fault.text().into());
        }
        let first = work.doc.toolpaths[chosen[0]].clone();
        let tool = &first.op.tool;
        let same = |t: &toolpath::Tool| t.same_cutter(tool);
        if !chosen.iter().all(|i| same(&work.doc.toolpaths[*i].op.tool)) {
            return Err(tr("All the toolpaths to merge must use the same tool. The visible ones don't.").into());
        }
        let empty: Vec<&str> = chosen
            .iter()
            .map(|i| &work.doc.toolpaths[*i])
            .filter(|t| toolpath::cuts_of(t.moves(), 0).is_empty())
            .map(|t| t.op.name.as_str())
            .collect();
        if !empty.is_empty() {
            return Err(tf!(
                "These toolpaths have nothing to cut, so they can't be merged:\n\n{}\n\nRecalculate them and try again.",
                empty.join("\n")
            ));
        }
        let moves = self.merged_moves_of(&work.doc, &chosen, tool.metric);
        let source = work.doc.toolpaths.merged_sources(&chosen);
        let mut op = first.op;
        op.name = name.trim().to_string();
        if op.name.is_empty() {
            op.name = work.doc.toolpaths.next_merged_name();
        }
        op.merged = true;
        op.selector = None;
        op.source = source;
        work.checkpoint();
        // They are left showing. Saving all that is visible would then cut everything twice.
        for i in &chosen {
            work.doc.toolpaths[*i].visible = false;
        }
        add_merged_toolpath(work, model3d, op, moves, chosen.len());
        Ok(())
    }

    /// The cuts of the chosen toolpaths joined in the order the form asks for.
    fn merged_moves_of(&self, doc: &Doc, chosen: &[usize], metric: bool) -> Arc<Vec<toolpath::Move>> {
        let c = self;
        let choices = OrderChoices {
            selection: false,
            left_to_right: c.left_to_right,
            bottom_to_top: c.bottom_to_top,
            grid: c.grid,
            shortest: c.shortest,
        };
        let lists: Vec<&[toolpath::Move]> = chosen.iter().map(|i| doc.toolpaths[*i].moves().as_slice()).collect();
        Arc::new(toolpath::merged_moves(&lists, choices, c.by_part, doc.machine_on_job(), metric))
    }
}

impl ToolpathToolsState {
    pub(crate) fn open_merge_form(&mut self, doc: &Doc) {
        self.merge = Some(MergeForm { name: doc.toolpaths.next_merged_name(), problem: None });
    }

    pub(crate) fn merge_window(&mut self, work: &mut Work, model3d: &mut Model3d, ctx: &egui::Context) {
        let Some(mut form) = self.merge.take() else { return };
        let mut open = true;
        let mut merge = false;
        let rates = work.doc.toolpaths.merge_rates_differ(work.doc.side());
        dialog::tool_window(ctx, tr("Merge Visible Toolpaths"), "merge-toolpaths", &mut open).default_width(380.0).show_fitting(
            ctx,
            |ui| {
                merge_name_row(ui, &mut form.name);
                ui.add_space(6.0);
                merge_order_choices(ui, &mut self.merge_choices);
                merge_warnings(ui, rates.as_deref(), form.problem.as_deref());
                ui.add_space(6.0);
                if crate::ui::main_button(ui, tr("Merge")).clicked() {
                    merge = true;
                }
            },
        );
        if merge {
            match self.merge_choices.merge_visible(work, model3d, &form.name.clone()) {
                Ok(()) => return,
                Err(why) => form.problem = Some(why),
            }
        }
        if open {
            self.merge = Some(form);
        }
    }
}

/// The box for the name of the merged toolpath.
fn merge_name_row(ui: &mut Ui, name: &mut String) {
    ui.horizontal(|ui| {
        ui.label(tr("Name"));
        ui.add(egui::TextEdit::singleline(name).desired_width(280.0));
    });
}

/// The ticks for the cutting order and for keeping each part's cuts together, with what they mean.
fn merge_order_choices(ui: &mut Ui, c: &mut MergeChoices) {
    ui.label(RichText::new(tr("Cutting order")).strong());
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
        ui.label(RichText::new(tr("Warning: cuts can change order, within a toolpath and between toolpaths.")).color(theme::WARNING));
    }
}

/// The feed-rate warning, when the toolpaths differ, and the problem the last try ran into.
fn merge_warnings(ui: &mut Ui, rates: Option<&str>, problem: Option<&str>) {
    if let Some(first) = rates {
        ui.label(
            RichText::new(tf!(
                "These toolpaths have different feed rates or spindle speeds. The merged toolpath uses those of the first: {}",
                first
            ))
            .color(theme::WARNING),
        );
    }
    if let Some(problem) = problem {
        ui.label(RichText::new(problem).color(theme::ERROR));
    }
}

/// The merged toolpath joins the list, selected, and the status says how many went in.
fn add_merged_toolpath(work: &mut Work, model3d: &mut Model3d, op: toolpath::Op, moves: Arc<Vec<toolpath::Move>>, merged: usize) {
    let color = work.doc.toolpaths.next_colour();
    work.notices.status = tf!("{} toolpaths merged into {}. They are now hidden, so the file won't cut them twice.", merged, op.name);
    work.doc.toolpaths.push(Toolpath::new(op, color, work.doc.active_face, work.doc.active_sheet).with_kept_moves(moves));
    work.selection.toolpath = Some(work.doc.toolpaths.len() - 1);
    model3d.view.reset_preview();
}
