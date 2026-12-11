//! What the checks look at in the codes a toolpath cuts: whether they will be read.

use super::{Finding, Level};
use crate::cam::toolpath::OpKind;
use crate::codes::CodeRemark;
use crate::model3d::relief::ToolKind;
use crate::project::{Doc, Toolpath, Units, Vector};
use crate::ui::app::*;

impl App {
    /// Says what would spoil a code cut by the toolpath just calculated.
    pub(in crate::ui::toolpaths) fn warn_of_codes(&mut self) {
        let Some(tp) = self.selected_tp.and_then(|i| self.doc.toolpaths.get(i)) else { return };
        let spoilt = check_codes(&self.doc, tp).into_iter().find(|found| found.level == Level::Danger);
        if let Some(found) = spoilt.filter(|_| self.message.is_none()) {
            self.message = Some(found.text);
        }
    }
}

/// Everything worth saying about the codes a toolpath cuts, once each.
pub(crate) fn check_codes(doc: &Doc, tp: &Toolpath) -> Vec<Finding> {
    let mut remarks = Vec::new();
    for v in doc.vectors.iter().filter(|v| tp.op.source.contains(&v.id)) {
        each_code(v, &mut |m| {
            let Some(code) = m.prim.code() else { return };
            remarks.extend(code.remarks(m.prim.turned().mirrors()));
            if cut_flat(tp) && !is_cut_everywhere(doc, v.id, m) {
                remarks.push(CodeRemark::TooFine);
            }
        });
    }
    let mut once: Vec<CodeRemark> = Vec::new();
    for remark in remarks {
        if !once.contains(&remark) {
            once.push(remark);
        }
    }
    let found = |remark: CodeRemark| {
        let level = if matches!(remark, CodeRemark::Unfilled | CodeRemark::TooFine) { Level::Danger } else { Level::Check };
        Finding { level, toolpath: tp.op.name.clone(), text: remark.text().into() }
    };
    once.into_iter().map(found).collect()
}

/// Does `f` to a shape and those in it, as they stand now.
fn each_code(v: &Vector, f: &mut impl FnMut(&Vector)) {
    match v.members_now() {
        Some(members) => members.iter().for_each(|m| each_code(m, f)),
        None => f(v),
    }
}

/// Whether it clears the inside of shapes with a flat tool.
fn cut_flat(tp: &Toolpath) -> bool {
    tp.op.kind == OpKind::Pocket && tp.op.tool.kind == ToolKind::EndMill
}

/// Whether one of the toolpaths that cut the shape `id`, of which the code `m` is a part, gets
/// everywhere in it: after a large tool that clears the most of it, a smaller one can finish.
fn is_cut_everywhere(doc: &Doc, id: u64, m: &Vector) -> bool {
    let Some(shapes) = m.prim.code().and_then(|code| code.shapes().ok()) else { return true };
    let metric = doc.job.units == Units::Mm;
    let [across, up] = m.prim.turned().stretch();
    let narrowest = shapes.narrowest * across.min(up);
    let gets_everywhere = |tp: &Toolpath| !cut_flat(tp) || tp.op.tool.in_units(metric).dia < narrowest;
    doc.toolpaths.iter().filter(|tp| tp.op.source.contains(&id)).any(gets_everywhere)
}
