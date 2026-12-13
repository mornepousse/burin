//! The box maker: a box of panels jointed with fingers, made from its sizes, its board and the
//! cutter, and put on the sheet ready to be cut out.

use crate::boxes::BoxProblem;
use crate::i18n::tr;
use crate::project::series::box_panels::BoxPanels;
use crate::ui::app::*;

mod box_form;
mod window;

pub(crate) use box_form::BoxForm;

impl ShapeWindows {
    pub(in crate::ui) fn open_box_maker(&mut self, doc: &crate::project::Doc) {
        self.box_maker = Some(BoxForm::new(doc));
    }
}

/// Puts the box's panels on the sheet, chosen, or says why it can't.
pub(in crate::ui) fn make_box(work: &mut Work, f: &BoxForm) -> Result<(), String> {
    let panels = BoxPanels::laid_out(&f.spec, &work.doc).map_err(said)?;
    work.checkpoint();
    let fits = panels.fits();
    let made = panels.add_to(&mut work.doc);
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
        BoxProblem::GapsTooNarrow(w) => {
            tf!(
                "The gaps between the fingers ({}) would be narrower than the cutter: make the fingers wider.",
                crate::cam::toolpath::trim(w)
            )
        }
    }
}
