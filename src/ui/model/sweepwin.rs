//! The Two Rail Sweep and Extrude and Weave windows (Model > Create Component): choosing the
//! rails and sections, and adding the component made. The shapes are worked out in sweep.rs.

use crate::geom::Path;
use crate::i18n::tr;
use crate::model3d::relief::{Combine, Component, Grid, Profile};
use crate::model3d::sweep::*;
use crate::project::Doc;
use crate::ui::app::{Model3d, WindowLayout, Work};
use crate::ui::dialog;
use crate::ui::dialog::FitsTheScreen;
use crate::ui::model::modeltools::ModelToolsState;
use crate::ui::theme::MUTED;

/// Model > Create Component > Two Rail Sweep.
pub(crate) const TWO_RAIL_SWEEP_COMMAND: u32 = 33179;

/// Model > Create Component > Extrude and Weave. Its form shares its choices with the
/// two-rail sweep and keeps, with their starting values: square corners on, tile components on,
/// tile components exactly on, tile mirror off, component overlap 0, weave off, weave add base off, and the
/// weave's under and over scales 0.7 and 1.3 (and the same for the add base variants).
pub(crate) const EXTRUDE_COMMAND: u32 = 33607;

impl ModelToolsState {
    pub(crate) fn open_two_rail_sweep(&mut self, work: &Work) {
        let mut form = SweepForm::default();
        sweep_use_selection(work, &mut form);
        self.sweep = Some(form);
    }

    pub(crate) fn open_extrude(&mut self, work: &Work) {
        let mut form = ExtrudeForm::default();
        extrude_use_selection(work, &mut form);
        self.extrude = Some(form);
    }
}

impl Model3d {
    /// Makes the swept component, combining by Add. Rails come in left and right pairs, in the
    /// order chosen (an odd number is refused; each pair is
    /// marked left 1 and right 2 and pointed at each other). Every pair is swept with the same cross
    /// sections, and where two sweeps meet the higher wins.
    pub(crate) fn two_rail_sweep(&mut self, work: &mut Work, form: &SweepForm) -> bool {
        if form.rails.len() < 2 {
            work.notices.message = Some(tr("Choose two or more vectors as rails, in left and right pairs, in order.").into());
            return false;
        }
        if form.rails.len() % 2 == 1 {
            work.notices.message = Some(tr("Rails go in left and right pairs, in order: choose an even number of them.").into());
            return false;
        }
        let pairs: Vec<(Path, Path)> =
            form.rails.chunks(2).filter_map(|c| Some((first_path(&work.doc, c[0])?, first_path(&work.doc, c[1])?))).collect();
        if pairs.is_empty() {
            work.notices.message = Some(tr("Choose two or more vectors as rails, in left and right pairs, in order.").into());
            return false;
        }
        let sections: Vec<Path> = form.sections.iter().filter_map(|id| first_path(&work.doc, *id)).collect();
        if sections.is_empty() {
            work.notices.message =
                Some(tr("No cross section is attached to the rails: choose an open vector as the cross section, last.").into());
            return false;
        }
        let j = &work.doc.job;
        let like = Grid::new(j.width(), j.height(), j.points(), 0.0);
        let Some(grid) = highest_of_sweeps(&pairs, &sections, form, &like) else { return false };
        let Some((surface, top)) = crate::ui::model::modeltools::surface_from(&grid) else {
            work.notices.message = Some(tr("Failed to create sweep shape data").into());
            return false;
        };
        work.checkpoint();
        let paths = crate::ui::model::modeltools::outline_of(&grid);
        work.doc.components.push(Component {
            name: tr("Two Rail Sweep").into(),
            paths,
            profile: Profile::Flat,
            height: top,
            base: 0.0,
            combine: Combine::Add,
            visible: true,
            surface: Some(surface),
            whole: false,
            ..Default::default()
        });
        work.selection.component = Some(work.doc.components.len() - 1);
        self.model_changed(work);
        true
    }

