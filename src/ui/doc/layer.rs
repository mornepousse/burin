//! `Layer`: a named layer of the drawing.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(in crate::ui) struct Layer {
    pub name: String,
    pub visible: bool,
    #[serde(default = "default_layer_colour")]
    pub color: [u8; 3],
    #[serde(default)]
    pub locked: bool,
}

impl Layer {
    pub(in crate::ui) fn named(name: &str) -> Layer {
        Layer { name: name.into(), visible: true, color: default_layer_colour(), locked: false }
    }
}

fn default_layer_colour() -> [u8; 3] {
    [24, 26, 30]
}
