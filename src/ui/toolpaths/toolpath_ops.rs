//! Making toolpaths: starting and editing an operation, calculating (in the background or at once), keeping the results, and the checks on what the machine file may hold.

use crate::cam::toolpath::{self, blank_op, default_tools, Move, Op, OpKind, Tool};
use crate::geom::Path;
use crate::model3d::relief;
use crate::ui::app::*;
use std::sync::Arc;

/// The colours new toolpaths take in turn in the 2D view, each as red, green, blue from 0 to 255.
pub const TOOLPATH_COLOURS: [[u8; 3]; 6] = [[226, 92, 72], [72, 134, 226], [86, 176, 96], [226, 176, 62], [160, 96, 206], [62, 184, 190]];

impl App {
    pub(crate) fn start_op(&mut self, kind: OpKind) {
        let n = self.doc.toolpaths.iter().filter(|t| t.op.kind == kind).count() + 1;
        let name = format!("{} {n}", kind.base_name());
        let metric = self.doc.job.units == Units::Mm;
        let wanted = match kind {
            OpKind::VCarve | OpKind::Prism | OpKind::Chamfer | OpKind::Photo => relief::ToolKind::VBit,
            OpKind::Engrave => relief::ToolKind::Engraving,
            OpKind::Finish3D | OpKind::Texture | OpKind::Moulding | OpKind::Flute => relief::ToolKind::BallNose,
            OpKind::Drill => relief::ToolKind::Drill,
            _ => relief::ToolKind::EndMill,
        };
        let size = |t: &Tool| {
            let inch = t.in_units(false).dia;
            match kind {
                OpKind::Profile | OpKind::Rough3D | OpKind::Drill | OpKind::VCarve | OpKind::Prism | OpKind::Photo => {
                    (inch - 0.25).abs().min((inch - 1.25).abs() * if kind == OpKind::VCarve || kind == OpKind::Prism { 1.0 } else { 9.0 })
                }
                OpKind::Texture => (inch - 0.25).abs(),
                _ => (inch - 0.125).abs(),
            }
        };
        let tool = self
            .doc
            .tools
            .iter()
            .filter(|t| t.kind == wanted)
            .min_by(|a, b| {
                let score = |t: &Tool| size(t) + if t.metric == metric { 0.0 } else { 100.0 };
                score(a).total_cmp(&score(b))
            })
            .or(self.doc.tools.first())
            .map(|t| t.in_units(metric))
            .unwrap_or_else(|| default_tools()[0].in_units(metric));
        let depth = match kind {
            OpKind::VCarve | OpKind::Flute => self.doc.job.thickness * 0.2,
            OpKind::Engrave => 0.0,
            // Grooves about 2 mm deep at the darkest: fine enough to draw a picture.
            OpKind::Photo => {
                if metric {
                    2.0
                } else {
                    0.08
                }
            }
            OpKind::Pocket => self.doc.job.thickness * 0.5,
            _ => self.doc.job.thickness,
        };
        let mut op = blank_op(kind, name, tool, depth, Vec::new());
        if kind == OpKind::Photo {
            op.photo = self.photo_source(self.pictures.active);
            // With no picture placed, the 3D model is there to carve.
            if op.photo.is_none() && !self.doc.components.is_empty() {
                op.photo = Some(self.photo_of_model());
            }
        }
        self.tp_list.placing_tabs = false;
        self.right = RightMode::Op { op: Box::new(op), editing: None, tab: 0, error: None };
        self.right_open = true;
    }

    pub(crate) fn edit_toolpath(&mut self) {
        let Some(i) = self.selected_tp else {
            self.status = crate::i18n::tr("Select a toolpath to edit.").into();
            return;
        };
        if self.doc.toolpaths[i].op.imported {
            self.message = Some(
                crate::i18n::tr("This toolpath was read from another program's file: it can't be edited or calculated again here.").into(),
            );
            return;
        }
        if self.doc.toolpaths[i].op.merged {
            self.message = Some(
                crate::i18n::tr(
                    "A merged toolpath can't be edited or calculated again. Change the toolpaths it was made from and merge them again.",
                )
                .into(),
            );
            return;
        }
        let op = self.doc.toolpaths[i].op.clone();
        // Its shapes are selected again, unless it works from the 3D model.
        if !op.kind.uses_model() {
            let mut chosen: Vec<u64> = Vec::new();
            for top in op.source.iter().filter_map(|id| self.doc.top_of(*id)) {
                if !chosen.contains(&top) {
                    chosen.push(top);
                }
            }
            self.selected = chosen;
        }
        self.tp_list.placing_tabs = false;
        self.right = RightMode::Op { op: Box::new(op), editing: Some(i), tab: 0, error: None };
        self.right_open = true;
    }

