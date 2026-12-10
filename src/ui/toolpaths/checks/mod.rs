//! Looking over the toolpaths before they're cut: what could break a tool, mark the work or hit the
//! machine. None of it stops a file being saved for good:
//! the person decides, once told.

use crate::i18n::tr;
use crate::ui::app::*;
use file_follows::file_follows;

mod checks_state;
mod codes;
mod file_follows;
mod one_toolpath;
mod resume_state;
#[cfg(test)]
mod tests;

pub use checks_state::ChecksState;
pub(crate) use codes::check_codes;
pub(crate) use one_toolpath::check_toolpath;
pub use resume_state::ResumeState;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Level {
    /// Likely to break a tool, ruin the work or hit something.
    Danger,
    /// Often meant, but worth a look.
    Check,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Finding {
    pub level: Level,
    pub toolpath: String,
    pub text: String,
}

/// The visible toolpaths, or the one chosen, the most serious first.
pub(crate) fn check_all(app: &App, only: Option<usize>) -> Vec<Finding> {
    let machine = app.doc.machine_on_job();
    let mut out: Vec<Finding> = app
        .doc
        .toolpaths
        .iter()
        .enumerate()
        // The same toolpaths as the file: the visible ones of the side shown, or one.
        .filter(|(i, t)| only.map_or(t.visible && app.doc.toolpath_on_side(t), |o| o == *i) && !t.moves.is_empty())
        .flat_map(|(_, t)| {
            let mut found = check_toolpath(t, &app.doc.job, &machine);
            found.extend(check_codes(&app.doc, t));
            found.extend(file_follows(app, t));
            found
        })
        .collect();
    // Cutting inside a no-go zone: a clamp or a fixture is there.
    if !app.doc.no_go.is_empty() {
        for t in app
            .doc
            .toolpaths
            .iter()
            .enumerate()
            .filter(|(i, t)| only.map_or(t.visible && app.doc.toolpath_on_side(t), |o| o == *i))
            .map(|(_, t)| t)
        {
            if crate::ui::toolpaths::nogo::cuts_inside(&t.moves, &app.doc.no_go) > 0 {
                out.push(Finding {
                    level: Level::Danger,
                    toolpath: t.op.name.clone(),
                    text: tr("It cuts inside a no-go zone, where a clamp or a fixture is.").into(),
                });
            }
        }
    }
    // What the machine in use can't do: material past its travel, feeds and speeds past its own.
    if let Some(m) = app.machine_in_use() {
        out.extend(app.machine_problems(only).into_iter().map(|text| Finding { level: Level::Check, toolpath: m.name.clone(), text }));
    }
    out.sort_by_key(|f| f.level);
    out
}
