//! `Doc`: the project, all that its file holds.

use crate::cam::toolpath::{default_tools, Machine, Tool};
use crate::geometry::geom::Path;
use crate::model3d::relief::Component;
use crate::project::constraints::Constraint;
use crate::project::pictures::BitmapRef;
use crate::project::toolpaths::{ToolpathGroups, ToolpathGroupsMut, Toolpaths};
use crate::project::{is_zero, FilletMark, Guide, Job, Layer, Model, Prim, ShapeFormulas, Sheets, SheetsMut, Side, Sight, Vector};
use serde::{Deserialize, Serialize};

mod convert;
mod faces;
mod file;
mod levels;
mod pieces;
#[cfg(test)]
mod saved_tests;
mod sheets;
mod variables;

pub use file::{Unreadable, FORMAT};
pub use variables::variables_problem;

/// Everything saved in a project file.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Doc {
    pub job: Job,
    pub vectors: Vec<Vector>,
    pub layers: Vec<Layer>,
    pub active_layer: usize,
    pub components: Vec<Component>,
    /// The levels of the 3D model; none while it's all on one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub levels: Vec<crate::model3d::levels::ModelLevel>,
    /// The one new components go on.
    #[serde(default)]
    pub active_level: u64,
    pub tools: Vec<Tool>,
    /// The tool list's groups, kept even while empty: the tool database holds them as start and end
    /// markers in the list (types 11 and 12), made by New Group with tools dragged in after.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_groups: Vec<String>,
    pub toolpaths: Toolpaths,
    pub machine: Machine,
    pub next_id: u64,
    #[serde(default)]
    pub constraints: Vec<Constraint>,
    /// Lines across the job to draw against.
    #[serde(default)]
    pub guides: Vec<Guide>,
    /// The material being cut (a key of `rates::MATERIALS`): tools with rates of their own for it
    /// take them when chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cut_material: Option<String>,
    /// Places on the table fast moves go round (clamps, fixtures), in job coordinates.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub no_go: Vec<Path>,
    /// How far clear of a no-go zone, besides the tool's radius.
    #[serde(default)]
    pub no_go_gap: f64,
    /// Pictures placed on the job.
    #[serde(default)]
    pub bitmaps: Vec<BitmapRef>,
    /// New shapes are drawn as construction geometry.
    #[serde(default)]
    pub new_construction: bool,
    /// The side being worked on in a two-sided job: 0 the top, 1 the bottom.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub active_face: u8,
    /// Sheets beyond the first: each with its own shapes and toolpaths, and its own material and
    /// origin (`sheet_jobs`). The active one is worked on; the others show greyed beside it.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub extra_sheets: u8,
    /// Each sheet's material and origin, by sheet. The active sheet's is `job`, and its place here
    /// is only brought up to date when another sheet is shown. A sheet with none here has `job`'s.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sheet_jobs: Vec<Job>,
    /// The names the person gave sheets, by sheet; an empty or missing one is "Sheet n".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sheet_names: Vec<String>,
    /// Toolpath groups whose cuts are put in the shortest order in the machine file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub optimized_groups: Vec<String>,
    /// The sums a shape's sizes and place were typed as (`{name}` of a variable, or a sum), by
    /// shape: changing a variable redraws the shapes that use it.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub shape_formulas: std::collections::BTreeMap<u64, ShapeFormulas>,
    /// The corners rounded with Create Fillets, as they were: a click on one later puts it back or
    /// changes its fillet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fillets: Vec<FilletMark>,
    /// How many of a shape nesting lays out, when more than one (set per object from the nesting
    /// form).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub nest_copies: std::collections::BTreeMap<u64, u16>,
    /// Shapes the next nesting fills the room left with, copying them as often as they fit.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub nest_fill: std::collections::BTreeSet<u64>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub active_sheet: u8,
    /// The person's notes about the job, which go on the job sheet.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    /// Named values that sums in number boxes can use as `{name}`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variables: Vec<crate::base::formula::Variable>,
    /// What each piece is called, by the mark on its shapes.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub piece_names: std::collections::BTreeMap<u64, String>,
    /// The size chosen for an import, by its number, when it isn't the first one taken: here so
    /// that undo brings it back. Not saved: it lasts as long as the window about the import.
    #[serde(skip)]
    pub import_sizes: std::collections::BTreeMap<u64, usize>,
}