    /// The shapes a path should use, in the order that matters to it.
    pub(crate) fn op_paths(&self, op: &Op) -> Vec<Path> {
        let cut_ids: Vec<u64> = self.cut_ids();
        let by_click = || -> Vec<Path> {
            cut_ids.iter().filter_map(|id| self.doc.vectors.iter().find(|v| v.id == *id)).flat_map(|v| v.paths.iter().cloned()).collect()
        };
        let by_drawing =
            || -> Vec<Path> { self.doc.vectors.iter().filter(|v| cut_ids.contains(&v.id)).flat_map(|v| v.paths.iter().cloned()).collect() };
        match op.kind {
            OpKind::Rough3D | OpKind::Finish3D => match op.boundary {
                toolpath::Boundary::Model => {
                    self.doc.components.iter().filter(|c| self.doc.is_in_model(c)).flat_map(|c| c.paths.iter().cloned()).collect()
                }
                toolpath::Boundary::Selected => by_click(),
                toolpath::Boundary::Material => Vec::new(),
            },
            _ if op.kind == OpKind::Moulding || op.order == toolpath::Order::AsDrawn => by_click(),
            _ => by_drawing(),
        }
    }

    /// The selected shapes that can be cut: construction geometry is left out.
    pub(crate) fn cut_ids(&self) -> Vec<u64> {
        self.selected.iter().copied().filter(|id| self.doc.vectors.iter().any(|v| v.id == *id && !v.construction)).collect()
    }

    /// Calculates at once, for what has more to do right after it.
    pub(crate) fn calculate_op(&mut self) {
        self.start_calculate(false);
    }

    /// The form's Calculate button, with the progress bar when it takes a while.
    pub(crate) fn calculate_from_form(&mut self) {
        self.start_calculate(self.background_recalc);
    }

    fn start_calculate(&mut self, background: bool) {
        if self.recalc.is_some() {
            return;
        }
        self.refresh_model();
        let RightMode::Op { op, editing, tab, .. } = &self.right else { return };
        let (mut op, editing, tab) = (op.clone(), *editing, *tab);
        // Shapes chosen by filter are chosen afresh.
        if let Some(filter) = op.selector.clone() {
            self.selected = self.filter_ids(&filter, op.tool.dia);
        }
        let paths = self.op_paths(&op);
        let model_based = op.kind.uses_model();
        if !paths.is_empty() || editing.is_none() || model_based {
            op.tab_spots = toolpath::carry_tabs(&op.paths, &paths, &op.tab_spots);
            op.paths = paths;
            // Remember which shapes these were, so the path can follow them when they change.
            op.source = if model_based { Vec::new() } else { self.cut_ids() };
        }
        let clear_ops = clearing_ops(&op, self.doc.job.thickness);
        let mut main = (*op).clone();
        if !clear_ops.is_empty() && (op.kind == OpKind::Pocket || op.kind.uses_model()) {
            main.rest_only = true;
        }
        let tasks: Vec<crate::ui::toolpaths::recalc::Task> = clear_ops.into_iter().chain(std::iter::once(main)).enumerate().collect();
        self.run_tasks(tasks, crate::ui::toolpaths::recalc::Finish::Calculate { form: op, editing, tab }, background);
    }

