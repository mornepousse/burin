//! What happens to toolpaths once they are worked out: kept, previewed or written.

use super::{Finish, Outcome, WorkedOut};
use crate::cam::toolpath::{self};
use crate::project::toolpaths::left_out_note;
use crate::ui::app::*;
use crate::ui::toolpaths::checks::{warn_of_codes, warn_of_pieces};
use crate::ui::toolpaths::opdialogs::warn_if_too_deep;
use std::sync::Arc;

impl Machining {
    pub(super) fn finish_tasks(
        &mut self,
        work: &mut Work,
        model3d: &mut Model3d,
        results: Vec<Outcome>,
        finish: Finish,
        stopped: bool,
    ) -> WorkedOut {
        match finish {
            Finish::All { unchanged, no_shapes, warn, queued } => {
                finish_all(work, model3d, results, [unchanged, no_shapes], warn, queued, stopped);
                WorkedOut::Nothing
            }
            Finish::Calculate { form, editing, tab } => self.finish_calculate(work, results, form, editing, tab, stopped),
        }
    }

    /// After a form's Calculate: the toolpath is kept, or the form says what went wrong.
    fn finish_calculate(
        &mut self,
        work: &mut Work,
        results: Vec<Outcome>,
        form: Box<toolpath::Op>,
        editing: Option<usize>,
        tab: usize,
        stopped: bool,
    ) -> WorkedOut {
        if stopped {
            work.notices.status = crate::i18n::tr("Stopped. The toolpath wasn't changed.").into();
            return WorkedOut::Nothing;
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
                    self.right = RightMode::Op { op: form, editing, tab, error: Some(error) };
                    return WorkedOut::Nothing;
                }
            }
        }
        // A V-Carve's clearing toolpath that cuts nothing is dropped, and the message says
        // why: from the deepest point the carving
        // reached below its start depth, either no flat is wide enough for the clearing
        // tool, or the carving never gets down to the flat depth at all.
        if let Some(note) = crate::project::toolpaths::empty_flat_clearing(&work.doc.job, &form, &mut made) {
            work.notices.message = Some(note);
        }
        // Asked before calculating when the settings gave the depth; else its moves tell only now.
        let asked = toolpath::deepest_cut_in(&form, work.doc.job.thickness()) > work.doc.job.deepest_allowed() + crate::geom::SAME;
        let (first, count) = (editing.unwrap_or(work.doc.toolpaths.len()), made.len());
        let made = self.keep_calculated(work, made, editing);
        say_left_out(work);
        // Its tools as the form set them are their rows' now: the other toolpaths follow.
        work.doc.tools_to_rows(&form);
        warn_of_codes(work);
        if !asked {
            warn_if_too_deep(work, &(first..first + count).collect::<Vec<_>>());
        }
        warn_of_pieces(work, &(first..first + count).collect::<Vec<_>>());
        made
    }
}

/// Says which shapes outside the material the toolpath just kept left out: at once, and again in
/// the checks.
fn say_left_out(work: &mut Work) {
    let note = work.selection.toolpath.and_then(|i| work.doc.toolpaths.get(i)).and_then(|tp| left_out_note(&work.doc, tp));
    if let Some(note) = note {
        work.notices.status = note;
    }
}

/// After Recalculate: the new moves are kept, and the status says how many were made, kept as
/// saved, or could not be.
fn finish_all(
    work: &mut Work,
    model3d: &mut Model3d,
    results: Vec<Outcome>,
    [unchanged, no_shapes]: [usize; 2],
    warn: bool,
    queued: Vec<String>,
    stopped: bool,
) {
    // Worked out side by side, they come back in any order: back to the list's.
    let mut results = results;
    results.sort_by_key(|(at, _, _)| *at);
    let tried = results.len();
    let reached: Vec<String> = results.iter().map(|(_, op, _)| op.name.clone()).collect();
    let errors: Vec<String> = results.iter().filter(|(_, _, r)| r.is_err()).map(|(_, op, _)| op.name.clone()).collect();
    let (done, off) = keep_results(work, model3d, results);
    let failed: Vec<String> = errors.into_iter().filter(|name| !off.contains(name)).collect();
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
    if tried > done + off.len() {
        let left = tried - done - off.len();
        told += &tn!(left, " {} could not be recalculated.", " {} could not be recalculated.", left);
    }
    // Those whose shapes are all outside the material now cut nothing, said as Calculate says it.
    for name in &off {
        told += &format!(" {}", tf!("{}: {}", name, toolpath::every_shape_outside()));
    }
    if stopped {
        told = tn!(
            done,
            "Stopped after {done} toolpath. The others still have their old moves: Recalculate finishes them.",
            "Stopped after {done} toolpaths. The others still have their old moves: Recalculate finishes them."
        );
    }
    work.notices.status = told;
    if warn {
        warn_of_failures(&mut work.notices, failed, &reached, queued, stopped);
    }
    if !work.doc.toolpaths.is_empty() {
        model3d.view.reset_preview();
    }
    // Even those kept as saved: this is the moment the depths get looked at again.
    if warn {
        let all: Vec<usize> = (0..work.doc.toolpaths.len()).collect();
        warn_if_too_deep(work, &all);
        warn_of_pieces(work, &all);
    }
}

/// A box naming the toolpaths to look at again.
fn warn_of_failures(notices: &mut Notices, failed: Vec<String>, reached: &[String], queued: Vec<String>, stopped: bool) {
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
    notices.message = Some(if stopped {
        tf!("Recalculation was cancelled.\n\nPlease check the data for the following toolpaths carefully:\n\n{list}")
    } else {
        tf!("One or more errors occurred while recalculating toolpaths.\n\nPlease check the data for the following toolpaths carefully:\n\n{list}")
    });
}

/// Puts new moves on the toolpaths, and the settings they were made with. How many were made, and
/// the names of those left with no moves because all their shapes are outside the material: the
/// moves they had would cut there.
fn keep_results(work: &mut Work, model3d: &mut Model3d, results: Vec<Outcome>) -> (usize, Vec<String>) {
    let (mut done, mut off) = (0, Vec::new());
    let size = toolpath::JobSize::new(work.doc.job.width(), work.doc.job.height(), work.doc.job.thickness());
    for (at, op, result) in results {
        let Some(tp) = work.doc.toolpaths.get_mut(at) else { continue };
        match result {
            Ok(moves) => {
                tp.op = op;
                tp.set_calculated(moves);
                done += 1;
            }
            Err(_) if toolpath::none_in_material(&op, &size) => {
                tp.op = op;
                tp.set_calculated(Vec::new());
                off.push(tp.op.name.clone());
            }
            Err(_) => work.notices.status = tf!("{} no longer fits its shapes. Check its tool.", op.name),
        }
    }
    // What was carved in the preview was carved with the old moves.
    if done + off.len() > 0 {
        model3d.view.reset_preview();
    }
    (done, off)
}
