//! `NextId`: the numbers shapes and pieces go by.

use serde::{Deserialize, Serialize};

/// The number the next new shape or piece goes by: each is given once.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NextId(u64);

impl NextId {
    /// A number nothing goes by yet.
    pub fn take(&mut self) -> u64 {
        self.0 += 1;
        self.0 - 1
    }
}

impl Default for NextId {
    fn default() -> Self {
        NextId(1)
    }
}
