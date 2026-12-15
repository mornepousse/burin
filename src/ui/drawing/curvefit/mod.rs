//! The Smooth Shapes window: short straight lines that stand for a curve made arcs and curves
//! again. Its settings, what it would make shown on the sheet, and putting that in place of the
//! chosen shapes. The fitting itself is in the core's fit/.

use crate::fit::FitKind;
use crate::i18n::tr;
use crate::project::Units;
use crate::ui::app::*;
use crate::ui::dialog::FitsTheScreen;
use crate::ui::icons::Icon;
use crate::ui::{dialog, theme};
use egui::{vec2, RichText, Sense};
pub(crate) use state::CurveFitState;

pub(in crate::ui::drawing) mod smoothing;
mod state;

impl CurveFitState {
    /// Opens the window, on the drawing.
    pub(in crate::ui) fn open_curve_fit(&mut self, layout: &mut WindowLayout) {
        layout.show_drawing();
        self.open = true;
    }

    /// What to make, how far it may pass from the shape, the corners kept, and what becomes of the shapes.
    fn curve_fit_settings(&mut self, work: &Work, ui: &mut egui::Ui) {
        ui.label(
            RichText::new(tr("Short straight lines that stand for a curve become true arcs and curves again; straight sides and corners stay. The result shows in pink on the sheet before you apply it."))
                .color(theme::MUTED()),
        );
        ui.add_space(4.0);
        for (kind, icon, label) in [
            (FitKind::Arcs, Icon::Arc, tr("Arcs and straight lines")),
            (FitKind::Bezier, Icon::Curve, tr("Smooth curves and straight lines")),
            (FitKind::Lines, Icon::Lines, tr("Straight lines only")),
        ] {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                crate::ui::icons::paint(ui.painter(), r, icon, true);
                ui.radio_value(&mut self.kind, kind, label);
            });
        }
        let metric = work.doc.job.units == Units::Mm;
        ui.horizontal(|ui| {
            ui.label(tr("Smoothing"));
            ui.label(RichText::new(tr("light")).color(theme::MUTED()));
            let mut strength = self.strength();
            if ui.add(egui::Slider::new(&mut strength, 0.0..=100.0).show_value(false)).changed() {
                self.set_strength(strength);
            }
            ui.label(RichText::new(tr("strong")).color(theme::MUTED()));
        });
        ui.horizontal(|ui| {
            ui.label(tr("Allowed distance"))
                .on_hover_text(tr("How far from the points of the shape the result may pass. Larger smooths more."));
            let mut shown = self.tolerance(metric);
            if crate::ui::number(ui, &mut shown, 60.0) {
                self.set_tolerance(shown, metric);
            }
            ui.label(work.doc.job.unit());
        });
        ui.checkbox(&mut self.corners, tr("Keep sharp corners"));
        ui.add_enabled_ui(self.corners, |ui| {
            ui.horizontal(|ui| {
                ui.label(tr("Turning more than"));
                if crate::ui::number(ui, &mut self.corner_angle, 46.0) {
                    self.corner_angle = self.corner_angle.clamp(1.0, 179.0);
                }
                ui.label(tr("degrees"));
            });
        });
        ui.checkbox(&mut self.join, tr("First join the lines that touch"))
            .on_hover_text(tr("A drawing often comes in as separate little lines, each a shape of its own."));
        ui.checkbox(&mut self.replace, tr("Replace the selected shapes"));
    }

    /// What it would come to, in words. Whether there is anything to do.
    fn smoothing_result(&self, work: &Work, ui: &mut egui::Ui) -> bool {
        let Some(result) = self.preview.as_ref().map(|p| &p.result) else { return false };
        let some = !result.shapes.is_empty();
        if some {
            ui.label(RichText::new(tf!("{} points before, {} now.", result.before, result.after)).strong());
            let far = crate::cam::toolpath::trim((result.gap * 1000.0).ceil() / 1000.0);
            ui.label(tf!("At most {} {} from the lines there were.", far, work.doc.job.unit()));
            if result.gap > 1.1 * self.tolerance(work.doc.job.units == Units::Mm) {
                let why = tr("More than the allowed distance: between the points, a curve bulges out from the straight lines.");
                ui.label(RichText::new(why).color(theme::MUTED()));
            }
        } else if work.selection.shapes.is_empty() {
            ui.label(tr("Select the shapes to smooth."));
        } else {
            ui.label(tr("Nothing to smooth: these shapes have no short lines in a curve."));
        }
        if some && result.left > 0 {
            ui.label(
                RichText::new(tn!(result.left, "{} of the shapes stays as it is.", "{} of the shapes stay as they are.", result.left))
                    .color(theme::MUTED()),
            );
        }
        some
    }
}

impl App {
    pub(crate) fn curve_fit_window(&mut self, ctx: &egui::Context) {
        if !self.shape_windows.curve_fit.open {
            self.shape_windows.curve_fit.preview = None;
            return;
        }
        self.shape_windows.curve_fit.refresh_smoothing(&self.work);
        let mut open = true;
        let mut apply = false;
        dialog::tool_window(ctx, tr("Smooth Shapes"), "curve-fit", &mut open).default_width(360.0).show_fitting(ctx, |ui| {
            self.shape_windows.curve_fit.curve_fit_settings(&self.work, ui);
            ui.add_space(6.0);
            let some = self.shape_windows.curve_fit.smoothing_result(&self.work, ui);
            ui.add_space(4.0);
            apply = ui.add_enabled(some, egui::Button::new(tr("Apply"))).clicked();
        });
        if apply {
            self.apply_smoothing();
        }
        self.shape_windows.curve_fit.open = open;
    }

    /// Puts what smoothing makes in place of the chosen shapes, or beside them.
    pub(crate) fn apply_smoothing(&mut self) {
        if self.shape_windows.curve_fit.put_smoothing(&mut self.work) {
            self.machining.note_changed_shapes(&mut self.work, &self.drawing);
        }
    }
}
