//! What a code is made with, besides its text.

use crate::base::i18n::tr;
use serde::{Deserialize, Serialize};

/// How much of a square code can be spoiled and still be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Correction {
    Low,
    Medium,
    Quartile,
    High,
}

impl Correction {
    pub const ALL: [Correction; 4] = [Correction::Low, Correction::Medium, Correction::Quartile, Correction::High];

    pub fn name(self) -> &'static str {
        match self {
            Correction::Low => tr("Low (7%)"),
            Correction::Medium => tr("Medium (15%)"),
            Correction::Quartile => tr("Good (25%)"),
            Correction::High => tr("High (30%)"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CodeOptions {
    /// QR codes and those like them: at least this much; more when it makes the code no bigger.
    pub correction: Correction,
    /// QR codes: the largest version allowed, 1 (21 squares across) to 40 (177).
    pub largest_version: u8,
    /// QR codes and square Data Matrix: at least so many squares across, so that the codes of a
    /// series are all as large.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub smallest_columns: usize,
    /// Code 39 and ITF: a check digit is added at the end. The others always have theirs.
    pub check_digit: bool,
}

impl CodeOptions {
    /// The largest version of a QR code there is.
    pub const LARGEST_VERSION: u8 = 40;
}

impl Default for CodeOptions {
    fn default() -> Self {
        CodeOptions { correction: Correction::Medium, largest_version: Self::LARGEST_VERSION, smallest_columns: 0, check_digit: false }
    }
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}
