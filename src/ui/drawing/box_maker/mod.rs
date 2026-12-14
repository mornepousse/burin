//! The box maker: a box of panels jointed with fingers, made from its sizes, its board and the
//! cutter, and put on the sheet ready to be cut out.

use crate::boxes::BoxProblem;
use crate::cam::toolpath::{self, JobSize, OpKind, Side, Tool};
use crate::i18n::tr;
use crate::model3d::relief::ToolKind;
use crate::project::series::box_panels::BoxPanels;
use crate::project::{Doc, Units};
use crate::ui::app::*;
use crate::ui::drawing::bitmap::PicturesState;

mod box_form;
mod window;

pub(crate) use box_form::BoxForm;

/// How far past the board a cut-out goes, in millimetres, so the panels come free.
const THROUGH_MM: f64 = 0.3;
/// How near a project tool's diameter must be to the box's cutter to be taken for it, in millimetres.
const SAME_CUTTER_MM: f64 = 0.01;

impl ShapeWindows {
    pub(in crate::ui) fn open_box_maker(&mut self, doc: &crate::project::Doc) {
        self.box_maker = Some(BoxForm::new(doc));
    }
}

impl Machining {
    /// Opens a profile toolpath for the box's panels, chosen: outside them, through the board, with
    /// tabs, with the box's cutter (a project tool of its diameter when there is one).
    pub(in crate::ui) fn start_box_profile(&mut self, work: &mut Work, pictures: &mut PicturesState, f: &BoxForm) {
        self.start_op(work, pictures, OpKind::Profile);
        let job = &work.doc.job;
        let per_mm = if job.units == Units::Mm { 1.0 } else { 1.0 / 25.4 };
        let RightMode::Op { op, .. } = &mut self.right else { return };
        op.side = Side::Outside;
        op.tabs = true;
        op.cut_depth = (f.spec.thickness + THROUGH_MM * per_mm).min(job.deepest_allowed());
        op.tool = tool_of(&work.doc, &op.tool, ToolKind::EndMill, f.spec.cutter);
    }
}

/// `tool` when it is of this kind and diameter, else a project tool that is, else `tool` made so.
fn tool_of(doc: &Doc, tool: &Tool, kind: ToolKind, dia: f64) -> Tool {
    let metric = doc.job.units == Units::Mm;
    let per_mm = if metric { 1.0 } else { 1.0 / 25.4 };
    let same = |t: &Tool| t.kind == kind && (t.in_units(metric).dia - dia).abs() < SAME_CUTTER_MM * per_mm;
    if same(tool) {
        return tool.clone();
    }
    match doc.tools.iter().find(|t| same(t)) {
        Some(t) => t.clone(),
        None => {
            let mut t = tool.in_units(metric);
            t.kind = kind;
            t.dia = dia;
            t.name = t.label();
            t
        }
    }
}

/// A pocket toolpath called `name` in the shapes `ids`, `depth` deep, with an end mill `cutter` wide,
/// worked out now and added to the list.
pub(in crate::ui) fn pocket_now(work: &mut Work, name: &str, cutter: f64, depth: f64, ids: &[u64]) -> Result<(), String> {
    let doc = &work.doc;
    let mut op = doc.toolpaths.new_op(OpKind::Pocket, &doc.tools, &doc.job);
    op.name = name.into();
    op.tool = tool_of(doc, &op.tool, ToolKind::EndMill, cutter);
    op.cut_depth = depth;
    op.paths = doc.vectors.op_paths(&op, ids, doc.model());
    op.source = doc.vectors.cut_ids(ids);
    let job = JobSize::new(doc.job.width(), doc.job.height(), doc.job.thickness());
    let moves = toolpath::generate(&op, doc.machine_on_job(), &job, None)?;
    let side = doc.side();
    work.doc.toolpaths.keep_calculated(vec![(op, std::sync::Arc::new(moves))], None, side);
    Ok(())
}

