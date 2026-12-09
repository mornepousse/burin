//! The Curve Fit Vectors window (Edit menu): its settings, a preview, and replacing the chosen
//! shapes. The fitting itself is in fit.rs.

use crate::app::*;
use crate::fit::{fitted_with, FitKind};
use crate::geom::Path;
use crate::i18n::tr;
use egui::{Align2, RichText};

/// The Fit Curves window: whether it is open, what the fit makes and how closely, whether sharp
/// corners stay sharp (turns of more than `corner_angle` degrees), whether the result replaces the
/// chosen shapes or comes as new ones, and the preview worked out for the settings it was made with.
pub struct CurveFitState {
    pub open: bool,
    pub tolerance: f64,
    pub kind: crate::fit::FitKind,
    pub corners: bool,
    pub corner_angle: f64,
    pub replace: bool,
    pub preview: Option<(String, Vec<Path>)>,
}

impl Default for CurveFitState {
    fn default() -> Self {
        CurveFitState {
            open: false,
            tolerance: 0.01,
            kind: crate::fit::FitKind::Arcs,
            corners: true,
            corner_angle: 60.0,
            replace: false,
            preview: None,
        }
    }
}

impl App {
    /// The shapes the fit would make of the chosen ones, as the window's settings are now.
    pub(crate) fn curve_fit_results(&self) -> Vec<(u64, Vec<Path>)> {
        let corners = self.curve_fit.corners.then_some(self.curve_fit.corner_angle);
        self.doc
            .vectors
            .iter()
            .filter(|v| self.selected.contains(&v.id))
            .map(|v| (v.id, v.paths.iter().map(|p| fitted_with(p, self.curve_fit.tolerance, self.curve_fit.kind, corners)).collect()))
            .collect()
    }

    pub(crate) fn curve_fit_window(&mut self, ctx: &egui::Context) {
        if !self.curve_fit.open {
            self.curve_fit.preview = None;
            return;
        }
        let mut open = true;
        let mut apply = false;
        let unit = self.doc.job.unit();
        egui::Window::new(tr("Curve Fit Vectors")).id(egui::Id::unique("curve-fit")).open(&mut open).collapsible(false).resizable(false).default_width(360.0).pivot(Align2::CENTER_CENTER).default_pos(ctx.content_rect().center()).show(ctx, |ui| {
            ui.label(RichText::new(tr("Fits the selected shapes with arcs, smooth curves or straight lines, kept within the tolerance. The result shows on the sheet before you apply it.")).color(crate::theme::MUTED()));
            ui.add_space(4.0);
            ui.label(RichText::new(tr("Fit with")).strong());
            for (kind, label) in [(FitKind::Arcs, tr("Circular arcs")), (FitKind::Bezier, tr("Smooth curves")), (FitKind::Lines, tr("Straight lines"))] {
                ui.radio_value(&mut self.curve_fit.kind, kind, label);
            }
            ui.horizontal(|ui| {
                ui.label(tr("Tolerance"));
                if crate::ui::number(ui, &mut self.curve_fit.tolerance, 60.0) {
                    self.curve_fit.tolerance = self.curve_fit.tolerance.clamp(0.0001, 100.0);
                }
                ui.label(unit);
            });
            ui.checkbox(&mut self.curve_fit.corners, tr("Keep sharp corners"));
            ui.add_enabled_ui(self.curve_fit.corners, |ui| {
                ui.horizontal(|ui| {
                    ui.label(tr("Turning more than"));
                    if crate::ui::number(ui, &mut self.curve_fit.corner_angle, 46.0) {
                        self.curve_fit.corner_angle = self.curve_fit.corner_angle.clamp(1.0, 179.0);
                    }
                    ui.label(tr("degrees"));
                });
            });
            ui.checkbox(&mut self.curve_fit.replace, tr("Replace the selected shapes"));
            if ui.add_enabled(!self.selected.is_empty(), egui::Button::new(tr("Apply"))).clicked() {
                apply = true;
            }
        });
        // What it would make, kept while nothing changes.
        let key = format!(
            "{:?}{}{:?}{}{}",
            self.selected, self.curve_fit.tolerance, self.curve_fit.kind, self.curve_fit.corners, self.curve_fit.corner_angle
        );
        if self.curve_fit.preview.as_ref().is_none_or(|(k, _)| *k != key) {
            let shown = self.curve_fit_results().into_iter().flat_map(|(_, p)| p).collect();
            self.curve_fit.preview = Some((key, shown));
        }
        if apply {
            self.checkpoint();
            let results = self.curve_fit_results();
            let before: usize = self
                .doc
                .vectors
                .iter()
                .filter(|v| self.selected.contains(&v.id))
                .map(|v| v.paths.iter().map(|p| p.pts.len()).sum::<usize>())
                .sum();
            let after: usize = results.iter().map(|(_, p)| p.iter().map(|q| q.pts.len()).sum::<usize>()).sum();
            if self.curve_fit.replace {
                for (id, paths) in results {
                    if let Some(v) = self.doc.vectors.iter_mut().find(|v| v.id == id) {
                        v.paths = paths;
                        v.prim = Prim::Free;
                    }
                }
            } else {
                let mut made = Vec::new();
                for (id, paths) in results {
                    let layer = self.doc.vectors.iter().find(|v| v.id == id).map_or(self.doc.active_layer, |v| v.layer);
                    let new = self.doc.add_vector(paths, Prim::Free);
                    if let Some(v) = self.doc.vectors.iter_mut().find(|v| v.id == new) {
                        v.layer = layer;
                    }
                    made.push(new);
                }
                self.selected = made;
            }
            self.curve_fit.preview = None;
            self.status = tf!("Fitted: {} points before, {} now.", before, after);
            self.note_changed_shapes();
        }
        self.curve_fit.open = open;
    }
}
