//! Toolpaths in the interface: their list, the forms of each operation, working them out, the
//! carve preview, the tools and machines, and writing the machine files.

pub mod allowance;
pub mod checks;
pub mod gcodeimport;
pub mod inlay;
pub mod jobsheet;
pub mod machines;
pub mod machinesetup;
pub mod material_form;
pub mod merge;
pub mod nogo;
pub mod op_cards;
pub mod op_forms;
pub mod opdialogs;
pub mod preview_carve;
pub mod preview_panel;
pub mod profile_forms;
pub mod recalc;
pub mod save_form;
pub mod templates;
pub mod tool_list;
pub mod toolpath_actions;
pub mod toolpath_array;
pub mod toolpath_list;
pub mod toolpath_ops;
pub mod tpgroups;
