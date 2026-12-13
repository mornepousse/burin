//! Toolpath settings kept in a file of their own, to use on other jobs. Burin writes its own format.

use crate::cam::toolpath::Op;
use crate::i18n::tr;
use crate::ui::app::*;
use crate::ui::dialog;
use crate::ui::dialog::FitsTheScreen;
use crate::ui::toolpaths::inlay::InlayForm;
use crate::ui::toolpaths::merge::{MergeChoices, MergeForm};
use crate::ui::toolpaths::toolpath_array::ArrayForm;
use egui::RichText;
use serde::{Deserialize, Serialize};

mod loading;
pub(in crate::ui) mod saving;

/// The ending of a toolpath template file's name, without its dot.
const TEMPLATE_EXTENSION: &str = "burintemplate";

/// The format number written in a template file; a file with a higher one is refused.
const TEMPLATE_VERSION: u32 = 1;

/// One toolpath's settings, and the layers that say which shapes it is for.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Item {
    pub op: Op,
    /// The one layer its shapes were all on.
    pub layer: Option<String>,
    /// The layers its shape filter was choosing from.
    #[serde(default)]
    pub selector_layers: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct TemplateFile {
    pub version: u32,
    pub metric: bool,
    pub toolpaths: Vec<Item>,
}

/// A template needing an answer before its toolpaths are added.
#[derive(Clone, Debug)]
pub(crate) struct Waiting {
    pub items: Vec<Item>,
    pub missing: Vec<String>,
}

/// The windows that work on toolpaths already made: merging, copying, templates.
#[derive(Default)]
pub struct ToolpathToolsState {
    /// The V-carve inlay's window, while open.
    pub inlay: Option<InlayForm>,
    /// The form for merging the visible toolpaths, and what it was last set to.
    pub merge: Option<MergeForm>,
    /// The window copying the visible toolpaths in a grid, while open.
    pub array: Option<ArrayForm>,
    pub merge_choices: MergeChoices,
    /// A template waiting for a decision on the layers it needs.
    pub template_waiting: Option<crate::ui::toolpaths::templates::Waiting>,
    /// A template's toolpaths waiting for the answer: every sheet, or this one.
    pub template_sheets: Option<Vec<crate::ui::toolpaths::templates::Item>>,
}

impl App {
    /// With several sheets: every sheet, or only the one showing.
    fn template_sheets_window(&mut self, ctx: &egui::Context) {
        let Some(items) = self.machining.tp_tools.template_sheets.take() else { return };
        let mut open = true;
        let mut answer = 0;
        dialog::tool_window(ctx, tr("Toolpath Template"), "template-sheets", &mut open).default_width(360.0).show_fitting(ctx, |ui| {
            ui.label(tf!("This job has {} sheets. Put the template's toolpaths on every sheet, each with that sheet's shapes and named after it, or only on this one?", self.work.doc.sheets().count()));
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if crate::ui::primary(ui, tr("Every sheet"), 120.0).clicked() {
                    answer = 1;
                }
                if ui.button(tr("Only this sheet")).clicked() {
                    answer = 2;
                }
            });
        });
        match answer {
            1 => self.add_template_items_everywhere(&items),
            2 => self.machining.add_template_items_here(&mut self.work, items, None),
            _ if open => self.machining.tp_tools.template_sheets = Some(items),
            _ => {}
        }
    }

    pub(crate) fn template_window(&mut self, ctx: &egui::Context) {
        self.template_sheets_window(ctx);
        let Some(waiting) = self.machining.tp_tools.template_waiting.take() else { return };
        let mut open = true;
        let mut answer = 0;
        dialog::tool_window(ctx, tr("Missing Layers"), "template-layers", &mut open).default_width(380.0).show_fitting(ctx, |ui| {
            ui.label(tr("This template has toolpaths for layers that this job doesn't have:"));
            for name in &waiting.missing {
                ui.label(RichText::new(name).strong());
            }
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("Create these layers")).clicked() {
                    answer = 1;
                }
                if ui.button(tr("Remove their toolpaths")).clicked() {
                    answer = 2;
                }
                if ui.button(tr("Load them as they are")).clicked() {
                    answer = 3;
                }
            });
        });
        match answer {
            1 => self.machining.create_template_layers(&mut self.work, waiting),
            2 => self.machining.drop_template_items_without_layers(&mut self.work, waiting),
            3 => self.machining.add_template_items(&mut self.work, waiting.items),
            _ if open => self.machining.tp_tools.template_waiting = Some(waiting),
            _ => {}
        }
    }
}
