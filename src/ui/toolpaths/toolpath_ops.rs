//! Making toolpaths: starting and editing an operation, calculating (in the background or at once), keeping the results, and the checks on what the machine file may hold.

use crate::cam::toolpath::{self, Move, Op, OpKind};
use crate::project::toolpaths::clearing_ops;
use crate::project::{Doc, Toolpath};
use crate::ui::app::*;
use std::sync::Arc;

impl App {
    pub(crate) fn start_op(&mut self, kind: OpKind) {
        let mut op = self.work.doc.toolpaths.new_op(kind, &self.work.doc.tools, &self.work.doc.job);
        if kind == OpKind::Photo {
            op.photo = self.photo_source(self.drawing.pictures.active);
            // With no picture placed, the 3D model is there to carve.
            if op.photo.is_none() && !self.work.doc.components.is_empty() {
                op.photo = Some(self.photo_of_model());
            }
        }
        self.machining.tp_list.placing_tabs = false;
        self.machining.right = RightMode::Op { op: Box::new(op), editing: None, tab: 0, error: None };
        self.machining.right_open = true;
    }

    pub(crate) fn edit_toolpath(&mut self) {
        let Some(i) = self.work.selection.toolpath else {
            self.work.notices.status = crate::i18n::tr("Select a toolpath to edit.").into();
            return;
        };
        if self.work.doc.toolpaths[i].op.imported {
            self.work.notices.message = Some(
                crate::i18n::tr("This toolpath was read from another program's file: it can't be edited or calculated again here.").into(),
            );
            return;
        }
        if self.work.doc.toolpaths[i].op.merged {
            self.work.notices.message = Some(
                crate::i18n::tr(
                    "A merged toolpath can't be edited or calculated again. Change the toolpaths it was made from and merge them again.",
                )
                .into(),
            );
            return;
        }
        let op = self.work.doc.toolpaths[i].op.clone();
        // Its shapes are selected again, unless it works from the 3D model.
        if !op.kind.uses_model() {
            let mut chosen: Vec<u64> = Vec::new();
            for top in op.source.iter().filter_map(|id| self.work.doc.vectors.top_of(*id)) {
                if !chosen.contains(&top) {
                    chosen.push(top);
                }
            }
            self.work.selection.shapes = chosen;
        }
        self.machining.tp_list.placing_tabs = false;
        self.machining.right = RightMode::Op { op: Box::new(op), editing: Some(i), tab: 0, error: None };
        self.machining.right_open = true;
    }

    /// Calculates at once, for what has more to do right after it.
    pub(crate) fn calculate_op(&mut self) {
        self.start_calculate(false);
    }

    /// The form's Calculate button, with the progress bar when it takes a while.
    pub(crate) fn calculate_from_form(&mut self) {
        self.start_calculate(self.machining.background_recalc);
    }

    fn start_calculate(&mut self, background: bool) {
        if self.machining.recalc.is_some() {
            return;
        }
        self.model3d.refresh_model(&mut self.work);
        let RightMode::Op { op, editing, tab, .. } = &self.machining.right else { return };
        let (mut op, editing, tab) = (op.clone(), *editing, *tab);
        // Shapes chosen by filter are chosen afresh.
        if let Some(filter) = op.selector.clone() {
            self.work.selection.shapes = self.work.doc.vectors.filter_ids(&filter, op.tool.dia, self.work.doc.sight());
        }
        let paths = self.work.doc.vectors.op_paths(&op, &self.work.selection.shapes, self.work.doc.model());
        let model_based = op.kind.uses_model();
        if !paths.is_empty() || editing.is_none() || model_based {
            op.tab_spots = toolpath::carry_tabs(&op.paths, &paths, &op.tab_spots);
            op.paths = paths;
            // Remember which shapes these were, so the path can follow them when they change.
            op.source = if model_based { Vec::new() } else { self.work.doc.vectors.cut_ids(&self.work.selection.shapes) };
        }
        let clear_ops = clearing_ops(&op, self.work.doc.job.thickness);
        let mut main = (*op).clone();
        if !clear_ops.is_empty() && (op.kind == OpKind::Pocket || op.kind.uses_model()) {
            main.rest_only = true;
        }
        let tasks: Vec<crate::ui::toolpaths::recalc::Task> = clear_ops.into_iter().chain(std::iter::once(main)).enumerate().collect();
        self.run_tasks(tasks, crate::ui::toolpaths::recalc::Finish::Calculate { form: op, editing, tab }, background);
    }

