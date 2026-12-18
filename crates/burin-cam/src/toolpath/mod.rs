//! Cutting paths: turns shapes and the 3D model into machine moves, and moves into G-code.

use crate::arcs::{fit_arcs, Step};
use burin_geometry::geom::{bbox, inside_even_odd, signed_area, Field, Path, P};
use burin_model3d::relief::{tool_surface, Grid, ToolKind};
pub use cuts::*;
use depths::*;
pub use depths::{deepest_cut_in, pass_list, passes_for, passes_with_last};
use emit::*;
pub use formulas::Formulas;
pub use height_fault::HeightFault;
pub use held::{cuts_free, ends_where_held, Held};
pub use in_material::{every_shape_outside, none_in_material, shapes_outside, sticks_out};
pub use job::{JobSize, Machine};
use leads::*;
use model::*;
pub use moves::{deepest_move, route_in_file, working_moves, Move};
pub use op::{blank_op, Op};
pub use op_kind::OpKind;
pub use ops::*;
pub use order::order_of_shapes;
use order::*;
pub use order_choices::OrderChoices;
pub use output::*;
use pocket::*;
use profile::*;
use regions::*;
use rings::*;
pub use route::*;
use serde::{Deserialize, Serialize};
use std::fmt::Write;
pub use tool::{default_tools, Tool};
pub use types::{Boundary, FluteEnds, Order, ProfilePass, RampKind, Side, StartAt};
pub use vcarve::*;
pub use vector_filter::VectorFilter;
pub use work_order::{order_bytes, result_of_bytes, run_order_bytes};

// Each kind of cut in a file of its own; what they share stays here.
mod cuts;
mod depths;
mod emit;
mod formulas;
mod height_fault;
mod held;
mod in_material;
mod job;
mod leads;
mod model;
mod moves;
mod op;
mod op_kind;
mod ops;
mod order;
mod order_choices;
mod output;
mod pocket;
mod profile;
mod regions;
mod rings;
mod route;
mod tool;
mod types;
mod vcarve;
mod vector_filter;
mod work_order;

/// A thousandth of a millimetre.
pub const SAME_SPOT_MM: f64 = 0.001;

/// The tolerance a toolpath works to: the default,
/// the same for 2D, 3D and V-Carve toolpaths, 0.0003937 inch, which is 0.01 mm (kept within
/// 0.00004 and 0.02 inch when read back). The saved
/// test job has it (0.010 mm).
const DEFAULT_TOLERANCE_INCH: f64 = 0.00039370078740000005;

/// The menu command that switches the drawing of plunges on and off.
pub const DRAW_PLUNGES_COMMAND: u32 = 32907;
/// The menu command that switches the drawing of retracts on and off.
pub const DRAW_RETRACTS_COMMAND: u32 = 32908;
/// Draw join moves, in purple (colour `0x800080`).
pub const DRAW_JOINS_COMMAND: u32 = 33776;

pub fn trim(v: f64) -> String {
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0');
    if s.ends_with('.') {
        format!("{s}0")
    } else {
        s.to_string()
    }
}

/// Builds the moves of a cutting path, leaving out the shapes outside the material; returns an
/// explanation when it can't be made.
pub fn generate(op: &Op, machine: Machine, job: &JobSize, model: Option<&Grid>) -> Result<Vec<Move>, String> {
    refuse_bad_numbers(op, &machine)?;
    // Shapes outside the material are left out; they stay on the toolpath for when it grows.
    let kept = in_material::within_material(op, job)?;
    let op: &Op = &kept;
    refuse_bad_selection(op, model)?;
    refuse_bad_kind_settings(op)?;
    let top = model.map_or(0.0, |g| machine.model_top(job.thickness(), g.max() as f64));
    let project = if op.project && !op.kind.uses_model() { model } else { None };
    let same_spot = if op.tool.metric { SAME_SPOT_MM } else { SAME_SPOT_MM / 25.4 };
    let mut e = Emit { moves: Vec::new(), m: machine, project, top, same_spot };
    let home = machine.home();
    e.rapid(home);
    match op.kind {
        OpKind::Profile => profile_like(&mut e, op, op.side, job),
        OpKind::Engrave => engrave(&mut e, op),
        OpKind::Pocket => pocket(&mut e, op),
        OpKind::Drill => drill(&mut e, op),
        OpKind::VCarve | OpKind::Prism => vcarve(&mut e, op, job),
        OpKind::Texture => texture(&mut e, op, job),
        OpKind::Moulding => moulding(&mut e, op),
        OpKind::Flute => flute(&mut e, op),
        OpKind::Chamfer => chamfer(&mut e, op),
        OpKind::Thread => thread(&mut e, op)?,
        OpKind::Photo => photo(&mut e, op, model)?,
        OpKind::Rough3D | OpKind::Finish3D => {
            // Checked above: a toolpath that works from the model has one.
            if let Some(model) = model {
                machine_model(&mut e, op, model, top, job)
            }
        }
    }
    e.retract();
    e.rapid(home);
    if !e.moves.iter().any(|m| !m.rapid) {
        return Err(tf!("No path fits: the {} is too wide for these shapes.", op.tool.label().to_lowercase()));
    }
    Ok(e.moves)
}

