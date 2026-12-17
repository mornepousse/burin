//! Placing a model's pieces on the sheet, in one step of undo, each kind of shape on a layer of its own: the person
//! makes the toolpaths from the layers.

use crate::i18n::tr;
use crate::makers::{Common, Maker, Piece};
use crate::project::series::maker_pieces::MakerPieces;
use crate::ui::app::Work;

/// Puts the pieces on the sheet, the layers called by the model's name, their outlines chosen, and says so.
pub(super) fn place(work: &mut Work, maker: &Maker, pieces: &[Piece], common: &Common, labels: bool) {
    let laid = MakerPieces::laid_out(pieces, common, &work.doc);
    work.checkpoint();
    let fits = laid.fits();
    let outlines = laid.add_to(&mut work.doc, tr(maker.name), labels);
    let count = outlines.len();
    let mut status = tn!(count, "{} piece made.", "{} pieces made.", count);
    status = format!("{status} {}", tr("Each kind of shape is on a layer of its own: make their toolpaths from them."));
    work.selection.shapes = outlines;
    if !fits {
        status = format!("{status} {}", tr("Some go past the sheet: move them or make the sheet bigger."));
    }
    work.notices.status = status;
}
