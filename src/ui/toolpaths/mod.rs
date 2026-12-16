//! Toolpaths in the interface: their list, the forms of each operation, working them out, the
//! carve preview, the tools and machines, and writing the machine files.

pub(crate) mod allowance;
mod carve_diagrams;
pub(crate) mod checks;
mod clearing_diagrams;
mod drill_diagrams;
mod gcodeimport;
mod inlay;
mod jobsheet;
pub(crate) mod machines;
pub(crate) mod machinesetup;
mod material_form;
mod merge;
pub(crate) mod nogo;
pub(crate) mod op_cards;
pub(in crate::ui) mod op_forms;
pub(crate) mod opdialogs;
mod picked_order_diagram;
mod preview_carve;
mod preview_panel;
mod profile_diagrams;
mod profile_forms;
pub(crate) mod recalc;
mod save_form;
pub(crate) mod templates;
pub(crate) mod tool_list;
pub(crate) mod tool_rows;
mod toolpath_actions;
mod toolpath_array;
mod toolpath_list;
pub(crate) mod toolpath_ops;
pub(crate) mod tpgroups;
