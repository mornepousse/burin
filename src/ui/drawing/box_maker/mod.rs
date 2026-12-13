//! The box maker: a box of panels jointed with fingers, made from its sizes, its board and the
//! cutter, and put on the sheet ready to be cut out.

use crate::boxes::BoxProblem;
use crate::cam::toolpath::{OpKind, Side};
use crate::i18n::tr;
use crate::model3d::relief::ToolKind;
use crate::project::series::box_panels::BoxPanels;
use crate::project::Units;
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
        let metric = job.units == Units::Mm;
        let per_mm = if metric { 1.0 } else { 1.0 / 25.4 };
        let RightMode::Op { op, .. } = &mut self.right else { return };
        op.side = Side::Outside;
        op.tabs = true;
        op.cut_depth = (f.spec.thickness + THROUGH_MM * per_mm).min(job.deepest_allowed());
        let same = |dia: f64| (dia - f.spec.cutter).abs() < SAME_CUTTER_MM * per_mm;
        if !same(op.tool.in_units(metric).dia) {
            let found = work.doc.tools.iter().find(|t| t.kind == ToolKind::EndMill && same(t.in_units(metric).dia));
            op.tool = match found {
                Some(t) => t.clone(),
                None => {
                    let mut t = op.tool.in_units(metric);
                    t.dia = f.spec.cutter;
                    t.name = t.label();
                    t
                }
            };
        }
    }
}

/// Puts the box's panels on the sheet, chosen, or says why it can't.
pub(in crate::ui) fn make_box(work: &mut Work, f: &BoxForm) -> Result<(), String> {
    let panels = BoxPanels::laid_out(&f.spec, &work.doc).map_err(said)?;
    work.checkpoint();
    let fits = panels.fits();
    let made = panels.add_to(&mut work.doc, f.labels);
    let count = made.len();
    work.selection.shapes = made;
    let mut status = tn!(count, "{} panel made.", "{} panels made.", count);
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
            tf!(
                "The gaps between the fingers ({}) would be narrower than the cutter: make the fingers wider.",
                crate::cam::toolpath::trim(w)
            )
        }
    }
}
