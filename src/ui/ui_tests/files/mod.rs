//! Files: projects, imports, saving, backups, crash reports and machine set-up.

use super::damage::{as_text, survives, survives_some};
use super::*;
use crate::cam::postp::PostDef;
use crate::cam::toolpath::{self, blank_op, default_tools, generate, JobSize, Move, OpKind, Side};
use crate::geom::{rect, Path};
use crate::model3d::crv3d::tests::{material, sample};
use crate::ui::form_types::Leave;
use crate::ui::toolpaths::tool_list::{group_paths, move_group};
use egui_kittest::kittest::NodeT;
use std::io::{Read, Write};

mod backups_and_reports;
mod damaged;
mod imports;
mod machine_files;
mod post_processors;
mod projects;
mod saved_jobs_rows;
mod saved_jobs_series;
mod saved_jobs_vcarve;
mod solids;
mod templates_and_printing;
mod tool_list;