    /// Puts newly calculated toolpaths in the list and shows them.
    pub(crate) fn keep_calculated(&mut self, results: Vec<(Op, Arc<Vec<Move>>)>, editing: Option<usize>) {
        self.work.checkpoint();
        let side = self.work.doc.side();
        self.work.selection.toolpath = Some(self.work.doc.toolpaths.keep_calculated(results, editing, side));
        self.machining.right = RightMode::Preview;
        self.layout.view3d = self.machining.auto_open_3d;
        self.work.notices.status = crate::i18n::tr("Ready").into();
    }

    pub(crate) fn recalculate_all(&mut self) {
        self.recalculate(true);
    }

    /// `warn` tells of toolpaths that go through the material; opening a file doesn't need that yet.
    pub(crate) fn recalculate(&mut self, warn: bool) {
        if self.machining.recalc.is_some() {
            return;
        }
        self.machining.stale.all = false;
        self.model3d.refresh_model(&mut self.work);
        let mut tasks = self.work.doc.follow_tasks();
        let (mut unchanged, mut no_shapes) = (0, 0);
        // A toolpath is worked out with its own sheet's material: on a sheet whose material isn't
        // the one showing, it waits until its sheet is shown.
        let own_material: Vec<bool> =
            self.work.doc.toolpaths.iter().map(|t| self.work.doc.sheets().same_material(t.sheet as usize)).collect();
        for (i, tp) in self.work.doc.toolpaths.iter_mut().enumerate() {
            if tasks.iter().any(|(at, _)| *at == i) || !own_material[i] {
                continue;
            }
            // Moves from another program's file stay exactly as they came.
            match &tp.kept_moves {
                Some(kept) => {
                    tp.moves = kept.clone();
                    if tp.op.merged || tp.op.imported {
                        continue;
                    }
                    if tp.op.source.is_empty() {
                        no_shapes += 1;
                    } else {
                        unchanged += 1;
                    }
                }
                // A template's toolpath with no shapes yet waits for them to be chosen.
                None if tp.op.paths.is_empty() && !tp.op.kind.uses_model() && tp.op.kind != OpKind::Photo => no_shapes += 1,
                None => tasks.push((i, tp.op.clone())),
            }
        }
        tasks.sort_by_key(|(at, _)| *at);
        // Nothing made yet: say so in a box.
        if warn && self.work.doc.toolpaths.is_empty() {
            self.work.notices.message = Some(
                crate::i18n::tr("No toolpaths to recalculate.\n\nYou can only recalculate toolpaths which have already been created.")
                    .into(),
            );
            return;
        }
        let queued = tasks.iter().map(|(_, op)| op.name.clone()).collect();
        self.run_tasks(
            tasks,
            crate::ui::toolpaths::recalc::Finish::All { unchanged, no_shapes, warn, queued },
            self.machining.background_recalc,
        );
    }

    pub(super) fn duplicate_toolpath(&mut self) {
        let Some(i) = self.work.selection.toolpath else { return };
        self.work.checkpoint();
        let mut copy = self.work.doc.toolpaths[i].clone();
        copy.op.name += crate::i18n::tr(" copy");
        self.work.doc.toolpaths.insert(i + 1, copy);
        self.work.selection.toolpath = Some(i + 1);
    }

    pub(super) fn delete_toolpath(&mut self) {
        let Some(i) = self.work.selection.toolpath else { return };
        self.work.checkpoint();
        self.work.doc.toolpaths.remove(i);
        self.work.selection.toolpath = (!self.work.doc.toolpaths.is_empty()).then(|| i.min(self.work.doc.toolpaths.len() - 1));
    }

    /// After the material's settings were accepted: whether what they changed affects the toolpaths.
    /// If so asks about working them out again; otherwise only looks at how deep they go.
    pub(crate) fn material_accepted(&mut self, before: &Doc) {
        let sizes = |d: &Doc| (d.job.width, d.job.height, d.job.thickness, d.job.z_on_bed);
        let heights = |d: &Doc| serde_json::to_string(&d.machine).ok();
        let changed = sizes(before) != sizes(&self.work.doc) || heights(before) != heights(&self.work.doc);
        if self.work.doc.toolpaths.is_empty() {
            return;
        }
        if changed {
            self.machining.stale.ask = true;
        } else {
            let all: Vec<usize> = (0..self.work.doc.toolpaths.len()).collect();
            self.warn_if_too_deep(&all);
        }
    }

