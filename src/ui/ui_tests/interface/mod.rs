//! The interface itself: menus, keys, panels, languages and the look.

use super::*;
use crate::ui::app::{DrawKind, LeftForm, LeftTab, Tiling, Tool2};
use crate::ui::keys::Action;
use egui::{Key, Modifiers};

mod keys;
mod languages;
mod menus_and_panels;
mod side_panels;
