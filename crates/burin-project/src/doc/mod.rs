//! `Doc`: the project, all that its file holds.

use crate::constraints::Constraint;
use crate::pictures::BitmapRef;
use crate::shapes::{Pieces, PiecesMut, ShapeGroupsMut, Shapes};
use crate::toolpaths::{ToolpathGroups, ToolpathGroupsMut, Toolpaths};
use crate::{is_zero, Fillets, Guide, Job, Layer, Model, NextId, Prim, ShapeSums, Sheets, SheetsMut, Side, Sight, Variables, Vector};
use burin_cam::toolpath::{default_tools, Machine, Tool};
use burin_geometry::geom::Path;
use burin_model3d::relief::Component;
use serde::{Deserialize, Serialize};

mod convert;
mod cuts;
mod faces;
mod file;
mod layers;
mod levels;
#[cfg(test)]
mod saved_tests;
mod sheets;
mod tool_rows;

pub use file::{Unreadable, FORMAT};

/// Everything saved in a project file.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Doc {
    pub job: Job,
    pub vectors: Shapes,
    pub layers: Vec<Layer>,
    pub active_layer: usize,
    pub components: Vec<Component>,
    /// The levels of the 3D model; none while it's all on one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub levels: Vec<burin_model3d::levels::ModelLevel>,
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
    next_id: NextId,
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
    /// The sums shapes' sizes and places were typed as.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub shape_formulas: ShapeSums,
    /// The corners rounded with Create Fillets, as they were: a click on one later puts it back or
    /// changes its fillet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fillets: Fillets,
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
    pub variables: Variables,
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

    /// A number no shape of the project has had: numbers are never given twice.
    pub fn new_id(&mut self) -> u64 {
        self.next_id.take()
    }

    /// Gives a shape (a copy, say) a number of its own.
    pub fn renumber(&mut self, v: &mut Vector) {
        v.set_id(self.new_id());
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

    /// The groups of shapes, to change.
    pub fn shape_groups_mut(&mut self) -> ShapeGroupsMut<'_> {
        ShapeGroupsMut {
            side: self.side(),
            shapes: &mut self.vectors,
            layers: &mut self.layers,
            toolpaths: &mut self.toolpaths,
            next_id: &mut self.next_id,
            active_layer: self.active_layer,
        }
    }

    pub fn pieces(&self) -> Pieces<'_> {
        Pieces { shapes: &self.vectors, names: &self.piece_names }
    }

    pub fn pieces_mut(&mut self) -> PiecesMut<'_> {
        PiecesMut { shapes: &mut self.vectors, names: &mut self.piece_names, next_id: &mut self.next_id }
    }

    /// Makes a piece of these shapes. Groups among them come apart first, so each shape can be chosen.
    pub fn make_piece(&mut self, selected: &mut Vec<u64>) {
        let groups: Vec<u64> = self.vectors.iter().filter(|v| selected.contains(&v.id()) && v.is_group()).map(|v| v.id()).collect();
        self.shape_groups_mut().take_apart(selected, &groups, true, true);
        self.pieces_mut().make(selected);
    }

    /// The 3D model on the face worked on.
    pub fn model(&self) -> Model<'_> {
        Model { job: &self.job, components: &self.components, levels: &self.levels, side: self.side() }
    }

    pub fn add_vector(&mut self, paths: Vec<Path>, prim: Prim) -> u64 {
        let id = self.new_id();
        self.vectors.push({
            let mut v = Vector::new(id, paths, prim).placed(self.active_layer, self.active_face, self.active_sheet);
            v.construction = self.new_construction;
            v
        });
        id
    }
}

impl Default for Doc {
    fn default() -> Self {
        let mut doc = Doc {
            job: Job::default(),
            vectors: Shapes::default(),
            piece_names: Default::default(),
            import_sizes: Default::default(),
            notes: String::new(),
            variables: Variables::default(),
            layers: vec![Layer::named(burin_base::i18n::tr("Layer 1"))],
            active_layer: 0,
            components: Vec::new(),
            levels: Vec::new(),
            active_level: 0,
            tools: default_tools(),
            tool_groups: Vec::new(),
            toolpaths: Toolpaths::default(),
            // 15 mm to travel and to slow down from, 25 mm to start and end at: high enough for
            // clamps, and lowered by the person to suit, rather than raised after a crash.
            machine: Machine::new(15.0 / 25.4, [0.0, 0.0, 25.0 / 25.4], 15.0 / 25.4),
            next_id: NextId::default(),
            constraints: Vec::new(),
            new_construction: false,
            active_face: 0,
            extra_sheets: 0,
            sheet_jobs: Vec::new(),
            sheet_names: Vec::new(),
            optimized_groups: Vec::new(),
            shape_formulas: Default::default(),
            fillets: Fillets::default(),
            nest_copies: Default::default(),
            nest_fill: Default::default(),
            active_sheet: 0,
            bitmaps: Vec::new(),
            guides: Vec::new(),
            no_go: Vec::new(),
            no_go_gap: 0.0,
            cut_material: None,
        };
        // Each row of the tool list its own number.
        doc.number_tool_rows();
        doc
    }
}
