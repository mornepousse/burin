//! Toolpaths keep step with the tool list: a row changed there, or in a toolpath's form, is
//! changed for every toolpath using it, and those are worked out again at once.

use crate::ui::*;

/// Each frame: the toolpaths' tools as their rows are, and those whose tool changed worked out
/// again once nothing else is being worked out.
pub(crate) fn keep_in_step(app: &mut App) {
    for i in app.work.doc.follow_tool_rows() {
        if !app.machining.stale.tools_behind.contains(&i) {
            app.machining.stale.tools_behind.push(i);
        }
    }
    if app.machining.recalc.is_some() || app.machining.stale.tools_behind.is_empty() {
        return;
    }
    let doc = &app.work.doc;
    let tasks: Vec<_> = std::mem::take(&mut app.machining.stale.tools_behind)
        .into_iter()
        .filter_map(|i| doc.toolpaths.get(i).map(|t| (i, t.op.clone())))
        // A template's toolpath with no shapes yet waits for them.
        .filter(|(_, op)| !op.paths.is_empty() || op.kind.uses_model())
        .collect();
    if tasks.is_empty() {
        return;
    }
    let queued = tasks.iter().map(|(_, op)| op.name.clone()).collect();
    let finish = crate::ui::toolpaths::recalc::Finish::All { unchanged: 0, no_shapes: 0, warn: false, queued };
    let background = app.machining.background_recalc;
    let _ = app.machining.run_tasks(&mut app.work, &mut app.model3d, tasks, finish, background);
}
