//! The Two Rail Sweep and Extrude and Weave windows (Model > Create Component): choosing the
//! rails and sections, and adding the component made. The shapes are worked out in sweep.rs.

use crate::geom::Path;
use crate::i18n::tr;
use crate::model3d::relief::{Combine, Component, Grid, Profile};
use crate::model3d::sweep::*;
use crate::ui::app::App;
use crate::ui::dialog;

/// Model > Create Component > Two Rail Sweep.
pub(crate) const TWO_RAIL_SWEEP_COMMAND: u32 = 33179;

/// Model > Create Component > Extrude and Weave. Its form shares its choices with the
/// two-rail sweep and keeps, with their starting values: square corners on, tile components on,
/// tile components exactly on, tile mirror off, component overlap 0, weave off, weave add base off, and the
/// weave's under and over scales 0.7 and 1.3 (and the same for the add base variants).
pub(crate) const EXTRUDE_COMMAND: u32 = 33607;

impl App {
    pub(crate) fn open_two_rail_sweep(&mut self) {
        let mut form = SweepForm::default();
        self.sweep_use_selection(&mut form);
        self.model3d.model_tools.sweep = Some(form);
    }

    /// The first two chosen shapes are the rails, in the order they were chosen; the other open
    /// ones are the cross sections.
    fn sweep_use_selection(&mut self, form: &mut SweepForm) {
        let chosen: Vec<u64> = self.work.selection.shapes.clone();
        form.rails = chosen.iter().take(2).copied().collect();
        form.sections = chosen
            .iter()
            .skip(2)
            .copied()
            .filter(|id| self.work.doc.vectors.iter().any(|v| v.id == *id && v.paths.first().is_some_and(|p| !p.closed)))
            .collect();
    }

    fn first_path(&self, id: u64) -> Option<Path> {
        self.work.doc.vectors.iter().find(|v| v.id == id).and_then(|v| v.paths.first().cloned())
    }

