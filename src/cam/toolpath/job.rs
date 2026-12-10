//! The material a job is cut from, and the heights fast moves travel at above it. Their fields
//! are private to this file, so that the rest of the core and the program can only build them
//! through `new` and the `with_…` copies, and read them through the getters: no line elsewhere
//! changes a height in place, or holds a `&mut` to one.
//!
//! What that does not do: a `Machine` may still hold unsafe heights. It has to, because a
//! project file with such heights must open, and the form must hold them while the person types
//! the fix. `Machine::height_faults` is the one judge; `generate` asks it before making a move.

use super::HeightFault;
use serde::{Deserialize, Serialize};

/// The material: how wide, how tall, how thick.
pub struct JobSize {
    width: f64,
    height: f64,
    thickness: f64,
}

impl JobSize {
    pub const fn new(width: f64, height: f64, thickness: f64) -> JobSize {
        JobSize { width, height, thickness }
    }

    /// The same material with another thickness.
    #[cfg(test)]
    pub(super) const fn with_thickness(&self, thickness: f64) -> JobSize {
        JobSize { width: self.width, height: self.height, thickness }
    }

    pub const fn width(&self) -> f64 {
        self.width
    }

    pub const fn height(&self) -> f64 {
        self.height
    }

    /// How thick the material is: no V-carve goes deeper.
    pub const fn thickness(&self) -> f64 {
        self.thickness
    }
}

/// The heights fast moves travel at, counted from the top of the material, and where the tool
/// starts and ends. Saved in projects and settings under these field names.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Machine {
    safe_z: f64,
    home: [f64; 3],
    /// Fast moves come down to this height above the material before cutting.
    #[serde(default = "default_plunge_gap")]
    plunge_gap: f64,
    /// Space left above the model's highest point.
    #[serde(default)]
    gap_above: f64,
    /// When set, the model sits this far above the bottom of the material instead.
    #[serde(default)]
    gap_below: Option<f64>,
}

impl Machine {
    /// Heights as given, safe or not (see `height_faults`), with the 3D model's highest point at
    /// the top of the material.
    pub const fn new(safe_z: f64, home: [f64; 3], plunge_gap: f64) -> Machine {
        Machine { safe_z, home, plunge_gap, gap_above: 0.0, gap_below: None }
    }

    /// The same machine with another clearance height.
    pub const fn with_safe_z(self, safe_z: f64) -> Machine {
        Machine { safe_z, ..self }
    }

    /// The same machine starting and ending elsewhere.
    pub const fn with_home(self, home: [f64; 3]) -> Machine {
        Machine { home, ..self }
    }

    pub const fn with_plunge_gap(self, plunge_gap: f64) -> Machine {
        Machine { plunge_gap, ..self }
    }

    pub const fn with_gap_above(self, gap_above: f64) -> Machine {
        Machine { gap_above, ..self }
    }

    pub const fn with_gap_below(self, gap_below: Option<f64>) -> Machine {
        Machine { gap_below, ..self }
    }

    /// The clearance height: fast moves across the material travel at it.
    pub const fn safe_z(&self) -> f64 {
        self.safe_z
    }

    /// Where the tool starts and ends.
    pub const fn home(&self) -> [f64; 3] {
        self.home
    }

    /// Fast moves come down to this height above the material before cutting.
    pub const fn plunge_gap(&self) -> f64 {
        self.plunge_gap
    }

    /// Space left above the model's highest point.
    pub const fn gap_above(&self) -> f64 {
        self.gap_above
    }

    /// When set, the model sits this far above the bottom of the material instead.
    pub const fn gap_below(&self) -> Option<f64> {
        self.gap_below
    }

    /// Everything wrong with the heights fast moves travel at; empty when they are safe. No
    /// toolpath is made while there is any: its fast moves would go through the material. The
    /// one rule, for the core and for the checks shown before saving.
    pub fn height_faults(&self) -> Vec<HeightFault> {
        let numbers =
            [self.safe_z, self.home[0], self.home[1], self.home[2], self.plunge_gap, self.gap_above, self.gap_below.unwrap_or(0.0)];
        if !numbers.iter().all(|v| v.is_finite()) {
            return vec![HeightFault::Impossible];
        }
        let mut faults = Vec::new();
        if self.safe_z <= 0.0 {
            faults.push(HeightFault::ClearanceInMaterial);
        }
        if self.home[2] < self.safe_z {
            faults.push(HeightFault::HomeBelowClearance);
        }
        faults
    }

    /// Where the model's height 0 sits, as a distance below the material's top.
    pub fn model_top(&self, thickness: f64, highest: f64) -> f64 {
        match self.gap_below {
            Some(gap) => thickness - gap,
            None => highest + self.gap_above,
        }
    }
}

fn default_plunge_gap() -> f64 {
    0.2
}
