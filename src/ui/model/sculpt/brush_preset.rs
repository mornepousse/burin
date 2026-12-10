//! A brush's settings under a name: Burin's own and those the person keeps.

use super::sculpt_tool::SculptMode::{Lower, Normal};
use super::sculpt_tool::{SculptMode, SculptTool};
use crate::i18n::tr;
use serde::{Deserialize, Serialize};

/// The file the person's own brushes are kept in, among the settings.
pub(super) const BRUSHES_FILE: &str = "brushes.json";

/// The settings of a brush kept under a name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct BrushPreset {
    pub name: String,
    pub tool: SculptTool,
    /// Its diameter, as a share of the job's smaller side, so it suits any job.
    pub size: f64,
    pub strength: f64,
    pub smoothness: f64,
    pub mode: SculptMode,
}

/// The brushes that are always there.
pub(super) fn own_presets() -> Vec<(&'static str, BrushPreset)> {
    let one = |name: &'static str, tool, size, strength, smoothness, mode| {
        (name, BrushPreset { name: name.into(), tool, size, strength, smoothness, mode })
    };
    vec![
        one(tr("Even out softly"), SculptTool::Smooth, 0.2, 0.25, 1.0, Normal),
        one(tr("Fine touch-up"), SculptTool::Smooth, 0.03, 0.6, 0.5, Normal),
        one(tr("Wear the bumps down"), SculptTool::Smooth, 0.08, 0.7, 0.6, Lower),
        one(tr("Build up gently"), SculptTool::Deposit, 0.12, 0.25, 1.0, Normal),
        one(tr("Carve a fine line"), SculptTool::Remove, 0.02, 0.8, 0.3, Normal),
    ]
}
