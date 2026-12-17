//! The Make tab: a catalogue of things to make on the router. A family, then a model, chosen from
//! tiles with pictures; the model set from its settings, its pieces drawn as they change, and placed
//! on the sheet with the toolpaths that cut them.

use crate::i18n::tr;
use crate::makers::{Maker, MakerProblem};
use crate::project::Doc;
use crate::ui::app::*;
use crate::ui::theme::{ERROR, MUTED};
use egui::{RichText, Ui};

mod assembly_form;
mod makers_state;
mod pack;
mod place;
mod preview;
mod settings_form;
mod tiles;
mod types;

pub(in crate::ui) use makers_state::MakersState;
pub(in crate::ui) use types::Placed;

impl ShapeWindows {
    /// The Make tab. What it has just put on the sheet, if anything, and what that asks next.
    pub(in crate::ui) fn make_tab(&mut self, ui: &mut Ui, work: &mut Work) -> Option<Placed> {
        crate::ui::small_caps(ui, tr("Board and cutter"));
        settings_form::common_row(ui, &mut self.makers, &work.doc);
        ui.separator();
        tiles::families(ui, &mut self.makers, &work.doc);
        ui.separator();
        if tiles::models(ui, &mut self.makers, &work.doc) {
            self.open_box_maker(&work.doc);
            return None;
        }
        let maker = self.makers.chosen()?;
        ui.separator();
        chosen_model(ui, &mut self.makers, maker, work)
    }
}

impl Machining {
    /// After pieces are placed: the toolpaths' shapes noted, and their profile opened when asked.
    pub(in crate::ui) fn cut_out_placed(&mut self, work: &mut Work, drawing: &mut DrawingBoard, placed: &Placed) {
        self.note_changed_shapes(work, drawing);
        if placed.profile {
            self.start_cut_out(work, &mut drawing.pictures, placed.thickness, placed.cutter);
        }
    }
}

/// The model chosen: its name and what it is, its settings, its assembly, its pieces drawn, and the button that
/// places them.
fn chosen_model(ui: &mut Ui, state: &mut MakersState, maker: &'static Maker, work: &mut Work) -> Option<Placed> {
    crate::ui::bold(ui, tr(maker.name));
    ui.add(egui::Label::new(RichText::new(tr(maker.about)).size(11.5).color(MUTED())).wrap());
    if let Some(values) = state.values_mut() {
        settings_form::settings(ui, maker.settings, values, &work.doc);
    }
    ui.add_space(4.0);
    state.show_assembly(ui, &work.doc);
    ui.add_space(4.0);
    let problem = state.pieces(&work.doc)?.as_ref().err().copied();
    let can_place = problem.is_none();
    match problem {
        None => preview::show(ui, state.lines()),
        Some(problem) => {
            ui.add(egui::Label::new(RichText::new(said(&problem, &work.doc)).color(ERROR)).wrap());
        }
    }
    ui.checkbox(state.profile_mut(), tr("Then open a profile toolpath that cuts them out"));
    ui.checkbox(state.labels_mut(), tr("Write each piece's name on it"));
    ui.add_space(4.0);
    if !ui.add_enabled(can_place, egui::Button::new(tr("Place on the Sheet"))).clicked() {
        return None;
    }
    let pieces = state.pieces(&work.doc)?.clone().ok()?;
    let common = state.common(&work.doc);
    Some(place::place(work, maker, &pieces, &common, state.labels(), state.profile()))
}

/// Why the model can't be made, in words, lengths in the job's unit.
fn said(problem: &MakerProblem, doc: &Doc) -> String {
    let metric = doc.job.units == crate::project::Units::Mm;
    let shown = |mm: &f64| crate::lengths::shown(mm / makers_state::mm_per_unit(doc), metric);
    match problem {
        MakerProblem::NarrowerThanCutter { what, width } => tf!(
            "{} is narrower than the cutter: about {} {} wide. Take a smaller cutter, or make it wider.",
            tr(what),
            shown(width),
            doc.job.unit()
        ),
        MakerProblem::NoRoom { what } => tr(what).to_string(),
        MakerProblem::ScrewsTooBig { under } => {
            tf!("The screw holes must be narrower than the board and the fingers: under {}.", shown(under))
        }
        MakerProblem::BoltsTooShort { least } => {
            tf!("The bolts are too short to reach their nut past the finger: take them {} long at least.", shown(least))
        }
        MakerProblem::BoltsTooLong => {
            tr("The bolts are so long their slots would go past the middle of a panel: take shorter ones.").into()
        }
        MakerProblem::NutSlotsTooNarrow { width, cutter } => {
            let unit = doc.job.unit();
            tf!(
                "The slots for the bolts and nuts are only {} {} wide, narrower than the cutter ({} {}): take a cutter of {} {} or less, or other bolts.",
                shown(width),
                unit,
                shown(cutter),
                unit,
                shown(width),
                unit
            )
        }
        MakerProblem::NutsTooWide => tr("The nuts are wider than two fingers: take fewer fingers or smaller bolts.").into(),
        MakerProblem::HandlesDontFit { piece } => {
            tf!("The handle doesn't fit the piece called {}: make it smaller, taller than the cutter, or choose another.", tr(piece))
        }
        MakerProblem::OutlineCrosses { piece } => tf!(
            "The piece called {} would cross itself: its fingers, slots or handle run into each other. Take fewer fingers, smaller bolts or another handle.",
            tr(piece)
        ),
        MakerProblem::RaisedHandleStacks => {
            tr("A raised handle sticks up above the top: stacked boxes would rest on it. Choose another handle or untick Stackable.").into()
        }
        MakerProblem::SplitBlocked { piece } => tf!(
            "The piece called {} can't be split: no line across it is free of holes, slots, pockets and fingers. Take another length to split at, or other settings.",
            tr(piece)
        ),
        MakerProblem::SplitTooNarrow { piece } => {
            tf!("The piece called {} is too narrow across for dovetails the cutter can cut: split it at a longer length, or take a smaller cutter.", tr(piece))
        }
        MakerProblem::HandlesOverSlots { piece } => {
            tf!("The handle would cross the slots of the piece called {}: make it narrower, or choose a raised handle.", tr(piece))
        }
    }
}
