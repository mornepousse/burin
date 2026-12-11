//! `OutputChoices`: how the machine files of pieces are written, kept between sessions.

use super::*;
use crate::cam::toolpath::{self};

/// The machine file choices kept from one session to the next: slowing in tight corners and the
/// LinuxCNC corner tolerance. Burin's own, as those options are.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(in crate::ui) struct OutputChoices {
    pub corner_slow: bool,
    pub corner_share: f64,
    pub blend: bool,
    pub blend_mm: f64,
}

impl OutputChoices {
    /// Read from their file's text; anything unreadable, or out of range, is as at first.
    pub(super) fn from_text(text: &str) -> Self {
        let mut c: OutputChoices = serde_json::from_str(text).unwrap_or_default();
        let d = OutputChoices::default();
        if !(0.05..=1.0).contains(&c.corner_share) {
            c.corner_share = d.corner_share;
        }
        if !(0.001..=1.0).contains(&c.blend_mm) {
            c.blend_mm = d.blend_mm;
        }
        c
    }

    pub(in crate::ui) fn load() -> Self {
        crate::ui::settings::read("output-choices.json").map_or_else(OutputChoices::default, |t| OutputChoices::from_text(&t))
    }

    pub(in crate::ui) fn save(&self) {
        crate::ui::settings::write_json("output-choices.json", self);
    }
}

impl Default for OutputChoices {
    fn default() -> Self {
        OutputChoices {
            corner_slow: false,
            corner_share: toolpath::CORNER_RATE_SHARE,
            blend: false,
            blend_mm: toolpath::BLEND_TOLERANCE_MM,
        }
    }
}

impl App {
    /// The machine file choices as they are now, to be kept.
    pub(in crate::ui) fn output_choices(&self) -> OutputChoices {
        OutputChoices {
            corner_slow: self.machining.output.corner_slow,
            corner_share: self.machining.output.corner_share,
            blend: self.machining.output.blend,
            blend_mm: self.machining.output.blend_mm,
        }
    }
}

/// Whether all the visible toolpaths go to one file, as it was left last time.
pub(in crate::ui) fn load_one_file() -> bool {
    crate::ui::settings::read("output-visible.txt").is_none_or(|s| s.trim() != "0")
}

pub(in crate::ui) fn save_one_file(one_file: bool) {
    crate::ui::settings::write("output-visible.txt", if one_file { "1" } else { "0" });
}
