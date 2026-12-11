//! Looking over the toolpaths before they're cut: what could break a tool, mark the work or hit the
//! machine. None of it stops a file being saved for good:
//! the person decides, once told.

use crate::i18n::tr;
use crate::project::toolpaths::{check_codes, check_toolpath, Finding, Level};
use crate::ui::app::*;

mod checks_state;
mod file_follows;
mod resume_state;
#[cfg(test)]
mod tests;

pub use checks_state::ChecksState;
pub use resume_state::ResumeState;

impl App {
    /// The visible toolpaths, or the one chosen, the most serious first.
    pub(in crate::ui::toolpaths) fn check_all(&self, only: Option<usize>) -> Vec<Finding> {
        let machine = self.work.doc.machine_on_job();
        let mut out: Vec<Finding> = self
            .work
            .doc
            .toolpaths
            .iter()
            .enumerate()
            // The same toolpaths as the file: the visible ones of the side shown, or one.
            .filter(|(i, t)| only.map_or(t.visible && self.work.doc.side().has_toolpath(t), |o| o == *i) && !t.moves.is_empty())
            .flat_map(|(_, t)| {
                let mut found = check_toolpath(t, &self.work.doc.job, &machine);
                found.extend(check_codes(&self.work.doc, t));
                found.extend(self.file_follows(t));
                found
            })
            .collect();
        // Cutting inside a no-go zone: a clamp or a fixture is there.
        if !self.work.doc.no_go.is_empty() {
            for t in self
                .work
                .doc
                .toolpaths
                .iter()
                .enumerate()
                .filter(|(i, t)| only.map_or(t.visible && self.work.doc.side().has_toolpath(t), |o| o == *i))
                .map(|(_, t)| t)
            {
                if crate::project::toolpaths::cuts_inside(&t.moves, &self.work.doc.no_go) > 0 {
                    out.push(Finding {
                        level: Level::Danger,
                        toolpath: t.op.name.clone(),
                        text: tr("It cuts inside a no-go zone, where a clamp or a fixture is.").into(),
                    });
                }
            }
        }
        // What the machine in use can't do: material past its travel, feeds and speeds past its own.
        if let Some(m) = self.machining.machines.in_use() {
            out.extend(self.machining.machines.problems(&self.work.doc, only).into_iter().map(|text| Finding {
                level: Level::Check,
                toolpath: m.name.clone(),
                text,
            }));
        }
        out.sort_by_key(|f| f.level);
        out
    }

    /// Says what would spoil a code cut by the toolpath just calculated.
    pub(in crate::ui::toolpaths) fn warn_of_codes(&mut self) {
        let Some(tp) = self.work.selection.toolpath.and_then(|i| self.work.doc.toolpaths.get(i)) else { return };
        let spoilt = check_codes(&self.work.doc, tp).into_iter().find(|found| found.level == Level::Danger);
        if let Some(found) = spoilt.filter(|_| self.work.notices.message.is_none()) {
            self.work.notices.message = Some(found.text);
        }
    }
}

/// What the interface's tests read: the visible toolpaths' findings, or the one's chosen.
#[cfg(test)]
pub(in crate::ui) fn check_all(app: &App, only: Option<usize>) -> Vec<Finding> {
    app.check_all(only)
}
