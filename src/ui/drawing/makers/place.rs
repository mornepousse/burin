//! Placing a model's pieces on the sheet, in one step of undo, with the toolpaths that drill their
//! holes, pocket their pockets and engrave their lines, worked out at once.

use super::types::Placed;
use crate::cam::toolpath::{self, JobSize, OpKind};
use crate::i18n::tr;
use crate::makers::{Common, Maker, Piece};
use crate::model3d::relief::ToolKind;
use crate::project::series::maker_pieces::{MadePieces, MakerPieces};
use crate::project::Units;
use crate::ui::app::Work;
use crate::ui::drawing::box_maker::{pocket_now, tool_of, THROUGH_MM};

/// How deep the engraved lines go, in mm.
const ENGRAVED_MM: f64 = 0.5;

/// Puts the pieces on the sheet, on a layer called by the model's name, chosen, with their holes
/// drilled, their pockets and engravings cut, and says so. `profile`: a profile is to be opened next.
pub(super) fn place(work: &mut Work, maker: &Maker, pieces: &[Piece], common: &Common, labels: bool, profile: bool) -> Placed {
    let per_mm = if work.doc.job.units == Units::Mm { 1.0 } else { 1.0 / crate::formula::MM_PER_INCH };
    let laid = MakerPieces::laid_out(pieces, common, &work.doc);
    work.checkpoint();
    let fits = laid.fits();
    let made = laid.add_to(&mut work.doc, tr(maker.name), labels);
    let count = made.outlines.len();
    let mut status = tn!(count, "{} piece made.", "{} pieces made.", count);
    let (thickness, cutter) = (common.thickness() * per_mm, common.cutter() * per_mm);
    for said in cut_now(work, &made, thickness, cutter) {
        status = format!("{status} {said}");
    }
    work.selection.shapes = made.outlines;
    if !fits {
        status = format!("{status} {}", tr("Some go past the sheet: move them or make the sheet bigger."));
    }
    work.notices.status = status;
    Placed { profile, thickness, cutter }
}

/// The drilling toolpaths, one for each diameter, then the pockets, one for each depth, then the
/// engraving, worked out now; what could not be worked out, in words.
fn cut_now(work: &mut Work, made: &MadePieces, thickness: f64, cutter: f64) -> Vec<String> {
    let mut said = Vec::new();
    let through = (thickness + work.doc.job.units.default_length(THROUGH_MM)).min(work.doc.job.deepest_allowed());
    for (dia, holes) in &made.drills {
        if let Err(why) = toolpath_now(work, OpKind::Drill, tr("Drilled holes"), (ToolKind::Drill, *dia), through, holes) {
            said.push(tf!("The holes could not be drilled: {}", why));
        }
    }
    for (depth, pockets) in &made.pockets {
        if let Err(why) = pocket_now(work, tr("Pockets"), cutter, *depth, pockets) {
            said.push(tf!("The pockets could not be worked out: {}", why));
        }
    }
    if !made.engravings.is_empty() {
        let depth = work.doc.job.units.default_length(ENGRAVED_MM);
        let tool = (ToolKind::EndMill, cutter);
        if let Err(why) = toolpath_now(work, OpKind::Engrave, tr("Engraved lines"), tool, depth, &made.engravings) {
            said.push(tf!("The engraving could not be worked out: {}", why));
        }
    }
    said
}

/// A toolpath of this kind, name and tool, `depth` deep along the shapes `ids`, in the job's unit,
/// worked out now and added to the list.
fn toolpath_now(work: &mut Work, kind: OpKind, name: &str, (tool, dia): (ToolKind, f64), depth: f64, ids: &[u64]) -> Result<(), String> {
    let doc = &work.doc;
    let mut op = doc.toolpaths.new_op(kind, &doc.tools, &doc.job);
    op.name = name.into();
    op.tool = tool_of(doc, &op.tool, tool, dia);
    op.cut_depth = depth;
    op.paths = doc.vectors.op_paths(&op, ids, doc.model());
    op.source = doc.vectors.cut_ids(ids);
    let job = JobSize::new(doc.job.width(), doc.job.height(), doc.job.thickness());
    let moves = toolpath::generate(&op, doc.machine_on_job(), &job, None)?;
    let side = doc.side();
    work.doc.toolpaths.keep_calculated(vec![(op, std::sync::Arc::new(moves))], None, side);
    Ok(())
}
