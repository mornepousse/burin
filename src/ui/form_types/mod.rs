//! The interface's choices and forms: the screens, tools, tabs and the drawing, transform and shape forms.

use crate::cam::toolpath::Op;
use crate::model3d::relief::{Combine, Profile};
use crate::model3d::shaping::Shaping;
use crate::project::{Doc, DrawForm, Toolpath};
use crate::ui::drawing::bitmap::TraceForm;
use crate::ui::model::relief_import::ReliefForm;

mod xform_form;

pub(super) use xform_form::{Xform, XformForm};

/// The Tile Windows Horizontal command.
pub(super) const TILE_HORIZONTAL_COMMAND: u32 = 57651;
/// The Tile Windows Vertical command.
pub(super) const TILE_VERTICAL_COMMAND: u32 = 57652;
/// The Cascade Windows command.
pub(super) const CASCADE_COMMAND: u32 = 57650;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Screen {
    Start,
    Work,
}

/// What would drop the project on screen.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Leave {
    Close,
    New,
    Open,
    /// Back to the first screen, with the window still open.
    ToStart,
    /// To the project in `recent_wanted`.
    Recent,
    /// To a new project from the template in `project_templates`.
    Template,
    /// The project's tab closes; the one beside it comes on the screen.
    CloseTab,
}

/// Both views at once, laid out by the Tile Windows commands.
/// The view in use goes first: on the left side by side, at the top one above the other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Tiling {
    /// Tile Windows Vertical (`Page Up`).
    SideBySide,
    /// Tile Windows Horizontal (`Page Down`).
    Stacked,
}

/// Which workspace shows, as Affinity's personas: drawing and modelling, or machining. Each has
/// its own panels; the other's are put away until it's chosen. `Both` shows the two side by side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Persona {
    Both,
    Design,
    Machining,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum LeftTab {
    Drawing,
    Modeling,
    Clipart,
    Layers,
    Make,
}

#[derive(Clone, Debug)]
pub(super) struct ShapeForm {
    pub profile: Profile,
    pub height: f64,
    pub base: f64,
    pub combine: Combine,
    pub shaping: Shaping,
    pub editing: Option<usize>,
}

#[derive(Clone, Debug)]
pub(super) enum LeftForm {
    None,
    Job { backup: Option<Box<Doc>>, first: bool },
    Draw(DrawForm),
    Xform(XformForm),
    Shape(ShapeForm),
    Trace(Box<TraceForm>),
    Relief(Box<ReliefForm>),
}

#[derive(Clone, Debug)]
pub(super) enum RightMode {
    List,
    Op { op: Box<Op>, editing: Option<usize>, tab: usize, error: Option<String> },
    Preview,
    Material(Box<Doc>),
    Save,
    Machines,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Tool2 {
    Select,
    Nodes,
    Measure,
    /// Drawing by hand (`pencil.rs`).
    Pencil,
    ZoomBox,
    Pan,
}

pub(super) use crate::model3d::render3d::Machined;

/// The animated carve preview.
#[derive(Clone, Debug, Default)]
pub(super) struct Anim {
    pub queue: Vec<usize>,
    pub at: usize,
    pub step: usize,
    pub playing: bool,
    pub tool_at: Option<([f64; 3], usize)>,
    /// Straight to the end, as fast as can be without holding up the window.
    pub rush: bool,
    /// When optimised toolpath groups are carved: the toolpaths as the machine file will cut
    /// them, each with the list place of the toolpath it comes from; `queue` then counts in here.
    pub staged: Vec<(usize, Toolpath)>,
}