    pub(crate) fn sweep_window(&mut self, work: &mut Work, layout: &WindowLayout, ctx: &egui::Context) {
        let Some(mut form) = self.model_tools.sweep.take() else { return };
        let mut open = true;
        let (mut apply, mut close, mut use_selection, mut add_pair) = (false, false, false, false);
        let unit = work.doc.job.unit();
        dialog::tool_window_at(tr("Two Rail Sweep"), "two-rail-sweep", &mut open, egui::Align2::LEFT_TOP, layout.beside_left_panel(ctx))
            .show_fitting(ctx, |ui| {
                ui.set_max_width(300.0);
                ui.label(
                    egui::RichText::new(tr("Choose the two rails first, then the open cross sections, and click Use Selection."))
                        .size(12.0)
                        .color(MUTED()),
                );
                ui.label(tf!("Rail pairs: {}, cross sections: {}", form.rails.len() / 2, form.sections.len()));
                ui.horizontal(|ui| {
                    use_selection = ui.button(tr("Use Selection")).clicked();
                    add_pair = ui
                        .button(tr("Add Pair"))
                        .on_hover_text(tr("Adds the two chosen shapes as another pair of rails, left then right."))
                        .clicked();
                });
                swap_or_clear_rails(ui, &mut form);
                sweep_choices(ui, &mut form, unit);
                ui.horizontal(|ui| {
                    apply = crate::ui::main_button(ui, tr("Apply")).clicked();
                    close = ui.button(tr("Close")).clicked();
                });
            });
        if use_selection {
            sweep_use_selection(work, &mut form);
        }
        if add_pair {
            if work.selection.shapes.len() == 2 && form.rails.len() % 2 == 0 {
                form.rails.extend_from_slice(&work.selection.shapes);
            } else {
                work.notices.message = Some(tr("Choose exactly two shapes: the left rail, then the right one.").into());
            }
        }
        if apply {
            self.two_rail_sweep(work, &form);
        }
        self.model_tools.sweep = if close || !open { None } else { Some(form) };
    }

    pub(crate) fn extrude(&mut self, work: &mut Work, form: &ExtrudeForm) -> bool {
        let rails: Vec<Path> = form.rails.iter().flat_map(|id| rail_paths(&work.doc, *id)).collect();
        let sections: Vec<Path> = form.sections.iter().filter_map(|id| first_path(&work.doc, *id)).collect();
        // The checks, in order: rails first, then a cross
        // section.
        if rails.is_empty() {
            work.notices.message = Some(tr("Choose one or more vectors as rails.").into());
            return false;
        }
        // With no cross section the one chosen component is used instead.
        let piece = if sections.is_empty() {
            let j = &work.doc.job;
            // Half the model's spacing: four times the points.
            let points = (j.points() as f64 / (COMPONENT_SECTION_SAMPLING * COMPONENT_SECTION_SAMPLING)) as usize;
            let sampled = |c: usize| crate::model3d::relief::component_height(&work.doc.components[c], j.width(), j.height(), points);
            match work.selection.component.filter(|c| *c < work.doc.components.len()).and_then(|c| Piece::from_grid(sampled(c))) {
                Some(p) => Some(p),
                None => {
                    work.notices.message =
                        Some(tr("No cross section is attached to the rails: choose an open vector as the cross section, last.").into());
                    return false;
                }
            }
        } else {
            None
        };
        let j = &work.doc.job;
        let like = Grid::new(j.width(), j.height(), j.points(), 0.0);
        let Some(grid) = extrude_with(&rails, &sections, piece.as_ref(), form, &like) else { return false };
        let Some((surface, top)) = crate::ui::model::modeltools::surface_from(&grid) else {
            work.notices.message = Some(tr("Failed to create sweep shape data").into());
            return false;
        };
        work.checkpoint();
        let paths = crate::ui::model::modeltools::outline_of(&grid);
        work.doc.components.push(Component {
            name: tr("Extrude and Weave").into(),
            paths,
            profile: Profile::Flat,
            height: top,
            base: 0.0,
            combine: Combine::Add,
            visible: true,
            surface: Some(surface),
            whole: false,
            ..Default::default()
        });
        // With a component as the cross section it stays chosen, so Apply can be clicked again.
        if piece.is_none() {
            work.selection.component = Some(work.doc.components.len() - 1);
        }
        self.model_changed(work);
        true
    }

