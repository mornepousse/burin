//! The interface itself: menus, keys, panels, languages and the look.

use super::*;
use crate::project::DrawKind;
use crate::ui::app::{LeftForm, LeftTab, Tiling, Tool2};
use crate::ui::keys::Action;
use egui::{Key, Modifiers};

mod closing_forms;
mod keys;
mod languages;
mod menus_and_panels;
mod side_panels;