/// A drilling toolpath through the screw holes `holes`, through the board, worked out now: listed
/// before the cut-out, so the holes are drilled while the panels are still held.
fn drill_screw_holes(work: &mut Work, f: &BoxForm, holes: &[u64]) -> Result<(), String> {
    let Some(d) = f.spec.screws else { return Ok(()) };
    let doc = &work.doc;
    let per_mm = if doc.job.units == Units::Mm { 1.0 } else { 1.0 / 25.4 };
    let mut op = doc.toolpaths.new_op(OpKind::Drill, &doc.tools, &doc.job);
    op.name = tr("Box screw holes").into();
    op.tool = tool_of(doc, &op.tool, ToolKind::Drill, d);
    op.cut_depth = (f.spec.thickness + THROUGH_MM * per_mm).min(doc.job.deepest_allowed());
    op.paths = doc.vectors.op_paths(&op, holes, doc.model());
    op.source = doc.vectors.cut_ids(holes);
    let job = JobSize::new(doc.job.width(), doc.job.height(), doc.job.thickness());
    let moves = toolpath::generate(&op, doc.machine_on_job(), &job, None)?;
    let side = doc.side();
    work.doc.toolpaths.keep_calculated(vec![(op, std::sync::Arc::new(moves))], None, side);
    Ok(())
}

/// Puts the box's panels on the sheet, chosen, or says why it can't.
pub(in crate::ui) fn make_box(work: &mut Work, f: &BoxForm) -> Result<(), String> {
    let panels = BoxPanels::laid_out(&f.spec, &work.doc).map_err(said)?;
    work.checkpoint();
    let fits = panels.fits();
    let made = panels.add_to(&mut work.doc, f.labels);
    let count = made.panels.len();
    let mut status = tn!(count, "{} panel made.", "{} panels made.", count);
    if !made.to_drill.is_empty() {
        match drill_screw_holes(work, f, &made.to_drill) {
            Ok(()) => status = format!("{status} {}", tr("The screw holes are drilled first, with their own toolpath.")),
            Err(why) => status = format!("{status} {}", tf!("The screw holes could not be drilled: {}", why)),
        }
    }
    if !made.grooves.is_empty() {
        match pocket_now(work, tr("Box grooves"), f.spec.cutter, f.spec.thickness / 2.0, &made.grooves) {
            Ok(()) => status = format!("{status} {}", tr("Cut the back and the sides inside face up: their grooves are pocketed first.")),
            Err(why) => status = format!("{status} {}", tf!("The grooves could not be pocketed: {}", why)),
        }
    }
    work.selection.shapes = made.panels;
    if !fits {
        status = format!("{status} {}", tr("Some go past the sheet: move them or make the sheet bigger."));
    }
    work.notices.status = status;
    Ok(())
}

/// Why the box can't be made, in words.
pub(super) fn said(problem: BoxProblem) -> String {
    match problem {
        BoxProblem::NotASize => tr("Every size must be more than zero.").into(),
        BoxProblem::TooSmall => tr("The box is too small for boards this thick.").into(),
        BoxProblem::SlotsTooNarrow(w) => tf!(
            "The slots for the dividers ({}) would be narrower than the cutter: take a smaller cutter or a thicker board.",
            crate::cam::toolpath::trim(w)
        ),
        BoxProblem::GapsTooNarrow(w) => {
            tf!("The gaps between the fingers ({}) would be narrower than the cutter: take fewer fingers.", crate::cam::toolpath::trim(w))
        }
        BoxProblem::HandlesDontFit => {
            tr("The handles don't fit in the left and right panels: make them smaller, or taller than the cutter.").into()
        }
        BoxProblem::HandlesOverSlots => {
            tr("The handles would cross the slots of the dividers from side to side: make them narrower, or move those dividers.").into()
        }
        BoxProblem::BoltsTooShort(l) => {
            tf!("The bolts are too short to reach their nut past the finger: take them {} long at least.", crate::cam::toolpath::trim(l))
        }
        BoxProblem::BoltsTooLong => tr("The bolts are so long their slots would go past the middle of a panel: take shorter ones.").into(),
        BoxProblem::NutSlotsTooNarrow(w) => tf!(
            "The slots for the bolts and nuts ({}) would be narrower than the cutter: take a smaller cutter or bigger bolts.",
            crate::cam::toolpath::trim(w)
        ),
        BoxProblem::NutsTooWide => tr("The nuts are wider than two fingers: take fewer fingers or smaller bolts.").into(),
        BoxProblem::GroovesTooNarrow(w) => tf!(
            "The grooves for the sliding lid ({}) would be narrower than the cutter: take a smaller cutter.",
            crate::cam::toolpath::trim(w)
        ),
        BoxProblem::ScrewsTooBig(w) => {
            tf!("The screw holes must be narrower than the board and the fingers: under {}.", crate::cam::toolpath::trim(w))
        }
    }
}