    pub(crate) fn extrude_window(&mut self, work: &mut Work, layout: &WindowLayout, ctx: &egui::Context) {
        let Some(mut form) = self.model_tools.extrude.take() else { return };
        let mut open = true;
        let (mut apply, mut close, mut use_selection) = (false, false, false);
        let unit = work.doc.job.unit();
        dialog::tool_window_at(tr("Extrude and Weave"), "extrude-weave", &mut open, egui::Align2::LEFT_TOP, layout.beside_left_panel(ctx))
            .show_fitting(ctx, |ui| {
                ui.set_max_width(300.0);
                ui.label(
                    egui::RichText::new(tr("Choose the rails first, then the open cross section last, and click Use Selection."))
                        .size(12.0)
                        .color(MUTED()),
                );
                ui.label(tf!("Rails: {}, cross sections: {}", form.rails.len(), form.sections.len()));
                ui.horizontal(|ui| {
                    use_selection = ui.button(tr("Use Selection")).clicked();
                    if ui.button(tr("Clear Rails")).clicked() {
                        form.rails.clear();
                        form.sections.clear();
                    }
                });
                if form.sections.is_empty() {
                    component_as_cross_section(work, ui);
                }
                ui.checkbox(&mut form.sharp_corners, tr("Create sharp corners"));
                tiling_choices(ui, &mut form, unit);
                weave_choices(ui, &mut form);
                ui.horizontal(|ui| {
                    ui.checkbox(&mut form.exact_height, tr("Scale to exact height"));
                    ui.add_enabled_ui(form.exact_height, |ui| {
                        crate::ui::number(ui, &mut form.height, 50.0);
                        ui.label(unit);
                    });
                });
                ui.horizontal(|ui| {
                    apply = crate::ui::main_button(ui, tr("Apply")).clicked();
                    close = ui.button(tr("Close")).clicked();
                });
            });
        if use_selection {
            extrude_use_selection(work, &mut form);
        }
        if apply {
            self.extrude(work, &form);
        }
        self.model_tools.extrude = if close || !open { None } else { Some(form) };
    }
}

/// The first two chosen shapes are the rails, in the order they were chosen; the other open
/// ones are the cross sections.
fn sweep_use_selection(work: &Work, form: &mut SweepForm) {
    let chosen: Vec<u64> = work.selection.shapes.clone();
    form.rails = chosen.iter().take(2).copied().collect();
    form.sections = chosen
        .iter()
        .skip(2)
        .copied()
        .filter(|id| work.doc.vectors.iter().any(|v| v.id() == *id && v.paths.first().is_some_and(|p| !p.closed)))
        .collect();
}

fn first_path(doc: &Doc, id: u64) -> Option<Path> {
    doc.vectors.iter().find(|v| v.id() == id).and_then(|v| v.paths.first().cloned())
}

/// The last chosen shape is the cross section, when it's open; every one chosen before it is a rail.
fn extrude_use_selection(work: &Work, form: &mut ExtrudeForm) {
    let chosen = work.selection.shapes.clone();
    let open = |id: &u64| work.doc.vectors.iter().any(|v| v.id() == *id && v.paths.first().is_some_and(|p| !p.closed));
    match chosen.split_last() {
        Some((last, rails)) if open(last) && !rails.is_empty() => {
            form.rails = rails.to_vec();
            form.sections = vec![*last];
        }
        _ => {
            form.rails = chosen;
            form.sections.clear();
        }
    }
}

/// Every path of a shape, each one a rail of its own: one rail for each
/// span of each chosen vector. Rails of no length are left out.
fn rail_paths(doc: &Doc, id: u64) -> Vec<Path> {
    let Some(v) = doc.vectors.iter().find(|v| v.id() == id) else { return Vec::new() };
    v.paths.iter().filter(|p| Rail::new(p).length() > 0.0).cloned().collect()
}

