//! The Make tab: a catalogue of things to make on the router. A family, then a model, chosen from
//! tiles with pictures; the model set from its settings, its pieces drawn as they change, and placed
//! on the sheet with the toolpaths that cut them.

use crate::i18n::tr;
use crate::makers::{Maker, MakerProblem};
use crate::project::Doc;
use crate::ui::app::*;
use crate::ui::theme::{ERROR, MUTED};
use egui::{RichText, Ui};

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

/// The model chosen: its name and what it is, its settings, its pieces drawn, and the button that
/// places them.
fn chosen_model(ui: &mut Ui, state: &mut MakersState, maker: &'static Maker, work: &mut Work) -> Option<Placed> {
    crate::ui::bold(ui, tr(maker.name));
    ui.add(egui::Label::new(RichText::new(tr(maker.about)).size(11.5).color(MUTED())).wrap());
    if let Some(values) = state.values_mut() {
        settings_form::settings(ui, maker.settings, values, &work.doc);
    }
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

/// Why the model can't be made, in words, a width in the job's unit.
fn said(problem: &MakerProblem, doc: &Doc) -> String {
    match problem {
        MakerProblem::NarrowerThanCutter { what, width } => {
            let metric = doc.job.units == crate::project::Units::Mm;
            let shown = crate::lengths::shown(width / makers_state::mm_per_unit(doc), metric);
            tf!(
                "{} is narrower than the cutter: about {} {} wide. Take a smaller cutter, or make it wider.",
                tr(what),
                shown,
                doc.job.unit()
            )
        }
        MakerProblem::NoRoom { what } => tr(what).to_string(),
    }
}