    /// Puts newly calculated toolpaths in the list and shows them.
    pub(crate) fn keep_calculated(&mut self, results: Vec<(Op, Arc<Vec<Move>>)>, editing: Option<usize>) {
        self.checkpoint();
        let mut index = editing.unwrap_or(self.doc.toolpaths.len());
        if let Some(i) = editing {
            let old = self.doc.toolpaths.remove(i);
            // Its clearing toolpaths, just above it, are made again with it: the old ones go.
            // Named in either language: the one shown now, or English from a file made in it.
            let shown = tf!("{} [Clear]", old.op.name);
            // "Name [Tool" in the language shown: the text up to the step's number.
            let full = tf!("{} [Tool {}: {}]", old.op.name, 1, "\u{1}");
            let tools = full.rfind(" 1").map_or(String::new(), |at| full[..at].to_string());
            let prefixes =
                [shown.trim_end_matches(']').to_string(), format!("{} [Clear", old.op.name), tools, format!("{} [Tool", old.op.name)];
            let clearing = |name: &str| prefixes.iter().any(|p| name.starts_with(p.as_str()));
            while index > 0 && clearing(&self.doc.toolpaths[index - 1].op.name) && self.doc.toolpaths[index - 1].sheet == old.sheet {
                self.doc.toolpaths.remove(index - 1);
                index -= 1;
            }
        }
        for (o, moves) in results {
            let n = self.doc.toolpaths.len();
            let color = TOOLPATH_COLOURS[n % TOOLPATH_COLOURS.len()];
            self.doc.toolpaths.insert(
                index,
                Toolpath {
                    group: None,
                    op: o,
                    visible: true,
                    color,
                    moves,
                    kept_moves: None,
                    kept_steps: None,
                    face: self.doc.active_face,
                    sheet: self.doc.active_sheet,
                },
            );
            index += 1;
        }
        self.selected_tp = Some(index - 1);
        self.right = RightMode::Preview;
        self.view3d = self.auto_open_3d;
        self.status = crate::i18n::tr("Ready").into();
    }

    pub(crate) fn recalculate_all(&mut self) {
        self.recalculate(true);
    }