/// Says which component stands in for the cross section, when no open shape was chosen as one.
fn component_as_cross_section(work: &Work, ui: &mut egui::Ui) {
    let name = work.selection.component.and_then(|c| work.doc.components.get(c)).map(|c| c.name.clone());
    ui.label(
        egui::RichText::new(match name {
            Some(n) => tf!("Cross section: the component {}", n),
            None => tr("Without an open cross section, the chosen component is used.").to_string(),
        })
        .size(12.0)
        .color(MUTED()),
    );
}

/// Every pair of rails swept with the same cross sections; where two sweeps meet the higher wins.
/// None when no pair could be swept.
fn highest_of_sweeps(pairs: &[(Path, Path)], sections: &[Path], form: &SweepForm, like: &Grid) -> Option<Grid> {
    let mut grid: Option<Grid> = None;
    for (a, b) in pairs {
        let Some(g) = sweep_grid(a, b, sections, form, like) else { continue };
        match &mut grid {
            Some(all) => {
                for (h, n) in all.data.iter_mut().zip(&g.data) {
                    *h = h.max(*n);
                }
            }
            None => grid = Some(g),
        }
    }
    grid
}

/// The buttons that swap left and right in every pair of rails, and that forget the rails.
fn swap_or_clear_rails(ui: &mut egui::Ui, form: &mut SweepForm) {
    ui.horizontal(|ui| {
        // Left and right swap within every pair.
        if ui.add_enabled(form.rails.len() >= 2, egui::Button::new(tr("Swap Rail Order"))).clicked() {
            for pair in form.rails.chunks_mut(2) {
                if pair.len() == 2 {
                    pair.swap(0, 1);
                }
            }
        }
        if ui.button(tr("Clear Rails")).clicked() {
            form.rails.clear();
            form.sections.clear();
        }
    });
}

/// How the sweep is made: the choices of the Two Rail Sweep window.
fn sweep_choices(ui: &mut egui::Ui, form: &mut SweepForm, unit: &str) {
    ui.checkbox(&mut form.scale_with_width, tr("Scale cross sections with width"));
    ui.checkbox(&mut form.between_spans, tr("Sweep between spans"));
    ui.checkbox(&mut form.fill_centre, tr("Fill centre of inner closed vector rails"));
    ui.horizontal(|ui| {
        ui.checkbox(&mut form.exact_height, tr("Scale to exact height"));
        ui.add_enabled_ui(form.exact_height, |ui| {
            crate::ui::number(ui, &mut form.height, 50.0);
            ui.label(unit);
        });
    });
}

/// How a component is repeated along the rail, offered when no cross section was chosen.
fn tiling_choices(ui: &mut egui::Ui, form: &mut ExtrudeForm, unit: &str) {
    ui.add_enabled_ui(form.sections.is_empty(), |ui| {
        ui.checkbox(&mut form.tile, tr("Tile components along the rail"));
        ui.add_enabled_ui(form.tile, |ui| {
            ui.horizontal(|ui| {
                ui.checkbox(&mut form.tile_exactly, tr("Exactly"));
                ui.checkbox(&mut form.tile_mirror, tr("Mirror every other copy"));
            });
            ui.horizontal(|ui| {
                ui.label(tr("Overlap"));
                crate::ui::number(ui, &mut form.overlap, 50.0);
                ui.label(unit);
            });
        });
    });
}

/// Weaving where rails cross: how far under and over, as percentages.
fn weave_choices(ui: &mut egui::Ui, form: &mut ExtrudeForm) {
    ui.checkbox(&mut form.weave, tr("Weave under / over at crossings"));
    ui.add_enabled_ui(form.weave, |ui| {
        let (mut under, mut over) = (form.under * 100.0, form.over * 100.0);
        ui.horizontal(|ui| {
            ui.label(tr("Z Under"));
            crate::ui::number(ui, &mut under, 44.0);
            ui.label("%");
            ui.label(tr("Z Over"));
            crate::ui::number(ui, &mut over, 44.0);
            ui.label("%");
        });
        form.under = under / 100.0;
        form.over = over / 100.0;
    });
}
