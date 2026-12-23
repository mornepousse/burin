//! Drawing, selecting and changing shapes: tools, rules, dimensions, pieces, guides.

use super::*;
use crate::cam::toolpath::{move_kind, Move, MoveKind};
use crate::geom::{circle, ellipse, keep_proportions, rect, turned_degrees, FilletKind, Path};
use crate::project::constraints::{DimMode, Kind};
use crate::project::Elem;
use crate::ui::drawing::dimhandle::Grip;
use crate::ui::drawing::types::Drag;
use egui::{Key, Modifiers};
use egui_kittest::kittest::NodeT;

mod box_maker;
mod butterfly_keys;
mod codes;
mod dimensions;
mod keep_proportions;
mod lines_and_pencil;
mod makers;
mod makers_common;
mod makers_crate;
mod makers_list;
mod makers_reliefs;
mod missing_fonts;
mod moving;
mod nodes;
mod pieces;
mod placing;
mod rules;
mod selection;
mod shape_forms;
mod sheet;
mod smoothing;
mod snapping_and_guides;
mod text;
mod transforms;
mod trim_and_fillet;
