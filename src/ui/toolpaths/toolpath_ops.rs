//! Making toolpaths: starting and editing an operation, calculating (in the background or at once), keeping the results, and the checks on what the machine file may hold.

use crate::cam::toolpath::{self, Move, Op, OpKind};
use crate::project::toolpaths::clearing_ops;
use crate::project::{Doc, Toolpath};
use crate::ui::app::*;
use crate::ui::drawing::bitmap;
use crate::ui::drawing::bitmap::PicturesState;
use crate::ui::toolpaths::opdialogs::warn_if_too_deep;
use crate::ui::toolpaths::recalc::{Finish, StaleState, Task, WorkedOut};
use std::sync::Arc;

impl Machining {
    /// The form's Calculate button, with the progress bar when it takes a while.
    pub(in crate::ui) fn calculate_from_form(&mut self, work: &mut Work, model3d: &mut Model3d) -> WorkedOut {
        self.start_calculate(work, model3d, self.background_recalc)
    }

    fn start_calculate(&mut self, work: &mut Work, model3d: &mut Model3d, background: bool) -> WorkedOut {
        if self.recalc.is_some() {
            return WorkedOut::Nothing;
        }
        model3d.refresh_model(work);
        let RightMode::Op { op, editing, tab, .. } = &self.right else { return WorkedOut::Nothing };
        let (mut op, editing, tab) = (op.clone(), *editing, *tab);
        // Shapes chosen by filter are chosen afresh.
        if let Some(filter) = op.selector.clone() {
            work.selection.shapes = work.doc.vectors.filter_ids(&filter, op.tool.dia, work.doc.sight());
        }
        let paths = work.doc.vectors.op_paths(&op, &work.selection.shapes, work.doc.model());
        let model_based = op.kind.uses_model();
        if !paths.is_empty() || editing.is_none() || model_based {
            op.tab_spots = toolpath::carry_tabs(&op.paths, &paths, &op.tab_spots);
            op.paths = paths;
            // Remember which shapes these were, so the path can follow them when they change.
            op.source = if model_based { Vec::new() } else { work.doc.vectors.cut_ids(&work.selection.shapes) };
        }
        let clear_ops = clearing_ops(&op, work.doc.job.thickness());
        let mut main = (*op).clone();
        if !clear_ops.is_empty() && (op.kind == OpKind::Pocket || op.kind.uses_model()) {
            main.rest_only = true;
        }
        let tasks: Vec<Task> = clear_ops.into_iter().chain(std::iter::once(main)).enumerate().collect();
        self.run_tasks(work, model3d, tasks, Finish::Calculate { form: op, editing, tab }, background)
    }

    pub(crate) fn recalculate_all(&mut self, work: &mut Work, model3d: &mut Model3d) {
        self.recalculate(work, model3d, true);
    }

    /// `warn` tells of toolpaths that go through the material; opening a file doesn't need that yet.
    pub(crate) fn recalculate(&mut self, work: &mut Work, model3d: &mut Model3d, warn: bool) {
        if self.recalc.is_some() {
            return;
        }
        self.stale.all = false;
        model3d.refresh_model(work);
        let mut tasks = work.doc.follow_tasks();
        let (mut unchanged, mut no_shapes) = (0, 0);
        // A toolpath is worked out with its own sheet's material: on a sheet whose material isn't
        // the one showing, it waits until its sheet is shown.
        let own_material: Vec<bool> = work.doc.toolpaths.iter().map(|t| work.doc.sheets().same_material(t.sheet as usize)).collect();
        for (i, tp) in work.doc.toolpaths.iter_mut().enumerate() {
            if tasks.iter().any(|(at, _)| *at == i) || !own_material[i] {
                continue;
            }
            // Moves from another program's file stay exactly as they came.
            if tp.show_kept_moves() {
                if tp.op.merged || tp.op.imported {
                    continue;
                }
                if tp.op.source.is_empty() {
                    no_shapes += 1;
                } else {
                    unchanged += 1;
                }
            } else if tp.op.paths.is_empty() && !tp.op.kind.uses_model() && tp.op.kind != OpKind::Photo {
                // A template's toolpath with no shapes yet waits for them to be chosen.
                no_shapes += 1;
            } else {
                tasks.push((i, tp.op.clone()));
            }
        }
        tasks.sort_by_key(|(at, _)| *at);
        // Nothing made yet: say so in a box.
        if warn && work.doc.toolpaths.is_empty() {
            work.notices.message = Some(
                crate::i18n::tr("No toolpaths to recalculate.\n\nYou can only recalculate toolpaths which have already been created.")
                    .into(),
            );
            return;
        }
        let queued = tasks.iter().map(|(_, op)| op.name.clone()).collect();
        let finish = Finish::All { unchanged, no_shapes, warn, queued };
        // Toolpaths already in the list: the view stays where it is.
        let _ = self.run_tasks(work, model3d, tasks, finish, self.background_recalc);
    }