impl Doc {
    /// The machine settings with the home position as a place on the job. It's held measured from
    /// the X/Y zero, so that it goes along when the zero moves.
    pub fn machine_on_job(&self) -> Machine {
        let zero = self.job.origin();
        let home = self.machine.home();
        self.machine.with_home([home[0] + zero[0], home[1] + zero[1], home[2]])
    }

    pub fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id - 1
    }

    /// The side being worked on: the active sheet and face.
    pub fn side(&self) -> Side {
        Side { sheet: self.active_sheet, face: self.active_face, two_sided: self.job.two_sided }
    }

    /// What shows and can be picked of the drawing.
    pub fn sight(&self) -> Sight<'_> {
        Sight { side: self.side(), layers: &self.layers }
    }

    pub fn sheets(&self) -> Sheets<'_> {
        Sheets {
            active_job: &self.job,
            active: self.active_sheet,
            extra: self.extra_sheets,
            jobs: &self.sheet_jobs,
            names: &self.sheet_names,
        }
    }

    pub fn sheets_mut(&mut self) -> SheetsMut<'_> {
        SheetsMut {
            active_job: &mut self.job,
            active: &mut self.active_sheet,
            extra: &mut self.extra_sheets,
            jobs: &mut self.sheet_jobs,
            names: &mut self.sheet_names,
        }
    }

    /// The groups of the toolpaths on the side worked on.
    pub fn toolpath_groups(&self) -> ToolpathGroups<'_> {
        ToolpathGroups { toolpaths: &self.toolpaths, optimized: &self.optimized_groups, side: self.side() }
    }

    pub fn toolpath_groups_mut(&mut self) -> ToolpathGroupsMut<'_> {
        let side = self.side();
        ToolpathGroupsMut { toolpaths: &mut self.toolpaths, optimized: &mut self.optimized_groups, side }
    }

    /// The 3D model on the face worked on.
    pub fn model(&self) -> Model<'_> {
        Model { job: &self.job, components: &self.components, levels: &self.levels, side: self.side() }
    }

    /// A shape's short name, as the rules list gives it: its kind and its number among those of
    /// that kind ("Rectangle 1", "Circle 2", "Line 3").
    pub fn shape_label(&self, id: u64) -> String {
        let Some(v) = self.vectors.iter().find(|v| v.id == id) else { return "?".into() };
        let kind = v.kind_name();
        let number = self.vectors.iter().take_while(|w| w.id != id).filter(|w| w.kind_name() == kind).count() + 1;
        format!("{kind} {number}")
    }

    pub fn add_vector(&mut self, paths: Vec<Path>, prim: Prim) -> u64 {
        let id = self.new_id();
        self.vectors.push(Vector {
            id,
            paths,
            layer: self.active_layer,
            prim,
            construction: self.new_construction,
            members: Vec::new(),
            dimension: None,
            on_curve: None,
            turn: 0.0,
            piece: None,
            face: self.active_face,
            sheet: self.active_sheet,
        });
        id
    }

    /// The lines of every shape that can be cut, grouped or not, by what it goes by.
    pub fn current_paths(&self) -> std::collections::HashMap<u64, Vec<Path>> {
        let mut out = std::collections::HashMap::new();
        for v in &self.vectors {
            v.gather(&v.paths, &mut out);
        }
        out
    }
}

impl Default for Doc {
    fn default() -> Self {
        Doc {
            job: Job::default(),
            vectors: Vec::new(),
            piece_names: Default::default(),
            import_sizes: Default::default(),
            notes: String::new(),
            variables: Vec::new(),
            layers: vec![Layer::named(crate::base::i18n::tr("Layer 1"))],
            active_layer: 0,
            components: Vec::new(),
            levels: Vec::new(),
            active_level: 0,
            tools: default_tools(),
            tool_groups: Vec::new(),
            toolpaths: Toolpaths::default(),
            machine: Machine::new(0.2, [0.0, 0.0, 0.8], 0.2),
            next_id: 1,
            constraints: Vec::new(),
            new_construction: false,
            active_face: 0,
            extra_sheets: 0,
            sheet_jobs: Vec::new(),
            sheet_names: Vec::new(),
            optimized_groups: Vec::new(),
            shape_formulas: Default::default(),
            fillets: Vec::new(),
            nest_copies: Default::default(),
            nest_fill: Default::default(),
            active_sheet: 0,
            bitmaps: Vec::new(),
            guides: Vec::new(),
            no_go: Vec::new(),
            no_go_gap: 0.0,
            cut_material: None,
        }
    }
}
