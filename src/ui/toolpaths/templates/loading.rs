//! A template file read in: its toolpaths added to the sheets, with the layers they cut.

use super::Item;
use super::TemplateFile;
use super::Waiting;
use super::TEMPLATE_EXTENSION;
use super::TEMPLATE_VERSION;
use crate::cam::toolpath::VectorFilter;
use crate::i18n::tr;
use crate::project::{Layer, Toolpath, Units};
use crate::ui::app::*;
use std::sync::Arc;

impl App {
    pub(crate) fn load_template_dialog(&mut self) {
        let Some(path) = crate::platform::FileDialog::new().add_filter(tr("Toolpath template"), &[TEMPLATE_EXTENSION]).pick_file() else {
            return;
        };
        let read = crate::platform::read_to_string(&path).map_err(|e| e.to_string());
        if let Err(why) = read.and_then(|text| self.load_template(&text)) {
            self.work.notices.message = Some(tf!("Could not read this template:\n\n{}", why));
        }
    }

    /// Reads a template's text. If it wants layers this job lacks, that gets asked about first.
    pub(crate) fn load_template(&mut self, text: &str) -> Result<(), String> {
        let mut template: TemplateFile = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if template.version > TEMPLATE_VERSION {
            return Err(tr("This template was made by a newer version of Burin.").into());
        }
        let metric = self.work.doc.job.units == Units::Mm;
        if template.metric != metric {
            let k = if metric { 25.4 } else { 1.0 / 25.4 };
            for item in &mut template.toolpaths {
                item.op.change_units(k, metric);
            }
        }
        let mut missing: Vec<String> = Vec::new();
        for name in template.toolpaths.iter().flat_map(layers_wanted) {
            if !self.work.doc.layers.iter().any(|l| l.name == *name) && !missing.contains(name) {
                missing.push(name.clone());
            }
        }
        if missing.is_empty() {
            self.add_template_items(template.toolpaths);
        } else {
            self.machining.tp_tools.template_waiting = Some(Waiting { items: template.toolpaths, missing });
        }
        Ok(())
    }

    /// Adds the toolpaths, each with the shapes its layers now hold. None is calculated yet: the user
    /// may still be moving shapes onto those layers. With several sheets, asks first whether they
    /// go on every sheet or only this one.
    pub(super) fn add_template_items(&mut self, items: Vec<Item>) {
        if items.is_empty() {
            self.work.notices.message = Some(tr("No toolpaths were left once those for the missing layers were removed.").into());
            return;
        }
        if self.work.doc.sheets().count() > 1 {
            self.machining.tp_tools.template_sheets = Some(items);
            return;
        }
        self.add_template_items_here(items, None);
    }

    /// The template's toolpaths on every sheet: on each, the same toolpaths with that sheet's shapes,
    /// named after the sheet.
    pub(super) fn add_template_items_everywhere(&mut self, items: Vec<Item>) {
        let shown = self.work.doc.active_sheet as usize;
        let before = self.work.doc.toolpaths.len();
        let undo_from = self.work.undo.len();
        for k in 0..self.work.doc.sheets().count() {
            self.show_sheet(k);
            let prefix = self.work.doc.sheets().name(k);
            self.add_template_items_here(items.clone(), Some(&prefix));
        }
        self.show_sheet(shown);
        // One step of undo for them all: the one made before the first sheet's.
        self.work.undo.truncate(undo_from + 1);
        self.work.notices.status = tn!(
            self.work.doc.toolpaths.len() - before,
            "{} toolpath loaded from the template, on every sheet. Edit it to choose its shapes, or Recalculate.",
            "{} toolpaths loaded from the template, on every sheet. Edit them to choose their shapes, or Recalculate.",
            self.work.doc.toolpaths.len() - before
        );
    }

    pub(super) fn add_template_items_here(&mut self, items: Vec<Item>, prefix: Option<&str>) {
        self.work.checkpoint();
        let count = items.len();
        let lines = self.work.doc.vectors.current_paths();
        for item in items {
            let layer_at = |name: &String| self.work.doc.layers.iter().position(|l| l.name == *name);
            let mut op = item.op;
            if let Some(p) = prefix {
                op.name = format!("{p} - {}", op.name);
            }
            if let Some(i) = item.layer.as_ref().and_then(layer_at) {
                op.selector = Some(VectorFilter {
                    open: true,
                    closed: true,
                    visible_layers: false,
                    layers: vec![i],
                    associate: true,
                    ..Default::default()
                });
            } else if let Some(f) = &mut op.selector {
                if !f.visible_layers {
                    f.layers = item.selector_layers.iter().filter_map(layer_at).collect();
                }
            }
            op.source =
                op.selector.as_ref().map_or(Vec::new(), |f| self.work.doc.vectors.filter_ids(f, op.tool.dia, self.work.doc.sight()));
            op.paths = op.source.iter().filter_map(|id| lines.get(id)).flatten().cloned().collect();
            let color = self.work.doc.toolpaths.next_colour();
            self.work.doc.toolpaths.push(Toolpath {
                group: None,
                op,
                visible: true,
                color,
                moves: Arc::new(Vec::new()),
                kept_moves: None,
                kept_steps: None,
                face: self.work.doc.active_face,
                sheet: self.work.doc.active_sheet,
            });
        }
        self.work.selection.toolpath = Some(self.work.doc.toolpaths.len() - 1);
        self.machining.right_open = true;
        self.machining.right = RightMode::List;
        self.work.notices.status = tn!(
            count,
            "{} toolpath loaded from the template. Edit it to choose its shapes, or Recalculate.",
            "{} toolpaths loaded from the template. Edit them to choose their shapes, or Recalculate.",
            count
        );
    }

    pub(super) fn create_template_layers(&mut self, waiting: Waiting) {
        self.work.checkpoint();
        for name in &waiting.missing {
            self.work.doc.layers.push(Layer::named(name));
        }
        self.add_template_items(waiting.items);
    }

    pub(super) fn drop_template_items_without_layers(&mut self, waiting: Waiting) {
        let items = waiting.items.into_iter().filter(|item| !layers_wanted(item).any(|name| waiting.missing.contains(name))).collect();
        self.add_template_items(items);
    }
}

fn layers_wanted(item: &Item) -> impl Iterator<Item = &String> {
    item.layer.iter().chain(item.selector_layers.iter())
}
