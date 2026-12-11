//! The sums a toolpath's depths were typed as.

use super::*;

/// The sums a toolpath's depths were typed as; empty for a plain number.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Formulas {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub start_depth: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cut_depth: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub allowance: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub flat_depth: String,
    /// A texture's Max. Cut Length, Max. Cut Depth and Stepover (`_tpdLengthFormula`, `_tpdDepthFormula`,
    /// `_tpdStepoverFormula`, read from version 4 on). Each of those is kept as a
    /// value with its smallest and largest share (`_Value`, `_MinRatio`, `_MaxRatio`), and the form
    /// shows the value as the maximum, so the sums set Burin's maximums.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub texture_length: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub texture_depth: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub stepover: String,
}

impl Formulas {
    fn texts(&self) -> [&String; 7] {
        [&self.start_depth, &self.cut_depth, &self.allowance, &self.flat_depth, &self.texture_length, &self.texture_depth, &self.stepover]
    }

    pub(super) fn is_empty(&self) -> bool {
        self.texts().iter().all(|t| t.is_empty())
    }

    /// Works each one out again, setting the value it stands for. True if any value changed; the first
    /// sum that can't be worked out is returned instead, and nothing is changed.
    pub fn apply(&self, op: &mut Op, context: &crate::base::formula::Context) -> Result<bool, crate::base::formula::FormulaError> {
        let old = [op.start_depth, op.cut_depth, op.allowance, op.flat_depth, op.tex_length[1], op.tex_cut[1], op.stepover];
        let mut values = old;
        for (text, value) in self.texts().into_iter().zip(values.iter_mut()) {
            if !text.is_empty() {
                *value = crate::base::formula::evaluate(text, context)?;
            }
        }
        [op.start_depth, op.cut_depth, op.allowance, op.flat_depth, op.tex_length[1], op.tex_cut[1], op.stepover] = values;
        Ok(values != old)
    }

    /// Whether any of them uses this variable.
    pub fn uses(&self, name: &str) -> bool {
        self.texts().iter().any(|t| crate::base::formula::uses(t, name))
    }
}