    pub(crate) fn edit_toolpath(&mut self, work: &mut Work) {
        let Some(i) = work.selection.toolpath else {
            work.notices.status = crate::i18n::tr("Select a toolpath to edit.").into();
            return;
        };
        if work.doc.toolpaths[i].op.imported {
            work.notices.message = Some(
                crate::i18n::tr("This toolpath was read from another program's file: it can't be edited or calculated again here.").into(),
            );
            return;
        }
        if work.doc.toolpaths[i].op.merged {
            work.notices.message = Some(
                crate::i18n::tr(
                    "A merged toolpath can't be edited or calculated again. Change the toolpaths it was made from and merge them again.",
                )
                .into(),
            );
            return;
        }
        let op = work.doc.toolpaths[i].op.clone();
        // Its shapes are selected again, unless it works from the 3D model.
        if !op.kind.uses_model() {
            let mut chosen: Vec<u64> = Vec::new();
            for top in op.source.iter().filter_map(|id| work.doc.vectors.top_of(*id)) {
                if !chosen.contains(&top) {
                    chosen.push(top);
                }
            }
            work.selection.shapes = chosen;
        }
        self.tp_list.placing_tabs = false;
        self.right = RightMode::Op { op: Box::new(op), editing: Some(i), tab: 0, error: None };
        self.right_open = true;
    }

    /// Puts newly calculated toolpaths in the list and chooses the first. The preview, with its
    /// simulation, opens only when the person asked for it after calculating (`auto_open_3d`).
    pub(crate) fn keep_calculated(&mut self, work: &mut Work, results: Vec<(Op, Arc<Vec<Move>>)>, editing: Option<usize>) -> WorkedOut {
        work.checkpoint();
        let side = work.doc.side();
        work.selection.toolpath = Some(work.doc.toolpaths.keep_calculated(results, editing, side));
        self.right = if self.auto_open_3d { RightMode::Preview } else { RightMode::List };
        work.notices.status = crate::i18n::tr("Ready").into();
        WorkedOut::NewToolpath
    }

    /// Whether every shape a toolpath was worked out from has been taken away.
    fn shapes_all_gone(doc: &Doc, t: &crate::project::Toolpath) -> bool {
        let shapes = doc.vectors.current_paths();
        !t.op.source.is_empty() && !t.op.source.iter().any(|id| shapes.contains_key(id))
    }

    /// The toolpaths going in the file whose shapes are all gone: said once the file is written,
    /// for they are cut as they were worked out.
    pub(crate) fn orphans_note(doc: &Doc, only: Option<usize>) -> Option<String> {
        let (two, face) = (doc.job.two_sided, doc.active_face);
        let names: Vec<&str> = doc
            .toolpaths
            .iter()
            .enumerate()
            .filter(|(i, t)| only.map_or(t.visible && (!two || t.face == face), |o| o == *i))
            .filter(|(_, t)| Self::shapes_all_gone(doc, t))
            .map(|(_, t)| t.op.name.as_str())
            .collect();
        (!names.is_empty()).then(|| tf!("Their shapes are gone, so these were saved as they were worked out: {}", names.join(", ")))
    }