    /// `warn` tells of toolpaths that go through the material; opening a file doesn't need that yet.
    pub(crate) fn recalculate(&mut self, warn: bool) {
        if self.recalc.is_some() {
            return;
        }
        self.stale.all = false;
        self.refresh_model();
        let mut tasks = self.follow_tasks();
        let (mut unchanged, mut no_shapes) = (0, 0);
        // A toolpath is worked out with its own sheet's material: on a sheet whose material isn't
        // the one showing, it waits until its sheet is shown.
        let own_material: Vec<bool> = self.doc.toolpaths.iter().map(|t| self.doc.same_material(t.sheet as usize)).collect();
        for (i, tp) in self.doc.toolpaths.iter_mut().enumerate() {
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
        if warn && self.doc.toolpaths.is_empty() {
            self.message = Some(
                crate::i18n::tr("No toolpaths to recalculate.\n\nYou can only recalculate toolpaths which have already been created.")
                    .into(),
            );
            return;
        }
        let queued = tasks.iter().map(|(_, op)| op.name.clone()).collect();
        self.run_tasks(tasks, crate::ui::toolpaths::recalc::Finish::All { unchanged, no_shapes, warn, queued }, self.background_recalc);
    }

    pub(super) fn duplicate_toolpath(&mut self) {
        let Some(i) = self.selected_tp else { return };
        self.checkpoint();
        let mut copy = self.doc.toolpaths[i].clone();
        copy.op.name += crate::i18n::tr(" copy");
        self.doc.toolpaths.insert(i + 1, copy);
        self.selected_tp = Some(i + 1);
    }

    pub(super) fn delete_toolpath(&mut self) {
        let Some(i) = self.selected_tp else { return };
        self.checkpoint();
        self.doc.toolpaths.remove(i);
        self.selected_tp = (!self.doc.toolpaths.is_empty()).then(|| i.min(self.doc.toolpaths.len() - 1));
    }

    pub(crate) fn is_planetcnc(&self) -> bool {
        toolpath::POSTS.get(self.posts.index).is_some_and(|p| p.0 == crate::cam::planetcnc::NAME)
    }

    /// After the material's settings were accepted: whether what they changed affects the toolpaths.
    /// If so asks about working them out again; otherwise only looks at how deep they go.
    pub(crate) fn material_accepted(&mut self, before: &Doc) {
        let sizes = |d: &Doc| (d.job.width, d.job.height, d.job.thickness, d.job.z_on_bed);
        let heights = |d: &Doc| serde_json::to_string(&d.machine).ok();
        let changed = sizes(before) != sizes(&self.doc) || heights(before) != heights(&self.doc);
        if self.doc.toolpaths.is_empty() {
            return;
        }
        if changed {
            self.stale.ask = true;
        } else {
            let all: Vec<usize> = (0..self.doc.toolpaths.len()).collect();
            self.warn_if_too_deep(&all);
        }
    }

    /// Why this machine file must not be written: it would cut something other than what's on screen.
    pub(crate) fn output_problem(&mut self, only: Option<usize>) -> Option<String> {
        if self.stale.all {
            return Some(
                crate::i18n::tr("The material's settings have changed since the toolpaths were calculated.\n\nUse Recalculate, then save.")
                    .into(),
            );
        }
        let behind: Vec<usize> = self.follow_tasks().into_iter().map(|(i, _)| i).collect();
        let (two, face) = (self.doc.job.two_sided, self.doc.active_face);
        let chosen = |i: usize, t: &Toolpath| only.map_or(t.visible && (!two || t.face == face), |o| o == i);
        let shapes = self.doc.current_paths();
        let mut old: Vec<&str> = Vec::new();
        for (i, t) in self.doc.toolpaths.iter().enumerate().filter(|(i, t)| chosen(*i, t)) {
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
            self.doc.toolpaths.iter().enumerate().filter(|(i, t)| chosen(*i, t)).map(|(_, t)| &t.op.tool).collect();
        self.tool_change_problem(&tools)
    }

    /// When the post processor can't change tool and these need more than one.
    pub(crate) fn tool_change_problem(&self, tools: &[&toolpath::Tool]) -> Option<String> {
        let def = self.post_def(self.posts.index)?;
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
            .doc
            .toolpaths
            .iter()
            .enumerate()
            .filter(|(i, t)| only.map_or(t.visible && self.doc.toolpath_on_side(t), |o| o == *i))
            .map(|(_, t)| t)
            .collect();
        // Starting again after a stop: the toolpaths before go, and that one starts from its cut.
        if let Some((from, cut)) = self.resume.from {
            let started = self.doc.toolpaths.get(from).map(|t| {
                let mut t = t.clone();
                t.moves = Arc::new(toolpath::moves_from_cut(&t.moves, cut, self.doc.machine_on_job(), t.op.tool.metric));
                t.kept_steps = None;
                t
            });
            let mut list: Vec<&Toolpath> = Vec::new();
            for (i, t) in self
                .doc
                .toolpaths
                .iter()
                .enumerate()
                .filter(|(i, t)| (only.map_or(t.visible && self.doc.toolpath_on_side(t), |o| o == *i) || *i == from) && *i >= from)
            {
                if i == from {
                    list.push(started.as_ref()?);
                } else {
                    list.push(t);
                }
            }
            return self.gcode_from(&list, file_name);
        }
        self.gcode_from(&chosen, file_name)
    }
}

/// The toolpaths that clear the area before a toolpath's own tool, one for each larger tool.
fn clearing_ops(op: &toolpath::Op, thickness: f64) -> Vec<toolpath::Op> {
    // Larger tools clear the area first, each in a path of its own: the largest wherever it
    // reaches, each smaller one only where the one before it couldn't, and the toolpath's own
    // tool last, only where the smallest of them couldn't.
    let chain = if matches!(op.kind, OpKind::Pocket | OpKind::VCarve) || op.kind.uses_model() { op.clearing_chain() } else { Vec::new() };
    // The clearing tool goes as deep as the carving does: the flat depth, held to the material.
    let (flat, _) = toolpath::carve_limit(op, thickness);
    chain
        .iter()
        .enumerate()
        .map(|(k, tool)| {
            let mut first = (*op).clone();
            first.clearance_tool = None;
            first.more_clearance.clear();
            first.name = if op.kind.uses_model() {
                tf!("{} [Tool {}: {}]", op.name, k + 1, tool.name)
            } else if chain.len() == 1 {
                tf!("{} [Clear: {}]", op.name, tool.name)
            } else {
                tf!("{} [Clear {}: {}]", op.name, k + 1, tool.name)
            };
            if op.kind == OpKind::VCarve {
                let half = (op.tool.angle.to_radians() / 2.0).tan();
                first.kind = OpKind::Pocket;
                first.start_depth = op.start_depth;
                first.cut_depth = op.start_depth + flat;
                first.allowance = flat * half;
            }
            if k > 0 {
                first.rest_only = true;
                first.clearance_tool = Some(chain[k - 1].clone());
            }
            first.tool = tool.clone();
            first
        })
        .collect()
}