    /// Makes the swept component, combining by Add. Rails come in left and right pairs, in the
    /// order chosen (an odd number is refused; each pair is
    /// marked left 1 and right 2 and pointed at each other). Every pair is swept with the same cross
    /// sections, and where two sweeps meet the higher wins.
    pub(crate) fn two_rail_sweep(&mut self, form: &SweepForm) -> bool {
        if form.rails.len() < 2 {
            self.work.notices.message = Some(tr("Choose two or more vectors as rails, in left and right pairs, in order.").into());
            return false;
        }
        if form.rails.len() % 2 == 1 {
            self.work.notices.message = Some(tr("Rails go in left and right pairs, in order: choose an even number of them.").into());
            return false;
        }
        let pairs: Vec<(Path, Path)> =
            form.rails.chunks(2).filter_map(|c| Some((self.first_path(c[0])?, self.first_path(c[1])?))).collect();
        if pairs.is_empty() {
            self.work.notices.message = Some(tr("Choose two or more vectors as rails, in left and right pairs, in order.").into());
            return false;
        }
        let sections: Vec<Path> = form.sections.iter().filter_map(|id| self.first_path(*id)).collect();
        if sections.is_empty() {
            self.work.notices.message =
                Some(tr("No cross section is attached to the rails: choose an open vector as the cross section, last.").into());
            return false;
        }
        let j = &self.work.doc.job;
        let like = Grid::new(j.width, j.height, j.points(), 0.0);
        let Some(grid) = highest_of_sweeps(&pairs, &sections, form, &like) else { return false };
        let Some((surface, top)) = crate::ui::model::modeltools::surface_from(&grid) else {
            self.work.notices.message = Some(tr("Failed to create sweep shape data").into());
            return false;
        };
        self.work.checkpoint();
        let paths = crate::ui::model::modeltools::outline_of(&grid);
        self.work.doc.components.push(Component {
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
        self.work.selection.component = Some(self.work.doc.components.len() - 1);
        self.work.model_dirty = true;
        self.model3d.carve.sim = None;
        self.work.dirty = true;
        true
    }

    pub(crate) fn sweep_window(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.model3d.model_tools.sweep.take() else { return };
        let mut open = true;
        let (mut apply, mut close, mut use_selection, mut add_pair) = (false, false, false, false);
        let unit = self.work.doc.job.unit();
        dialog::tool_window_at(
            tr("Two Rail Sweep"),
            "two-rail-sweep",
            &mut open,
            egui::Align2::LEFT_TOP,
            ctx.content_rect().left_top() + egui::vec2(260.0, 90.0),
        )
        .show(ctx, |ui| {
            ui.set_max_width(300.0);
            ui.label(
                egui::RichText::new(tr("Choose the two rails first, then the open cross sections, and click Use Selection."))
                    .size(12.0)
                    .color(crate::ui::theme::MUTED()),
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
                apply = ui.button(tr("Apply")).clicked();
                close = ui.button(tr("Close")).clicked();
            });
        });
        if use_selection {
            self.sweep_use_selection(&mut form);
        }
        if add_pair {
            if self.work.selection.shapes.len() == 2 && form.rails.len() % 2 == 0 {
                form.rails.extend_from_slice(&self.work.selection.shapes);
            } else {
                self.work.notices.message = Some(tr("Choose exactly two shapes: the left rail, then the right one.").into());
            }
        }
        if apply {
            self.two_rail_sweep(&form);
        }
        self.model3d.model_tools.sweep = if close || !open { None } else { Some(form) };
    }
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

impl App {
    pub(crate) fn open_extrude(&mut self) {
        let mut form = ExtrudeForm::default();
        self.extrude_use_selection(&mut form);
        self.model3d.model_tools.extrude = Some(form);
    }

    /// The last chosen shape is the cross section, when it's open; every one chosen before it is a rail.
    fn extrude_use_selection(&mut self, form: &mut ExtrudeForm) {
        let chosen = self.work.selection.shapes.clone();
        let open = |id: &u64| self.work.doc.vectors.iter().any(|v| v.id == *id && v.paths.first().is_some_and(|p| !p.closed));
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
    fn rail_paths(&self, id: u64) -> Vec<Path> {
        let Some(v) = self.work.doc.vectors.iter().find(|v| v.id == id) else { return Vec::new() };
        v.paths.iter().filter(|p| Rail::new(p).length() > 0.0).cloned().collect()
    }

    pub(crate) fn extrude(&mut self, form: &ExtrudeForm) -> bool {
        let rails: Vec<Path> = form.rails.iter().flat_map(|id| self.rail_paths(*id)).collect();
        let sections: Vec<Path> = form.sections.iter().filter_map(|id| self.first_path(*id)).collect();
        // The checks, in order: rails first, then a cross
        // section.
        if rails.is_empty() {
            self.work.notices.message = Some(tr("Choose one or more vectors as rails.").into());
            return false;
        }
        // With no cross section the one chosen component is used instead.
        let piece = if sections.is_empty() {
            let j = &self.work.doc.job;
            // Half the model's spacing: four times the points.
            let points = (j.points() as f64 / (COMPONENT_SECTION_SAMPLING * COMPONENT_SECTION_SAMPLING)) as usize;
            let sampled = |c: usize| crate::model3d::relief::component_height(&self.work.doc.components[c], j.width, j.height, points);
            match self.work.selection.component.filter(|c| *c < self.work.doc.components.len()).and_then(|c| Piece::from_grid(sampled(c))) {
                Some(p) => Some(p),
                None => {
                    self.work.notices.message =
                        Some(tr("No cross section is attached to the rails: choose an open vector as the cross section, last.").into());
                    return false;
                }
            }
        } else {
            None
        };
        let j = &self.work.doc.job;
        let like = Grid::new(j.width, j.height, j.points(), 0.0);
        let Some(grid) = extrude_with(&rails, &sections, piece.as_ref(), form, &like) else { return false };
        let Some((surface, top)) = crate::ui::model::modeltools::surface_from(&grid) else {
            self.work.notices.message = Some(tr("Failed to create sweep shape data").into());
            return false;
        };
        self.work.checkpoint();
        let paths = crate::ui::model::modeltools::outline_of(&grid);
        self.work.doc.components.push(Component {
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
            self.work.selection.component = Some(self.work.doc.components.len() - 1);
        }
        self.work.model_dirty = true;
        self.model3d.carve.sim = None;
        self.work.dirty = true;
        true
    }

    pub(crate) fn extrude_window(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.model3d.model_tools.extrude.take() else { return };
        let mut open = true;
        let (mut apply, mut close, mut use_selection) = (false, false, false);
        let unit = self.work.doc.job.unit();
        dialog::tool_window_at(
            tr("Extrude and Weave"),
            "extrude-weave",
            &mut open,
            egui::Align2::LEFT_TOP,
            ctx.content_rect().left_top() + egui::vec2(260.0, 90.0),
        )
        .show(ctx, |ui| {
            ui.set_max_width(300.0);
            ui.label(
                egui::RichText::new(tr("Choose the rails first, then the open cross section last, and click Use Selection."))
                    .size(12.0)
                    .color(crate::ui::theme::MUTED()),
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
                self.component_as_cross_section(ui);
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
                apply = ui.button(tr("Apply")).clicked();
                close = ui.button(tr("Close")).clicked();
            });
        });
        if use_selection {
            self.extrude_use_selection(&mut form);
        }
        if apply {
            self.extrude(&form);
        }
        self.model3d.model_tools.extrude = if close || !open { None } else { Some(form) };
    }

    /// Says which component stands in for the cross section, when no open shape was chosen as one.
    fn component_as_cross_section(&self, ui: &mut egui::Ui) {
        let name = self.work.selection.component.and_then(|c| self.work.doc.components.get(c)).map(|c| c.name.clone());
        ui.label(
            egui::RichText::new(match name {
                Some(n) => tf!("Cross section: the component {}", n),
                None => tr("Without an open cross section, the chosen component is used.").to_string(),
            })
            .size(12.0)
            .color(crate::ui::theme::MUTED()),
        );
    }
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