    /// Why this machine file must not be written: it would cut something other than what's on screen.
    pub(crate) fn output_problem(&self, doc: &mut Doc, only: Option<usize>) -> Option<String> {
        if self.stale.all {
            return Some(
                crate::i18n::tr("The material's settings have changed since the toolpaths were calculated.\n\nUse Recalculate, then save.")
                    .into(),
            );
        }
        let behind: Vec<usize> = doc.follow_tasks().into_iter().map(|(i, _)| i).collect();
        let (two, face) = (doc.job.two_sided, doc.active_face);
        let chosen = |i: usize, t: &Toolpath| only.map_or(t.visible && (!two || t.face == face), |o| o == i);
        // A toolpath whose shapes are all gone is cut as it was worked out, as other programs
        // do (see orphans_note); one whose shapes changed would cut something else.
        let mut old: Vec<&str> = Vec::new();
        for (i, t) in doc.toolpaths.iter().enumerate().filter(|(i, t)| chosen(*i, t)) {
            if behind.contains(&i) && !Self::shapes_all_gone(doc, t) {
                old.push(&t.op.name);
            }
        }
        if !old.is_empty() {
            return Some(tf!(
                "These toolpaths no longer match their shapes, so the file would cut the old ones:\n\n{}\n\nUse Recalculate, or edit them to choose their shapes again, then save.",
                old.join("\n")
            ));
        }
        let empty: Vec<&str> = doc
            .toolpaths
            .iter()
            .enumerate()
            .filter(|(i, t)| chosen(*i, t) && t.moves().is_empty() && !off_material(doc, t))
            .map(|(_, t)| t.op.name.as_str())
            .collect();
        if !empty.is_empty() {
            return Some(tf!("These toolpaths have no moves, so there's nothing to write for them:\n\n{}\n\nUse Recalculate, or edit them to choose their shapes again, then save.", empty.join("\n")));
        }
        let tools: Vec<&toolpath::Tool> =
            doc.toolpaths.iter().enumerate().filter(|(i, t)| chosen(*i, t)).map(|(_, t)| &t.op.tool).collect();
        self.machine_files.posts.tool_change_problem(&tools)
    }

    #[cfg(test)]
    pub(crate) fn keep_for_test(&mut self, work: &mut Work, op: toolpath::Op, moves: Vec<Move>) -> WorkedOut {
        self.keep_calculated(work, vec![(op, Arc::new(moves))], None)
    }

    pub(crate) fn start_op(&mut self, work: &mut Work, pictures: &mut PicturesState, kind: OpKind) {
        let mut op = work.doc.toolpaths.new_op(kind, &work.doc.tools, &work.doc.job);
        if kind == OpKind::Photo {
            op.photo = pictures.photo_source(work, pictures.active);
            // With no picture placed, the 3D model is there to carve.
            if op.photo.is_none() && !work.doc.components.is_empty() {
                op.photo = Some(bitmap::photo_of_model(&work.doc));
            }
        }
        self.tp_list.placing_tabs = false;
        self.right = RightMode::Op { op: Box::new(op), editing: None, tab: 0, error: None };
        self.right_open = true;
    }
}

impl MachineFiles {
    pub(crate) fn gcode_text(&self, doc: &Doc, only: Option<usize>) -> Option<String> {
        self.gcode_text_named(doc, only, "toolpaths")
    }

