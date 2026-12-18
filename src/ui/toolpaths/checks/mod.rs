//! Looking over the toolpaths before they're cut: what could break a tool, mark the work or hit the
//! machine. None of it stops a file being saved for good:
//! the person decides, once told.

use crate::i18n::tr;
use crate::project::toolpaths::{check_codes, check_left_out, check_pieces, check_toolpath, Finding, Level};
use crate::project::{Doc, Toolpath};
use crate::ui::app::*;

mod checks_state;
mod file_follows;
mod resume_state;
#[cfg(test)]
mod tests;

pub use checks_state::ChecksState;
pub use resume_state::ResumeState;

impl MachineFiles {
    /// The visible toolpaths, or the one chosen, the most serious first.
    pub(super) fn check_all(&self, doc: &Doc, only: Option<usize>) -> Vec<Finding> {
        let machine = doc.machine_on_job();
        let mut out: Vec<Finding> = doc
            .toolpaths
            .iter()
            .enumerate()
            // The same toolpaths as the file: the visible ones of the side shown, or one.
            .filter(|(i, t)| only.map_or(t.visible && doc.side().has_toolpath(t), |o| o == *i))
            .flat_map(|(_, t)| {
                // Each toolpath against its own sheet's material.
                let mut found = check_left_out(doc, t);
                if t.moves().is_empty() {
                    return found;
                }
                found.extend(check_toolpath(t, doc.sheets().job(t.sheet as usize), &machine));
                found.extend(check_codes(doc, t));
                found.extend(self.file_follows(doc, t));
                found
            })
            .collect();
        let chosen: Vec<&Toolpath> = match only {
            Some(i) => doc.toolpaths.get(i).into_iter().collect(),
            None => shown(doc),
        };
        out.extend(check_pieces(doc, &chosen));
        // Cutting inside a no-go zone: a clamp or a fixture is there.
        if !doc.no_go.is_empty() {
            for t in doc
                .toolpaths
                .iter()
                .enumerate()
                .filter(|(i, t)| only.map_or(t.visible && doc.side().has_toolpath(t), |o| o == *i))
                .map(|(_, t)| t)
            {
                if crate::project::toolpaths::cuts_inside(t.moves(), &doc.no_go) > 0 {
                    out.push(Finding {
                        level: Level::Danger,
                        toolpath: t.op.name.clone(),
                        text: tr("It cuts inside a no-go zone, where a clamp or a fixture is.").into(),
                    });
                }
            }
        }
        // What the machine in use can't do: material past its travel, feeds and speeds past its own.
        if let Some(m) = self.machines.in_use() {
            out.extend(self.machines.problems(doc, only).into_iter().map(|text| Finding {
                level: Level::Check,
                toolpath: m.name.clone(),
                text,
            }));
        }
        out.sort_by_key(|f| f.level);
        out
    }
}

/// Says what would spoil a code cut by the toolpath just calculated.
pub(in crate::ui::toolpaths) fn warn_of_codes(work: &mut Work) {
    let Some(tp) = work.selection.toolpath.and_then(|i| work.doc.toolpaths.get(i)) else { return };
    let spoilt = check_codes(&work.doc, tp).into_iter().find(|found| found.level == Level::Danger);
    if let Some(found) = spoilt.filter(|_| work.notices.message.is_none()) {
        work.notices.message = Some(found.text);
    }
}

/// Says which pieces the toolpaths at these places in the list would leave too close to each other,
/// and those that nothing would hold.
pub(in crate::ui::toolpaths) fn warn_of_pieces(work: &mut Work, queue: &[usize]) {
    let names: Vec<&str> = queue.iter().filter_map(|i| work.doc.toolpaths.get(*i)).map(|t| t.op.name.as_str()).collect();
    let found: Vec<Finding> =
        check_pieces(&work.doc, &shown(&work.doc)).into_iter().filter(|f| names.contains(&f.toolpath.as_str())).collect();
    if work.notices.message.is_none() && found.iter().any(|f| f.level == Level::Danger) {
        let said: Vec<String> = found.into_iter().map(|f| f.text).collect();
        work.notices.message = Some(said.join("\n\n"));
    } else if let Some(found) = found.into_iter().next() {
        // After what the status already tells: how many toolpaths were recalculated.
        let told = std::mem::take(&mut work.notices.status);
        work.notices.status = if told.is_empty() || told == tr("Ready") { found.text } else { format!("{told} {}", found.text) };
    }
}

/// The toolpaths that are cut together: the visible ones of the side shown.
fn shown(doc: &Doc) -> Vec<&Toolpath> {
    doc.toolpaths.iter().filter(|t| t.visible && doc.side().has_toolpath(t)).collect()
}

/// What the interface's tests read: the visible toolpaths' findings, or the one's chosen.
#[cfg(test)]
pub(in crate::ui) fn check_all(app: &App, only: Option<usize>) -> Vec<Finding> {
    app.machining.machine_files.check_all(&app.work.doc, only)
}
