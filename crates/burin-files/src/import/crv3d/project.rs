//! What could be read from a project file.

use super::document::{SavedGrid, SavedGuide};
use super::groups::SavedGroup;
use super::layers::LayerInfo;
use super::saved_toolpath::SavedToolpath;
use burin_geometry::geom::{Path, P};

/// What could be read from a project file.
#[derive(Clone, Debug)]
pub struct Project {
    /// The file counts in inches.
    pub inches: bool,
    /// The file holds a 3D model, which isn't read.
    pub has_model: bool,
    /// The material's lowest and highest corners, in the file's coordinates.
    pub min: [f64; 3],
    pub max: [f64; 3],
    /// Where the origin is: 0 bottom left, 1 bottom right, 2 top right, 3 top left, 4 centre.
    pub datum: u32,
    /// How many sides the job is cut from: 0 one, 1 two, 2 rotary (version 6 on).
    pub job_type: u32,
    /// How the part is turned over between sides: 0 around X, otherwise around Y.
    pub side_flip: u32,
    pub layers: Vec<LayerInfo>,
    /// Each outline, and the layer it is on.
    pub shapes: Vec<(usize, Path)>,
    /// The mark each shape goes by, which toolpaths refer to it with.
    pub marks: Vec<[u8; 16]>,
    /// The tabs put on each shape, as points on its outline (none for most).
    pub tabs: Vec<Vec<P>>,
    /// The marks of text blocks: their letters, one shape each, make one object.
    pub texts: Vec<[u8; 16]>,
    /// The groups on the sheet, with what is inside each.
    pub groups: Vec<SavedGroup>,
    pub toolpaths: Vec<SavedToolpath>,
    /// The guide lines on the sheet, and whether they were shown.
    pub guides: Vec<SavedGuide>,
    pub guides_shown: bool,
    /// The snap grid, when the file has one.
    pub snap_grid: Option<SavedGrid>,
    /// The name of the look the model is shown with ("Canadian Maple", "MDF"...), when the file has one.
    pub look: Option<String>,
    /// The job's notes (`Notes` among the document's settings).
    pub notes: String,
    /// Part of the file went past what is read of one (its groups too many or too deep): some
    /// groups or the shapes they hold may be missing.
    pub cut_short: bool,
}
