//! `CurveFitState`: the Smooth Shapes window, and what it would make.

use crate::fit::{FitHow, FitKind};
use crate::geom::Path;
use crate::project::shapes::Smoothing;

const MM_PER_INCH: f64 = 25.4;
/// The allowed distance at the light and the strong end of the smoothing slider, in millimetres.
const LIGHTEST_MM: f64 = 0.01;
const STRONGEST_MM: f64 = 5.0;

/// The Smooth Shapes window: whether it is open, what it makes and how closely, whether sharp
/// corners stay sharp (turns of more than `corner_angle` degrees), whether lines that touch are
/// joined first, whether the result replaces the chosen shapes or comes as new ones, and the
/// preview worked out for the settings it was made with.
pub(crate) struct CurveFitState {
    pub open: bool,
    /// In millimetres, whatever the job's unit.
    tolerance_mm: f64,
    pub kind: FitKind,
    pub corners: bool,
    pub corner_angle: f64,
    pub join: bool,
    pub replace: bool,
    pub(in crate::ui::drawing) preview: Option<Preview>,
}

/// What the window would make, and of what.
pub(in crate::ui::drawing) struct Preview {
    /// The settings it was worked out with, and the shapes as they were.
    pub how: (FitHow, bool),
    pub of: Vec<(u64, Vec<Path>)>,
    pub result: Smoothing,
}

impl Default for CurveFitState {
    fn default() -> Self {
        CurveFitState {
            open: false,
            tolerance_mm: 0.05,
            kind: FitKind::Arcs,
            corners: true,
            corner_angle: 25.0,
            join: true,
            replace: true,
            preview: None,
        }
    }
}

impl CurveFitState {
    /// The allowed distance, in the job's unit.
    pub(super) fn tolerance(&self, metric: bool) -> f64 {
        if metric {
            self.tolerance_mm
        } else {
            self.tolerance_mm / MM_PER_INCH
        }
    }

    pub(super) fn set_tolerance(&mut self, to: f64, metric: bool) {
        self.tolerance_mm = (if metric { to } else { to * MM_PER_INCH }).clamp(0.001, 100.0);
    }

    /// How strongly it smooths, from 0 (light) to 100 (strong): the allowed distance on a
    /// scale where each step multiplies it by the same amount.
    pub(super) fn strength(&self) -> f64 {
        let t = (self.tolerance_mm.clamp(LIGHTEST_MM, STRONGEST_MM) / LIGHTEST_MM).ln() / (STRONGEST_MM / LIGHTEST_MM).ln();
        (t * 100.0).round()
    }

    pub(super) fn set_strength(&mut self, percent: f64) {
        let t = percent.clamp(0.0, 100.0) / 100.0;
        self.tolerance_mm = LIGHTEST_MM * (STRONGEST_MM / LIGHTEST_MM).powf(t);
    }

    /// The fit asked for, in the job's unit.
    pub(crate) fn how(&self, metric: bool) -> FitHow {
        FitHow { kind: self.kind, tol: self.tolerance(metric), corner: self.corners.then_some(self.corner_angle) }
    }
}
