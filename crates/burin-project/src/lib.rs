//! The project: what a job is made of (its shapes, sheets, rules, toolpaths) and what can be worked
//! out about it, with no window and nothing of the program running (`App`).

#[macro_use]
extern crate burin_base;

pub mod carved_parts;
pub mod constraints;
pub mod dimension;
mod doc;
mod draw_form;
mod elem;
mod fillet_mark;
mod guide;
mod history;
mod imported;
mod job;
pub mod job_file;
mod layer;
mod list;
mod machine_profile;
mod model;
mod model_slices;
pub mod nesting;
mod next_id;
pub mod pictures;
mod prim;
pub mod series;
mod shape_formulas;
pub mod shapes;
mod sheets;
mod side;
pub mod snap;
mod tool_groups;
mod toolpath;
pub mod toolpaths;
mod turned_box;
mod units;
mod variables;
mod variables_file;
mod vector;

pub use doc::{Doc, Unreadable, FORMAT};
pub use draw_form::{DrawForm, DrawKind};
pub use elem::{sheet_corners, Elem, SHEET};
pub use fillet_mark::{FilletMark, Fillets};
pub use guide::Guide;
pub use history::{History, Step};
pub use job::{Job, MATERIALS, RESOLUTIONS};
pub use layer::Layer;
pub use machine_profile::{job_fits, profile_problems, tool_fits, MachineProfile};
pub use model::Model;
pub use next_id::NextId;
pub use prim::Prim;
pub use shape_formulas::{ShapeFormulas, ShapeSums};
pub use sheets::{Sheets, SheetsMut};
pub use side::{Side, Sight};
pub use tool_groups::{group_paths, move_group, GROUP_SEPARATOR};
pub use toolpath::Toolpath;
pub use turned_box::{shared_turn, spun, TurnedBox};
pub use units::{Datum, Units};
pub use variables::{variables_problem, Variables};
pub use variables_file::{docvars_text, read_docvars, DOCVARS_EXTENSION};
pub use vector::Vector;

/// Whether a number saved in a project is left out of its file, being 0.
fn is_zero(v: &u8) -> bool {
    *v == 0
}