/// Says why not when the toolpath's numbers, its heights, its tool's or its stepover and tabs can't be cut with.
fn refuse_bad_numbers(op: &Op, machine: &Machine) -> Result<(), String> {
    if !op.paths.iter().all(|p| burin_geometry::geom::sane(&p.pts)) || !op.sane_settings() {
        return Err(burin_base::i18n::tr("This toolpath has impossible numbers: the file may be damaged.").into());
    }
    if let Some(fault) = machine.height_faults().first() {
        return Err(fault.text().into());
    }
    if op.tool.dia <= 0.0 {
        return Err(burin_base::i18n::tr("The tool's diameter must be more than zero.").into());
    }
    if op.tool.feed <= 0.0 || op.tool.plunge <= 0.0 {
        return Err(burin_base::i18n::tr("The tool's feed and plunge rates must be more than zero.").into());
    }
    if op.tool.rpm < 0.0 {
        return Err(burin_base::i18n::tr("The tool's spindle speed can't be below zero.").into());
    }
    if op.kind == OpKind::Pocket && (step_of(op) <= 0.0 || step_of(op) > op.tool.dia) {
        return Err(burin_base::i18n::tr("The stepover must be more than zero and no more than the tool's diameter.").into());
    }
    if op.kind == OpKind::Profile && op.tabs && op.tab_length <= 0.0 {
        return Err(burin_base::i18n::tr("The tabs need a length of more than zero.").into());
    }
    Ok(())
}

/// Says why not when the toolpath has no model or no shapes of the kind it cuts.
fn refuse_bad_selection(op: &Op, model: Option<&Grid>) -> Result<(), String> {
    if op.kind.uses_model() {
        if model.is_none() {
            return Err(burin_base::i18n::tr("Create a 3D shape on the Modeling tab first.").into());
        }
    } else if op.paths.is_empty() && !matches!(op.kind, OpKind::Texture | OpKind::Photo) {
        return Err(burin_base::i18n::tr("Select the shapes to cut in the 2D view first.").into());
    }
    let needs_closed = matches!(op.kind, OpKind::Pocket | OpKind::VCarve | OpKind::Prism);
    if needs_closed && !op.paths.iter().any(|p| p.closed) {
        return Err(burin_base::i18n::tr("This cut needs closed shapes. The selection only has open lines.").into());
    }
    if op.kind == OpKind::Moulding && op.paths.len() < 2 {
        return Err(burin_base::i18n::tr("Select the drive rail first, then the profile shape last.").into());
    }
    Ok(())
}

/// Says why not when the settings of its own kind of cut make no sense: a chamfer's, a flute's, a drilling's.
fn refuse_bad_kind_settings(op: &Op) -> Result<(), String> {
    if op.kind == OpKind::Chamfer {
        if !matches!(op.tool.kind, ToolKind::VBit | ToolKind::Engraving) {
            return Err(burin_base::i18n::tr("A chamfer is cut with a V-bit. Select one for this toolpath.").into());
        }
        if op.chamfer_width <= 0.0 {
            return Err(burin_base::i18n::tr("The chamfer needs a width above zero.").into());
        }
        if op.chamfer_width > op.tool.dia / 2.0 {
            return Err(tf!("This V-bit can cut a chamfer {} wide at most.", trim(op.tool.dia / 2.0)));
        }
    }
    if op.kind == OpKind::Flute && op.cut_depth <= op.start_depth {
        return Err(burin_base::i18n::tr("The flute depth must be deeper than the start depth.").into());
    }
    if op.kind == OpKind::Drill && op.cut_depth <= op.start_depth {
        return Err(burin_base::i18n::tr("Cut depth must be deeper than start depth.").into());
    }
    Ok(())
}

fn toolpath_tolerance(op: &Op) -> f64 {
    if op.tool.metric {
        DEFAULT_TOLERANCE_INCH * 25.4
    } else {
        DEFAULT_TOLERANCE_INCH
    }
}

#[cfg(test)]
mod tests;
