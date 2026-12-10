//! Drawing, selecting and changing shapes: tools, rules, dimensions, pieces, guides.

use super::*;
use crate::cam::toolpath::{move_kind, Move, MoveKind};
use crate::geom::{circle, ellipse, keep_proportions, rect, turned_degrees, Path};
use crate::ui::drawing::constraints::Kind;
use crate::ui::drawing::dimhandle::Grip;
use crate::ui::drawing::edit::FilletKind;
use crate::ui::drawing::types::{DimMode, Drag, Elem};
use egui::{Key, Modifiers};
use egui_kittest::kittest::NodeT;

mod codes;
mod dimensions;
mod lines_and_pencil;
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
