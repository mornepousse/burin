//! A toolpath's tool changed in its form while other toolpaths use the same cutter: asked
//! whether the change is for this toolpath alone or for all of them, which are then worked out
//! again. Each toolpath keeps its own copy of its tool; this keeps the copies of one cutter alike
//! when that is wanted, and the files then see one tool, not several.

use crate::cam::toolpath::Tool;
use crate::project::Doc;
use crate::ui::app::RightMode;
use crate::ui::theme::TEXT;
use crate::ui::*;

#[derive(Default)]
pub(crate) struct ToolShare {
    /// The question is up: this many other toolpaths use the cutter being changed.
    pub asking: Option<usize>,
    /// Chosen for all: once this toolpath is kept, the others with the old cutter take the new tool.
    pub then: Option<(Tool, Tool)>,
    /// Answered: the next Calculate goes ahead without asking.
    pub answered: bool,
}

/// The cutter a toolpath being edited had, its new tool, and the other toolpaths with that cutter,
/// when its tool has changed in the form.
pub(crate) fn changed_tool(right: &RightMode, doc: &Doc) -> Option<(Tool, Tool, Vec<usize>)> {
    let RightMode::Op { op, editing: Some(i), .. } = right else { return None };
    let old = &doc.toolpaths.get(*i)?.op.tool;
    if *old == op.tool {
        return None;
    }
    let others = with_cutter(doc, old, |j| j != *i);
    (!others.is_empty()).then(|| (old.clone(), op.tool.clone(), others))
}

/// The toolpaths that can be worked out again whose tool is this cutter.
fn with_cutter(doc: &Doc, cutter: &Tool, keep: impl Fn(usize) -> bool) -> Vec<usize> {
    doc.toolpaths
        .iter()
        .enumerate()
        .filter(|(j, t)| keep(*j) && !t.op.imported && !t.op.merged && t.op.tool.same_tool(cutter))
        .map(|(j, _)| j)
        .collect()
}

impl Machining {
    /// After this toolpath is kept with its new tool: the others with the old cutter take it too
    /// and are worked out again. `kept` are the toolpaths just kept, left as they are.
    pub(in crate::ui) fn share_tool_after(&mut self, work: &mut Work, model3d: &mut Model3d, kept: std::ops::Range<usize>) {
        let Some((old, new)) = self.tool_share.then.take() else { return };
        let others = with_cutter(&work.doc, &old, |j| !kept.contains(&j));
        if others.is_empty() {
            return;
        }
        for &j in &others {
            work.doc.toolpaths[j].op.tool = new.clone();
        }
        let tasks: Vec<_> = others.iter().map(|&j| (j, work.doc.toolpaths[j].op.clone())).collect();
        let queued = tasks.iter().map(|(_, op)| op.name.clone()).collect();
        let finish = crate::ui::toolpaths::recalc::Finish::All { unchanged: 0, no_shapes: 0, warn: false, queued };
        let _ = self.run_tasks(work, model3d, tasks, finish, self.background_recalc);
    }
}

/// Asks whether a tool changed in a toolpath's form goes for the other toolpaths with that cutter.
pub(crate) fn question(app: &mut App, ctx: &egui::Context) {
    {
        let Some(others) = app.machining.tool_share.asking else { return };
        let (mut alone, mut all, mut cancel) = (false, false, false);
        let shown = egui::Modal::new(egui::Id::NULL.with("tool-share")).show(ctx, |ui| {
            ui.set_width(380.0);
            bold_sized(ui, crate::i18n::tr("Change the tool for the other toolpaths too?"), 14.0, TEXT());
            ui.add_space(6.0);
            ui.label(tn!(
                others,
                "{} other toolpath uses the same cutter. Changed for all, it is worked out again, and the machine file sees one tool.",
                "{} other toolpaths use the same cutter. Changed for all, they are worked out again, and the machine file sees one tool.",
                others
            ));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                all = primary(ui, &tn!(others + 1, "All {} toolpaths", "All {} toolpaths", others + 1), 130.0).clicked();
                alone = ui.add_sized([130.0, 24.0], egui::Button::new(crate::i18n::tr("This toolpath only"))).clicked();
                ui.add_space((ui.available_width() - 74.0).max(0.0));
                cancel = ui.add_sized([74.0, 24.0], egui::Button::new(crate::i18n::tr("Cancel"))).clicked();
            });
        });
        if all || alone {
            app.machining.tool_share.asking = None;
            if all {
                app.machining.tool_share.then = changed_tool(&app.machining.right, &app.work.doc).map(|(old, new, _)| (old, new));
            }
            app.machining.tool_share.answered = true;
            app.calculate_op();
        } else if cancel || shown.should_close() {
            app.machining.tool_share.asking = None;
        }
    }
}
