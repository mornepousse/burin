//! Toolpaths written as a template file.

use super::Item;
use super::TemplateFile;
use super::TEMPLATE_EXTENSION;
use super::TEMPLATE_VERSION;
use crate::i18n::tr;
use crate::project::{Toolpath, Units};
use crate::ui::app::*;

impl App {
    /// What a toolpath leaves in a template: no shapes and no moves.
    fn template_item(&self, tp: &Toolpath) -> Item {
        let mut op = tp.op.clone();
        let name_of = |i: usize| self.work.doc.layers.get(i).map(|l| l.name.clone());
        let selector_layers: Vec<String> = op
            .selector
            .as_ref()
            .filter(|f| !f.visible_layers)
            .map_or(Vec::new(), |f| f.layers.iter().filter_map(|i| name_of(*i)).collect());
        // With no filter, the layer its shapes are on says which shapes it is for.
        let mut on: Vec<usize> = self.work.doc.vectors.iter().filter(|v| op.source.contains(&v.id)).map(|v| v.layer).collect();
        on.dedup();
        on.sort_unstable();
        on.dedup();
        let layer = match (op.selector.is_none(), on.as_slice()) {
            (true, [one]) => name_of(*one),
            _ => None,
        };
        op.paths.clear();
        op.source.clear();
        Item { op, layer, selector_layers }
    }

    /// The template for the selected toolpath, or for all that are visible. Merged toolpaths have no
    /// settings that could make them again.
    pub(crate) fn template_of(&self, only_selected: bool) -> Result<TemplateFile, String> {
        let chosen: Vec<&Toolpath> = self
            .work
            .doc
            .toolpaths
            .iter()
            .enumerate()
            .filter(|(i, t)| if only_selected { self.work.selection.toolpath == Some(*i) } else { t.visible })
            .map(|(_, t)| t)
            .collect();
        if only_selected && chosen.iter().any(|t| t.op.merged) {
            return Err(tr("A merged toolpath can't be saved as a template: its settings can't make it again.").into());
        }
        let toolpaths: Vec<Item> = chosen.into_iter().filter(|t| !t.op.merged).map(|t| self.template_item(t)).collect();
        if toolpaths.is_empty() {
            return Err(tr("No Toolpaths").into());
        }
        Ok(TemplateFile { version: TEMPLATE_VERSION, metric: self.work.doc.job.units == Units::Mm, toolpaths })
    }

    pub(crate) fn save_template_dialog(&mut self, only_selected: bool) {
        let template = match self.template_of(only_selected) {
            Ok(t) => t,
            Err(why) => {
                self.work.notices.message = Some(why);
                return;
            }
        };
        // Named after the toolpath, or after the job, beside the job's file.
        let named = if only_selected {
            self.work.selection.toolpath.and_then(|i| self.work.doc.toolpaths.get(i)).map(|t| t.op.name.clone())
        } else {
            self.work.path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().to_string())
        };
        let name = format!("{}.{TEMPLATE_EXTENSION}", crate::ui::pieces::file_stem_of(named.as_deref().unwrap_or("")));
        let mut dialog = crate::platform::FileDialog::new().add_filter(tr("Toolpath template"), &[TEMPLATE_EXTENSION]).set_file_name(name);
        if let Some(folder) = self.work.path.as_ref().and_then(|p| p.parent()) {
            dialog = dialog.set_directory(folder);
        }
        let Some(path) = dialog.save_file() else { return };
        let path = crate::ui::pieces::with_extension(path, TEMPLATE_EXTENSION);
        let written = serde_json::to_string_pretty(&template)
            .map_err(|e| e.to_string())
            .and_then(|text| crate::platform::write(&path, text).map_err(|e| e.to_string()));
        match written {
            Ok(()) => {
                self.work.notices.status = tn!(
                    template.toolpaths.len(),
                    "{} toolpath saved as a template.",
                    "{} toolpaths saved as a template.",
                    template.toolpaths.len()
                )
            }
            Err(e) => self.work.notices.message = Some(tf!("Could not write {}: {e}", path.display())),
        }
    }
}
