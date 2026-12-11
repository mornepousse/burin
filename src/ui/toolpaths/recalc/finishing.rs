//! What happens to toolpaths once they are worked out: kept, previewed or written.

use super::Finish;
use super::Outcome;
use crate::cam::toolpath::{self};
use crate::ui::app::*;
use crate::ui::toolpaths::checks::warn_of_codes;
use std::sync::Arc;

impl App {
    pub(super) fn finish_tasks(&mut self, results: Vec<Outcome>, finish: Finish, stopped: bool) -> usize {
        match finish {
            Finish::All { unchanged, no_shapes, warn, queued } => self.finish_all(results, [unchanged, no_shapes], warn, queued, stopped),
            Finish::Calculate { form, editing, tab } => self.finish_calculate(results, form, editing, tab, stopped),
        }
    }

    /// After Recalculate: the new moves are kept, and the status says how many were made, kept as
    /// saved, or could not be.
    fn finish_all(
        &mut self,
        results: Vec<Outcome>,
        [unchanged, no_shapes]: [usize; 2],
        warn: bool,
        queued: Vec<String>,
        stopped: bool,
    ) -> usize {
        // Worked out side by side, they come back in any order: back to the list's.
        let mut results = results;
        results.sort_by_key(|(at, _, _)| *at);
        let tried = results.len();
        let reached: Vec<String> = results.iter().map(|(_, op, _)| op.name.clone()).collect();
        let failed: Vec<String> = results.iter().filter(|(_, _, r)| r.is_err()).map(|(_, op, _)| op.name.clone()).collect();
        let done = self.keep_results(results);
        let mut told = tn!(done, "Recalculated {done} toolpath.", "Recalculated {done} toolpaths.");
        if unchanged > 0 {
            told += &tn!(
                unchanged,
                " {unchanged} from the project file kept as saved: its shapes have not changed.",
                " {unchanged} from the project file kept as saved: their shapes have not changed."
            );
        }
        if no_shapes > 0 {
            told += &tn!(no_shapes, " {no_shapes} can't follow the drawing: a shape it was made from has gone, or it is a V-carve. Edit it to choose its shapes.", " {no_shapes} can't follow the drawing: a shape they were made from has gone, or they are V-carves. Edit them to choose their shapes.");
        }
        if tried > done {
            told += &tn!(tried - done, " {} could not be recalculated.", " {} could not be recalculated.", tried - done);
        }
        if stopped {
            told = tn!(
                done,
                "Stopped after {done} toolpath. The others still have their old moves: Recalculate finishes them.",
                "Stopped after {done} toolpaths. The others still have their old moves: Recalculate finishes them."
            );
        }
        self.work.notices.status = told;
        if warn {
            self.warn_of_failures(failed, &reached, queued, stopped);
        }
        if !self.work.doc.toolpaths.is_empty() {
            self.model3d.reset_preview();
        }
        // Even those kept as saved: this is the moment the depths get looked at again.
        if warn {
            let all: Vec<usize> = (0..self.work.doc.toolpaths.len()).collect();
            self.warn_if_too_deep(&all);
        }
        done
    }

    /// A box naming the toolpaths to look at again.
    fn warn_of_failures(&mut self, failed: Vec<String>, reached: &[String], queued: Vec<String>, stopped: bool) {
        // After Recalculate All: a box naming the toolpaths that failed, or, once
        // stopped, those that failed or weren't reached. Asked by the person only, not
        // on opening.
        if !stopped && failed.is_empty() {
            return;
        }
        let mut names = failed;
        if stopped {
            // Not reached: those queued with no result, whatever order they finished in.
            let mut left = queued;
            for name in reached {
                if let Some(i) = left.iter().position(|n| n == name) {
                    left.remove(i);
                }
            }
            names.extend(left);
        }
        let list = names.join("\n");
        self.work.notices.message = Some(if stopped {
            tf!("Recalculation was cancelled.\n\nPlease check the data for the following toolpaths carefully:\n\n{list}")
        } else {
            tf!("One or more errors occurred while recalculating toolpaths.\n\nPlease check the data for the following toolpaths carefully:\n\n{list}")
        });
    }

    /// After a form's Calculate: the toolpath is kept, or the form says what went wrong.
    fn finish_calculate(
        &mut self,
        results: Vec<Outcome>,
        form: Box<toolpath::Op>,
        editing: Option<usize>,
        tab: usize,
        stopped: bool,
    ) -> usize {
        if stopped {
            self.work.notices.status = crate::i18n::tr("Stopped. The toolpath wasn't changed.").into();
            return 0;
        }
        let mut made = Vec::with_capacity(results.len());
        for (_, op, result) in results {
            match result {
                Ok(moves) => made.push((op, Arc::new(moves))),
                // A V-Carve's clearing pass that fits nowhere just has nothing to cut: the
                // carving goes ahead, and the message below says why.
                Err(_) if form.kind == toolpath::OpKind::VCarve && op.kind == toolpath::OpKind::Pocket && made.is_empty() => {
                    made.push((op, Arc::new(Vec::new())))
                }
                Err(error) => {
                    self.machining.right = RightMode::Op { op: form, editing, tab, error: Some(error) };
                    return 0;
                }
            }
        }
        // A V-Carve's clearing toolpath that cuts nothing is dropped, and the message says
        // why: from the deepest point the carving
        // reached below its start depth, either no flat is wide enough for the clearing
        // tool, or the carving never gets down to the flat depth at all.
        if let Some(note) = crate::project::toolpaths::empty_flat_clearing(&self.work.doc.job, &form, &mut made) {
            self.work.notices.message = Some(note);
        }
        // Asked before calculating when the settings gave the depth; else its moves tell only now.
        let asked = toolpath::deepest_cut_in(&form, self.work.doc.job.thickness) > self.work.doc.job.deepest_allowed() + crate::geom::SAME;
        let (first, count) = (editing.unwrap_or(self.work.doc.toolpaths.len()), made.len());
        self.machining.keep_calculated(&mut self.work, &mut self.layout, made, editing);
        warn_of_codes(&mut self.work);
        if !asked {
            self.warn_if_too_deep(&(first..first + count).collect::<Vec<_>>());
        }
        1
    }

    /// Puts new moves on the toolpaths, and the settings they were made with.
    fn keep_results(&mut self, results: Vec<Outcome>) -> usize {
        let mut done = 0;
        for (at, op, result) in results {
            match result {
                Ok(moves) => {
                    let Some(tp) = self.work.doc.toolpaths.get_mut(at) else { continue };
                    tp.op = op;
                    tp.moves = Arc::new(moves);
                    tp.kept_moves = None;
                    tp.kept_steps = None;
                    done += 1;
                }
                Err(_) => self.work.notices.status = tf!("{} no longer fits its shapes. Check its tool.", op.name),
            }
        }
        // What was carved in the preview was carved with the old moves.
        if done > 0 {
            self.model3d.reset_preview();
        }
        done
    }
}
