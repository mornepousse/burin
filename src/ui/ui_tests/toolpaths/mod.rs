//! Toolpaths: their forms, calculating them, the moves and the machine files they make.

use super::*;
use crate::cam::toolpath::{Move, OpKind, RampKind, StartAt};
use crate::geom::Path;
use crate::import::crv3d::tests::{material, sample, sample_compound};
use crate::ui::toolpaths::recalc::{Finish, Message};
use crate::ui::{allowance_says, AllowanceOn};
use egui::{Event, Key, Modifiers};

mod background;
mod codes;
mod depth_warnings;
mod forms;
mod groups;
mod merging;
mod pieces_held;
mod profile;
mod project_moves;
mod recalculate;
