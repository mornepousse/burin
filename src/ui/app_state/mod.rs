//! The small state structs the interface keeps for its tabs (clipart, posts, output, tool and toolpath lists, carve), and the 3D quality and new-job choices.

use crate::cam::toolpath::{Tool, VectorFilter};
use crate::project::Toolpath;
use crate::ui::app::*;
use crate::ui::toolpaths::opdialogs::PassesDialog;

mod carve;
mod new_job;
mod open_projects;
mod posts_state;

pub(super) use burin_geometry::clipart::{clipart_shape, CLIPART};
pub(super) use carve::{load_quality, CarveState, Quality3d};
pub(super) use new_job::{remember_heights, remember_new_job, saved_new_job, use_remembered_heights};
pub(super) use open_projects::{OpenProjects, Parked};
pub(super) use posts_state::PostsState;
// Only the tests name this one.
#[cfg(test)]
pub(super) use new_job::NewJob;

/// The optimised groups' order: what it was worked out from, and each toolpath by its place.
pub(super) type OptimizedOrder = (u64, Vec<(usize, Toolpath)>);

/// How machine files are written.
pub(super) struct OutputState {
    pub one_file: bool,
    /// Writes curves as true arcs in machine files.
    pub arcs: bool,
    /// Cut more slowly near tight corners (`toolpath::slow_corners`), at this share of the rate.
    pub corner_slow: bool,
    pub corner_share: f64,
    /// Write `G64 P` with this tolerance, in millimetres, for LinuxCNC.
    pub blend: bool,
    pub blend_mm: f64,
}

impl Default for OutputState {
    fn default() -> Self {
        let kept = crate::ui::pieces::OutputChoices::load();
        OutputState {
            one_file: crate::ui::pieces::load_one_file(),
            arcs: false,
            corner_slow: kept.corner_slow,
            corner_share: kept.corner_share,
            blend: kept.blend,
            blend_mm: kept.blend_mm,
        }
    }
}

/// The tool list's window, and choosing a tool in it.
#[derive(Default)]
pub(super) struct ToolListState {
    pub index: usize,
    /// The name being typed for a new group in the tool list, and the groups while the list is open.
    pub new_group: Option<String>,
    /// The group chosen in the tool list, where New makes its tool and New Group its group.
    pub group_picked: Option<String>,
    pub groups_edit: Vec<String>,
    /// Working copy while the tool list is open.
    pub edit: Option<Vec<Tool>>,
    /// What the tool list is choosing for: 0 main tool, 1 area clearance tool.
    pub target: Option<u8>,
    pub picked: Option<(u8, Tool)>,
    /// The tool list shows only the tools with rates of their own for the job's material.
    pub for_material: bool,
    pub open: bool,
    /// How many toolpaths use each row, by its number, as the list was opened.
    pub in_use: Vec<(u64, usize)>,
    /// A table of tools that doesn't say its unit is in inches, else in millimetres.
    pub import_inch: bool,
}

/// The toolpath list: groups folded away, names being typed, a toolpath being dropped.
#[derive(Default)]
pub(super) struct ToolpathListState {
    /// Clicks on the toolpath form's shapes put tabs on them or take them off, and tabs can be
    /// slid along.
    pub placing_tabs: bool,
    /// The deepest cut, while the warning about going through the material is up.
    pub through_warning: Option<f64>,
    pub passes_dialog: Option<PassesDialog>,
    pub selector_dialog: Option<VectorFilter>,
    pub edit_passes: bool,
    /// Toolpath groups folded away in the list.
    pub folded: Vec<String>,
    /// A toolpath group being renamed: its name, and the name being typed.
    pub group_rename: Option<(String, String)>,
    /// A sheet being renamed from its tab: which, and the name being typed.
    pub sheet_rename: Option<(usize, String)>,
    /// A toolpath dropped in the list this frame, moved once the list is drawn.
    pub drop: Option<(usize, crate::ui::toolpaths::tpgroups::TpDrop)>,
}