    /// Why this machine file must not be written: it would cut something other than what's on screen.
    pub(crate) fn output_problem(&mut self, only: Option<usize>) -> Option<String> {
        if self.machining.stale.all {
            return Some(
                crate::i18n::tr("The material's settings have changed since the toolpaths were calculated.\n\nUse Recalculate, then save.")
                    .into(),
            );
        }
        let behind: Vec<usize> = self.work.doc.follow_tasks().into_iter().map(|(i, _)| i).collect();
        let (two, face) = (self.work.doc.job.two_sided, self.work.doc.active_face);
        let chosen = |i: usize, t: &Toolpath| only.map_or(t.visible && (!two || t.face == face), |o| o == i);
        let shapes = self.work.doc.vectors.current_paths();
        let mut old: Vec<&str> = Vec::new();
        for (i, t) in self.work.doc.toolpaths.iter().enumerate().filter(|(i, t)| chosen(*i, t)) {
            let gone = !t.op.source.is_empty() && !t.op.source.iter().any(|id| shapes.contains_key(id));
            if gone || behind.contains(&i) {
                old.push(&t.op.name);
            }
        }
        if !old.is_empty() {
            return Some(tf!(
                "These toolpaths no longer match their shapes, so the file would cut the old ones:\n\n{}\n\nUse Recalculate, or edit them to choose their shapes again, then save.",
                old.join("\n")
            ));
        }
        let empty: Vec<&str> = self
            .work
            .doc
            .toolpaths
            .iter()
            .enumerate()
            .filter(|(i, t)| chosen(*i, t) && t.moves.is_empty())
            .map(|(_, t)| t.op.name.as_str())
            .collect();
        if !empty.is_empty() {
            return Some(tf!("These toolpaths have no moves, so there's nothing to write for them:\n\n{}\n\nUse Recalculate, or edit them to choose their shapes again, then save.", empty.join("\n")));
        }
        let tools: Vec<&toolpath::Tool> =
            self.work.doc.toolpaths.iter().enumerate().filter(|(i, t)| chosen(*i, t)).map(|(_, t)| &t.op.tool).collect();
        self.tool_change_problem(&tools)
    }

    /// When the post processor can't change tool and these need more than one.
    pub(crate) fn tool_change_problem(&self, tools: &[&toolpath::Tool]) -> Option<String> {
        let def = self.machining.posts.def(self.machining.posts.index)?;
        if def.can_change_tool() {
            return None;
        }
        let first = tools.first()?;
        let other = tools.iter().find(|t| !t.same_cutter(first))?;
        Some(tf!(
            "This post processor can't change tool, and these toolpaths use more than one:\n\n{}\n{}\n\nThe machine would cut them all with the first. Untick \"Output all visible toolpaths to one file\" and save each tool's toolpaths separately.",
            first.name, other.name
        ))
    }

    #[cfg(test)]
    pub(crate) fn keep_for_test(&mut self, op: toolpath::Op, moves: Vec<Move>) {
        self.keep_calculated(vec![(op, Arc::new(moves))], None);
    }

    pub(crate) fn gcode_text(&self, only: Option<usize>) -> Option<String> {
        self.gcode_text_named(only, "toolpaths")
    }

    /// The machine file's text. `file_name` is what a post processor file can print in it.
    pub(crate) fn gcode_text_named(&self, only: Option<usize>, file_name: &str) -> Option<String> {
        let chosen: Vec<&Toolpath> = self
            .work
            .doc
            .toolpaths
            .iter()
            .enumerate()
            .filter(|(i, t)| only.map_or(t.visible && self.work.doc.side().has_toolpath(t), |o| o == *i))
            .map(|(_, t)| t)
            .collect();
        // Starting again after a stop: the toolpaths before go, and that one starts from its cut.
        if let Some((from, cut)) = self.machining.resume.from {
            let started = self.work.doc.toolpaths.get(from).map(|t| {
                let mut t = t.clone();
                t.moves = Arc::new(toolpath::moves_from_cut(&t.moves, cut, self.work.doc.machine_on_job(), t.op.tool.metric));
                t.kept_steps = None;
                t
            });
            let mut list: Vec<&Toolpath> = Vec::new();
            for (i, t) in
                self.work.doc.toolpaths.iter().enumerate().filter(|(i, t)| {
                    (only.map_or(t.visible && self.work.doc.side().has_toolpath(t), |o| o == *i) || *i == from) && *i >= from
                })
            {
                if i == from {
                    list.push(started.as_ref()?);
                } else {
                    list.push(t);
                }
            }
            return self.machining.gcode_from(&self.work.doc, &list, file_name);
        }
        self.machining.gcode_from(&self.work.doc, &chosen, file_name)
    }
}