    /// The machine file's text. `file_name` is what a post processor file can print in it.
    pub(crate) fn gcode_text_named(&self, doc: &Doc, only: Option<usize>, file_name: &str) -> Option<String> {
        let chosen: Vec<&Toolpath> = doc
            .toolpaths
            .iter()
            .enumerate()
            .filter(|(i, t)| only.map_or(t.visible && doc.side().has_toolpath(t), |o| o == *i))
            .map(|(_, t)| t)
            .filter(|t| !off_material(doc, t))
            .collect();
        // Starting again after a stop: the toolpaths before go, and that one starts from its cut.
        if let Some((from, cut)) = self.resume.from {
            let started = doc.toolpaths.get(from).map(|t| {
                let mut t = t.clone();
                t.cut_short(toolpath::moves_from_cut(t.moves(), cut, doc.machine_on_job(), t.op.tool.metric));
                t
            });
            let mut list: Vec<&Toolpath> = Vec::new();
            for (i, t) in doc
                .toolpaths
                .iter()
                .enumerate()
                .filter(|(i, t)| (only.map_or(t.visible && doc.side().has_toolpath(t), |o| o == *i) || *i == from) && *i >= from)
            {
                if i == from {
                    list.push(started.as_ref()?);
                } else {
                    list.push(t);
                }
            }
            return self.gcode_from(doc, &list, file_name);
        }
        self.gcode_from(doc, &chosen, file_name)
    }
}

impl StaleState {
    /// After the material's settings were accepted: whether what they changed affects the toolpaths.
    /// If so asks about working them out again; otherwise only looks at how deep they go.
    pub(crate) fn material_accepted(&mut self, work: &mut Work, before: &Doc) {
        let sizes = |d: &Doc| (d.job.width(), d.job.height(), d.job.thickness(), d.job.z_on_bed);
        let heights = |d: &Doc| serde_json::to_string(&d.machine).ok();
        let changed = sizes(before) != sizes(&work.doc) || heights(before) != heights(&work.doc);
        if work.doc.toolpaths.is_empty() {
            return;
        }
        if changed {
            self.ask = true;
        } else {
            let all: Vec<usize> = (0..work.doc.toolpaths.len()).collect();
            warn_if_too_deep(work, &all);
        }
    }
}

impl PostsState {
    /// When the post processor can't change tool and these need more than one.
    pub(crate) fn tool_change_problem(&self, tools: &[&toolpath::Tool]) -> Option<String> {
        let def = self.def(self.index)?;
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
}

impl App {
    /// Calculates at once, for what has more to do right after it.
    pub(crate) fn calculate_op(&mut self) {
        let made = self.machining.start_calculate(&mut self.work, &mut self.model3d, false);
        self.show_worked_out(made);
    }

    /// Goes to the 3D view when a toolpath was just made and the person asked for it; otherwise the
    /// view in use stays.
    pub(in crate::ui) fn show_worked_out(&mut self, made: WorkedOut) {
        if made == WorkedOut::NewToolpath && self.machining.auto_open_3d {
            self.layout.view3d = true;
        }
    }
}

pub(super) fn duplicate_toolpath(work: &mut Work) {
    let Some(i) = work.selection.toolpath else { return };
    work.checkpoint();
    let mut copy = work.doc.toolpaths[i].clone();
    copy.op.name += crate::i18n::tr(" copy");
    work.doc.toolpaths.insert(i + 1, copy);
    work.selection.toolpath = Some(i + 1);
}

pub(super) fn delete_toolpath(work: &mut Work) {
    let Some(i) = work.selection.toolpath else { return };
    work.checkpoint();
    work.doc.toolpaths.remove(i);
    work.selection.toolpath = (!work.doc.toolpaths.is_empty()).then(|| i.min(work.doc.toolpaths.len() - 1));
}

/// Whether a toolpath cuts nothing because all its shapes are outside its sheet's material: it is
/// left out of the machine file, and the checks say why.
fn off_material(doc: &Doc, t: &Toolpath) -> bool {
    t.moves().is_empty() && t.off_material(doc.sheets().job(t.sheet as usize))
}
